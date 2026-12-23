# 视频生成速度与画质优化说明

本文档记录 Metis H3 Studio 在不影响既有功能与向后兼容的前提下，针对本地 Apple Silicon（Metal / VideoToolbox）视频生成管线落地的三项核心优化：

1. **Metal 推理加速**：Sol-Attn 块稀疏注意力、INT8-FP16 注意力精度与两阶段草稿超分采样。
2. **导出编码画质提升**：按分辨率自适应的 VideoToolbox H.264 High Profile 码率与 192 kbps AAC 音轨。
3. **跨任务常驻推理会话与提示词编码缓存**：连续任务复用已加载 DiT 与最近 16 条提示词上下文，跳过重复加载 27 GB 文本编码器与 21 GB DiT。

---

## 1. Metal 推理加速

### 背景与瓶颈
- 在 Apple M5 Pro（64 GiB 统一内存）的 480p / 4 步剖析中，注意力段占 DiT 单步前向近 60% 耗时；720p / 1080p / 4K 基础配方（20 步）此前默认全程执行稠密 FP16 注意力，导致 5 秒 720p 基线耗时约 47.8 分钟。
- 锁定的 `mmh3` Metal 引擎已原生支持三项高杠杆加速能力，此前尚未在 Studio 中暴露：
  - `--attention sol`：免额外权重的 Sol-Attn 块稀疏注意力。
  - `--attention-precision int8-fp16`：Q/K 走 INT8、V 保持 FP16，充分利用 M5 GPU 矩阵单元。
  - `--draft-steps <N>`（及可选 `--latent-upscaler`）：前 N 步在 1/2 宽高（1/4 token 数量）生成构图与运动，随后在 latent 空间 2× 上采样，最后数步在全分辨率精修细节。

### 实现要点
- **数据结构与向后兼容**（`src/model.rs`、`src/model/capabilities.rs`、`src/validation.rs`）：
  - 在 `Options` 中新增 `attention: AttentionMode`（`Auto` / `Sol`）、`attention_int8: bool` 与 `draft_steps: u32`，均带 `#[serde(default)]`，旧历史记录与 JSON 配置文件无需迁移。
  - 校验规则确保 `draft_steps` 严格小于总步数、不与关键帧/参考素材冲突，且手动模式下宽高为 64 的倍数。
- **引擎命令与 64 像素画布对齐**（`src/backend.rs`、`src/timed.rs`、`src/longclip.rs`）：
  - 非 FastH3 模式下启用 `Sol` 时传 `--attention sol`；启用 `attention_int8` 时传 `--attention-precision int8-fp16`。
  - 启用 `draft_steps > 0` 时传 `--draft-steps <N>`；若 `models/latent_upscale_models/` 下存在 `.safetensors` 权重则自动附加 `--latent-upscaler`，否则自动使用 `mmh3` 内置双线性隐空间上采样，无需额外下载权重。
  - 定时视频开启两阶段草稿采样时，内部引擎画布自动向上对齐至 64 像素倍数（如 720p `1280×736 → 1280×768`、480p `864×480 → 896×512`），最终交付仍按原尺寸精确居中裁切；未开启时画布保持不变。
- **界面控制与一键预设**（`src/ui/view/workspace/inspector.rs`、`src/ui/state/form.rs`、`assets/locales/*.json`）：
  - 在属性面板「画布与采样」新增 **「高速高质量预设」**（5 秒 / 720p / 16 步 / 10 步草稿 + 6 步全分辨率精修 / Sol-Attn / INT8-FP16），与「使用质量基线」并列。
  - MiniMax H3 基础配方的文生视频另有 **「极速模式」**，默认关闭。点击时应用上述高速高质量预设，并仅为本次配置追加 `--sparse-tau 1.7`；Sol 的预热仍为 20%。更高的阈值可能改变画面细节，适合试片。再次点击只移除该阈值，不重置之后编辑的参数。切换预设、配方、生成模式、原生帧数或长时长，以及关闭 Sol 时退出极速模式。
  - 极速状态随任务保存，旧任务无需迁移。普通 Sol 不传 `--sparse-tau`，继续使用引擎默认值 1.3；FastH3 仍使用 VSA。
  - 在「高级」区提供 Sol-Attn、INT8-FP16 注意力与两阶段草稿超分的独立勾选开关，并补齐全部 9 种界面语言文案。

