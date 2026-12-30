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

---

## 5. TODO：后续提速与画质保真优化调研清单

> 以下内容为 2026-12-30 结合本机 M5 Pro 实测剖析、固定 `mmh3` 引擎（`63594b5`）源码核查与社区生态调研整理的候选方向，仅作后续研究与 A/B 评估依据，尚未合入代码或承诺落地。

### 瓶颈基线（M5 Pro 实测参考）
- 720p（1280×736，124 帧，20 步）对照：`dense FP16` 约 **2946.7 s（49.1 分钟）**，`sol FP16` 约 **1670.4 s（27.8 分钟）**，`sol + int8-fp16` 约 **1586.3 s（26.4 分钟）**；其中文本编码 ~7.1 s、Video VAE 解码 **~61.1 s**、Audio VAE ~0.5 s，DiT 20 步占 ~95%。
- DiT 单步内部（15,413 tokens，90% VSA 稀疏，`METIS_DIT_PROFILE=1`）：`attention` 约 **11.3 s（58%）**，`mlp` 约 **8.1 s（42%）**。
- 结论：继续压低免训练稀疏保留率已出现回报递减且易损细节，且稀疏注意力无法减少占 42% 的 MLP 耗时；后续“提速且不降画质”应优先围绕**更高质量的少步蒸馏权重/采样器**、**神经隐空间超分**、**学习型稀疏预测器**、**跳过 VAE 解码**及**时间步缓存**展开。

### P0：固定 `mmh3` 引擎已内置 Metal 能力（已接入，已完成首轮 M5 Pro 实测）
- [x] **补齐 `LBH-123-AI/Minimax_h3_latent_Upscaler` 神经隐空间超分权重**
  - 已收录至 `assets/checkpoints.json` 与「引擎与模型 → MiniMax H3」权重清单（`minimax_h3_latent_upscaler_3d_conv_v1_fp16.safetensors`，~690.6 MB，Apache-2.0）。安装后 `--draft-steps` 自动启用 `--latent-upscaler` 替代双线性插值。
- [x] **接入 `Veda-Sparse` 学习型 90% 稀疏注意力（`--attention veda` + `--veda-predictor`）**
  - 已收录预测器 `veda/minimax_h3_t2va_veda_8nfe_600step_preview_fp8.safetensors`（~275.4 MB），新增 `AttentionMode::Veda`、预检/一键下载与高级面板开关；并在低分辨率、非 16:9 或非文生视频时给出保护提示。
- [x] **暴露 `--sampler renoise`（并预留评估新一代高保真 4~8 步蒸馏权重）**
  - 已新增 `SamplerMode::Renoise`（默认 `Euler`，序列化向后兼容）与高级面板开关，并在 `ViggleSwap` 上拦截 Renoise；新一代 4~8 步蒸馏权重（FastH3 v2 / Turbo-Fusion / AnyFlow 2.0）待后续 A/B 评估：
    - **`FastVideo/FastVideo-FastH3-Comfy`（`fastvideo_fasth3_8step_v2_pruned_int8_convrot.safetensors`，22.13 GB，8 步）**：**已完成下载与 M5 Pro 实测（并接入「引擎与模型 → MiniMax H3」下载清单）**。完整融合 INT8 ConvRot 权重，需搭配 `--attention vsa --vsa-sparsity 0.8 --shift-video 10 --steps 8`（仅支持 T2VA）。
    - **`lightx2v/Minimax-H3-Turbo-Fusion` & `HyperFlow`（8 步 LoRA）**：覆盖 T2VA 与 Ref2VA，补齐多模态参考高速高质量档位。
    - **NVIDIA `dc-ai/AnyFlow2-LoRA-Collections`（AnyFlow 2.0，4 步 LoRA）**：覆盖 T2VA 与 Ref2VA，重点验证 4 步档的细节、人声/口型同步及与 Sol/Veda 的兼容性。

#### P0 首轮实测对照（Apple M5 Pro 64 GB，INT8-FP16，39 帧，8 步，`seed 42`）

| 分辨率 | 方案 | 总耗时 | 相对基线 | 关键日志与画面观察 |
| --- | --- | ---: | ---: | --- |
| `896×512` | `dense_euler` | 73.82 s | 1.00× | 基线，人像自然、街景干净 |
| `896×512` | `sol_euler` | 75.39 s | 0.98× | 39f / 8 步未达 Sol 路由阈值，输出与 `dense` 一致 |
| `896×512` | **`veda_euler`** | **67.89 s** | **1.09× (-8.0%)** | `Veda kept 6.4% of the video tiles`；无接缝，面部与反光锐利 |
| `896×512` | `sol_draft_bilinear` | 49.20 s | 1.50× (-33.4%) | 草稿 1.4–1.6 s/步，双线性放大，背景略噪 |
| `896×512` | **`sol_draft_neural`** | **52.73 s** | **1.40× (-28.6%)** | 神经超分耗时 **2.3 s**，画面更干净、五官与纹理更稳 |
| `512×320` | `sol_euler` | 35.59 s | 1.00× | 侧颜夜景基线 |
| `512×320` | `sol_renoise` | 34.92 s | 1.02× | `--sampler renoise` 生效，同 seed 采样轨迹与构图明显变化 |
| `512×320` | `sol_draft_bilinear` | 30.52 s | 1.17× | 双线性放大，轮廓略软 |
| `512×320` | **`sol_draft_neural`** | **30.45 s** | **1.17×** | 神经超分耗时 **2.0 s**，轮廓与五官更稳 |
| `512×320` | `veda_euler` | 35.26 s | 1.01× | ⚠️ 回退 `16x9_t37` 仅保留 **3.8%** tile，出现明显拼缝伪影 |