---

## 2. 导出编码画质提升

### 背景与瓶颈
- 此前定时裁剪、时间轴拼接、长片合并等工作流对所有分辨率统一使用固定 `-b:v 12M` H.264 编码和默认 128 kbps AAC 音轨，在 1080p 与 4K 分辨率下码率偏紧，容易引入二次转码压缩伪影。

### 实现要点
- 在 `src/tools.rs` 新增 `video_bitrate(width, height, intermediate)`，并统一接入 `src/timed.rs`、`src/timeline/assembler.rs`、`src/longclip.rs` 与 `src/upscale.rs`：

| 分辨率区间 | 最终交付码率（H.264 High） | 中间拼接码率（H.264 High） | 音轨编码 |
| --- | ---: | ---: | --- |
| 480p（≤ 50 万像素） | 12 Mbps | 24 Mbps | AAC 192 kbps |
| 720p（≤ 110 万像素） | 18 Mbps | 36 Mbps | AAC 192 kbps |
| 1080p（≤ 230 万像素） | 28 Mbps | 56 Mbps | AAC 192 kbps |
| 4K（> 230 万像素） | 55 Mbps | 100 Mbps | AAC 192 kbps |

- 显式指定 `-profile:v high` 与 `-b:a 192k`，保留 `yuv420p` 与 `+faststart` 兼容性。

---

## 3. 跨任务常驻推理会话与提示词编码缓存

### 背景与瓶颈
- 此前模型复用仅限单个多镜头/分窗任务内部，且只缓存 DiT（21 GB），每次生成仍需重新加载并前向执行 27 GB 的 Qwen3-VL-32B 文本编码器；任务结束后会话立即销毁，连续调整 seed、步数或分辨率时无法复用。

### 实现要点
- **引擎侧提示词上下文缓存**（`engine/session.rs`、`engine/prompt-cache.patch`、`scripts/build-engine.sh`）：
  - 在 `metis-local-session-v1` 会话中新增最近 16 条纯文本提示词上下文的 LRU 缓存（按文本编码器路径 + 注意力精度 + 提示词文本键控，仅占数 MB 内存）。
  - 命中缓存时直接复用编码张量并输出 `Metis local session: reused prompt context (<N> tokens)`，完全跳过 27 GB 文本编码器的读盘与 50 层前向推理。
  - 将 `draft-steps` 加入 DiT 缓存键的忽略列表，调整草稿步数不触发 DiT 重载。
- **队列跨任务常驻会话**（`src/engine_session.rs`、`src/queue/worker.rs`、`src/timed.rs`、`src/runtime.rs`）：
  - 在「引擎与模型」开启「模型复用（实验）」或设置 `METIS_MODEL_REUSE=1` 后，队列 worker 维护一个常驻 `ResidentSession`，通过权限 `0600` 的私有 Unix Domain Socket（环境变量 `METIS_SESSION_SOCK`）向 `--local-workflow` 子进程透传请求与实时日志。
  - 队列空闲满 5 分钟、切换引擎路径、取消任务或退出应用时自动终止并清理常驻子进程与 socket 文件，避免长期占用统一内存。

---

## 4. 使用建议与验证

- **快速体验**：在生成页右侧点击 **「高速高质量预设」**，并在「引擎与模型」开启 **「模型复用」**。
- **已通过验证**：
  - `cargo fmt --check`、`cargo clippy --all-targets --locked -- -D warnings`、`shellcheck scripts/build-engine.sh`
  - `cargo test --locked`（124 项单元测试 + 2 项多语言集成测试）
  - `cargo test --locked --test workflows -- --ignored`（FFmpeg + macOS VideoToolbox 端到端媒体合同测试）
  - `python3 -B scripts/test-build.py`、`test-local-render.py`、`test-production-h3.py`
  - `./scripts/build-app.sh` 与 `--doctor` 完整打包签名检查