#### 使用结论
- **神经隐空间超分（`--latent-upscaler`）**：**强烈建议安装使用**（仅支持 M5 或更新芯片的 GPU 矩阵单元；M1–M4 会自动跳过并回退为双线性草稿上采样）。仅多 ~2–3.5 s，显著改善草稿超分稳定性且无明显副作用。
- **Veda-Sparse（`--attention veda`）**：**有条件选用**，仅推荐用于 **16:9、≥896×512 的文生视频**；低分辨率或非 16:9 画布易出现拼缝伪影（UI 已增加提示）。正式成片仍需 16–20 步复核音轨响度。
- **Renoise（`--sampler renoise`）**：**保持为高级可选**，暂不设为默认；后续配合少步 DMD 蒸馏权重时再做专项 A/B 对比。

### P1：免 VAE 解码与三段式精修管线调研
- [x] **接入 `Lakonik/pi-H3 1.5` + `--dwd`（`--schedule pih3 --steps 4` 免 VAE 加速配方）**
  - 已完成 `896×512`、39 帧、`seed 42` 同提示词实测对照（Apple M5 Pro 64 GB，INT8-FP16）：

| 方案 | 步数 | 总耗时 | 单步耗时 | 解码耗时 | `blur`（越小越锐） | 音轨响度 | 画面观察 |
| --- | :---: | ---: | --- | ---: | ---: | ---: | --- |
| **`pi-H3 1.5 DWD`（免 VAE）** | **4** | **45.78 s** | **6.6–8.0 s** | **1.2 s（DWD）** | 9.14 | **-12.5 LUFS** | **全场最快**，解码快 **14×**，预量化 INT8 零 adapter 开销，无伪字幕 |
| **`FastH3 8-step v2`（VSA 80%, shift=10）** | **8** | **71.45 s** | **5.9–7.9 s** | **7.3 s（VAE）** | **7.26** | -16.0 LUFS | **全场最锐且无伪字幕**，人物一致、车流运动自然，仅支持 T2VA |
| `FastH3 8-step v2`（dense 对照, shift=10） | 8 | 77.79 s | 6.8–8.3 s | 7.8 s（VAE） | 8.85 | -16.8 LUFS | 未走 VSA-H3，更慢、更软且逆光偏暗（验证必须开 VSA） |
| `TaoMate-H3`（LoRA） | 3 | 88.08 s | 15.1–19.8 s | 14.9 s（VAE） | 7.80 | -23.5 LUFS | 画质锐利自然、无伪字幕；未合并 Rank-128 LoRA 开销较大 |
| `FastH3 V1`（4 步补丁） | 4 | 90.30 s | 10.2–17.0 s | 12.1 s（VAE） | 7.84 | -15.7 LUFS | 底部居中出现典型伪字幕伪影 |
| `pi-H3 1.5 VAE`（标准版） | 4 | 95.12 s | 13.6–17.2 s | 17.0 s（VAE） | 8.48 | **-12.5 LUFS** | 与 DWD 版构图几乎一致，慢 **2.08×** |

  - **FastH3 8-step v2 实测结论**：全面优于现有 `FastH3 V1`（4 步补丁）——总耗时快 **18.85 s (-20.9%)**、清晰度全场最高（`blur 7.26`）、无伪字幕、音轨饱满（`-16.0 LUFS`）；仅限 T2VA，适合作为「8 步高画质文生视频」配方接入（与 `pi-H3 1.5 DWD` 互补：短片极速选 `pi-H3 DWD` 45.78 s，高质量文生视频选 `FastH3 v2` 71.45 s）。
  - **补充压力与口型验证（M5 Pro 64 GB，`FastH3 8-step v2` + VSA 80% + `shift-video=10` + `seed 42`）**：

| 验证场景 | 分辨率 / 帧数 | 总耗时 | 单步耗时 | 解码耗时 | `max_rss` / `peak` | `blur` | 音轨响度 | 观察 |
| --- | --- | ---: | --- | ---: | --- | ---: | --- | --- |
| **`dialogue_3s_cafe`**（对白） | `896×512` / 73f（3.04 s） | **125.86 s** | 11.7–14.7 s | 14.2 s | 14.21 / 27.68 GB（0 swap） | 7.22 | **-16.0 LUFS**（mean -19.1 dB） | 英文对白逐字清晰准确，口型连贯自然；末两帧底边 T 恤胸口露出少量暗色印花边 |
| **`720p_5s_neon`**（720p 5 s） | `1280×736` / 124f（5.17 s） | **690.29 s（11.5 m）** | 73.3–89.5 s | 52.1 s | 14.95 / 37.22 GB（0 swap） | 7.91 | -23.8 LUFS（mean -25.9 dB） | 相对 20 步基线（47.8 m）**快 4.15×**；人物/服饰/街景 5 s 全程一致，车流顺滑（MAD 8.595），无伪字幕；环境雨声音轨偏轻 |

  - 注：上述 `720p_5s_neon` 与 [质量基线](./ab_quality_baseline.md) A 组（47.8 分钟）提示词不同，仅作耗时/内存量级参考，不直接跨提示词对比 Laplacian 绝对值（浅景深霓虹夜景实测 `318.4`，`blur 7.91`）。综合验证结果：**可正式接入为「FastH3 8-step v2（T2VA）」可选配方**（暂不替代原版 20 步默认基线）。

  - 集成方式：在「配方」菜单新增 **`pi-H3 1.5 DWD（4 步免 VAE）`**（读取 `models/patches/pi_h3_1_5_4step_dwd_patch.safetensors`）；自动约束为 FL2VA（文生视频 / 首尾帧）、Euler、4 步、≤5 秒单窗、无 LoRA / 无 Veda / 无草稿采样，并在「引擎与模型 → MiniMax H3」展示就绪状态与本地转换命令。
  - 注意：因原始权重需先用上游 `tools/models/pih3_patch.py` 转换（macOS 需跳过 `os.posix_fadvise`），不纳入 `assets/checkpoints.json` 自动下载。
- [ ] **调研三段式「少步草稿 + 神经隐空间超分 + 3~4 步全分精修」**
  - 参考社区 `Open-H3-Regenerate` / H3 Super Acceleration 思路，结合 `LBH-123-AI` 神经隐空间超分与少步蒸馏草稿，评估能否将 5 秒 720p/1080p 高质量出片稳定压入 4~7 分钟区间。
- [ ] **评估 `TaoLiveAIGC/TaoMate-H3`（`--schedule taomate`）离线合并**
  - `896×512` 3 步实测画质锐利无伪字幕（`blur 7.86`，`-23.5 LUFS`），但未合并 Rank-128 LoRA adapter 开销过大（88.08 s）；后续可调研离线合并为 INT8 ConvRot 再接入。

### P2：中长期引擎补丁与架构方向
- [ ] **为 `mmh3-metal` 调研时间步缓存（优先 `MagCache`，其次 `TeaCache`）**
  - 目标场景：服务坚持使用原版 16~20 步无蒸馏权重的用户，在保守阈值下跳过中间冗余步，同时节省 Attention 与占 42% 耗时的 MLP（预期 1.5×~2.0× 提速，不建议叠加在 4~8 步蒸馏权重上）。
- [ ] **调研高频加速 LoRA 离线合并重转 INT8 ConvRot，以及 Metal 融合算子更新**
  - 解决 `mmh3` Metal 强制 `--lora-mode adapter` 的单步开销，并持续跟踪 `mmh3-org/mmh3` 上游（`63594b5` 之后）的新增特性与 Apple Silicon 社区的融合激活量化 MSL Kernel 进展。
- [ ] **暂缓项记录：`SparkDiffusion` / `SparkStreamer`（`AlibabaResearch/SparkDiffusion`）**
  - `SparkDiffusion` 的 265× 权重面向 Wan 2.1 / Wan 2.2，与本项目 MiniMax-H3 无关。
  - `SparkStreamer-H3-33B-158F-4Step-FP8` 基于 MiniMax-H3，但依赖 Linux/CUDA/Triton/vLLM-Omni 与原生 MXFP8 Tensor Core，并将 DiT 改造为分块因果 KV Cache + RoLA 低秩稀疏注意力，**无法直接接入当前 `mmh3 / Metal` 引擎**。
  - 仅在未来明确立项「Mac 本机 15~60 秒流式长片」或「可选远程 CUDA / vLLM-Omni 推理后端」时，再单独预研 MXFP8→INT8 ConvRot 二次量化保真度以及因果 KV Cache / RoLA Metal Kernel 移植成本。

### 统一评估门槛
- 所有候选方案须沿用 [质量基线 A/B 记录](./ab_quality_baseline.md) 的同提示词、同 `seed 42`、720p 5 秒对照，统一记录端到端耗时、清晰度、运动量、音轨响度/同步与峰值内存，并在正式引入前逐项核验上游模型与权重的下载及再分发许可。
