# LTX-Video 接入（可选模型系列）

## 结论

- **可以接入，但要换运行时。** 现有 mmh3 引擎只执行 MiniMax-H3 权重，不能加载
  Lightricks LTX-Video 的 DiT / VAE / 文本编码器。LTX 必须走另一个推理端。
- Apple Silicon 上的可行路线是 MLX 端口 **`dgrauet/ltx-2-mlx`**（MIT，当前支持
  LTX-2.3 与 LTX-2.5，原生 Metal，联合生成音频）。本仓库通过它的
  `ltx-2-mlx generate --one-stage` 命令行接入。
- 该 Python/MLX 运行器**不随 App 打包**；模型权重可在「引擎与模型 → LTX-Video」页面下载（`ltx-2.3-mlx-q4`、`ltx-2.3-mlx-q8`、`gemma-3-12b-it-4bit`），也可在「引擎与模型 → 路径配置」手动选择本地目录。
- 权重是 LTX-2 Community License（含收入门槛与非竞争条款）的衍生物；使用或分发
  前请阅读 https://github.com/Lightricks/LTX-2/blob/main/LICENSE-2 。
- 当前接了 **文生视频 / 首尾帧** 两种生成方式（均支持 **时长预设**、**One-stage / Two-stage / Two-stage HQ / Distilled 管线**、`--low-ram` 与 **MLX 后置超分 RelayVSR / SeedVR2**，文生视频还支持 **时间段脚本**）；CFG 管线支持 **反向提示词**，Two-stage 支持 **第二阶段音频精修**。其余 H3 模式（多模态参考、H3 生图、
  重绘/Viggle、长片、RefMod）保持 H3 专属。

## 首次准备（手动）

```sh
# 1) LTX MLX 运行器（需要 Python 3.11+ 与 uv）
git clone https://github.com/dgrauet/ltx-2-mlx.git
cd ltx-2-mlx
uv sync --all-extras
# 可执行文件：<repo>/.venv/bin/ltx-2-mlx

# 2) 本地模型包（示例：LTX-2.3 int4，约 63 GB 磁盘）
hf download dgrauet/ltx-2.3-mlx-q4 \
  --local-dir ~/.metis-h3-studio/models/ltx/ltx-2.3-mlx-q4

# 3) 文本编码器：LTX-2.3 默认使用 gemma-3-12b-it-4bit（HF gate，需先接受许可）
hf download mlx-community/gemma-3-12b-it-4bit \
  --local-dir ~/.metis-h3-studio/models/ltx/gemma-3-12b-it-4bit
```

打开「引擎与模型」→ LTX-Video，填写：

| 设置 | 值 |
| --- | --- |
| LTX-Video 引擎（ltx-2-mlx） | `<repo>/.venv/bin/ltx-2-mlx` |
| LTX-Video 模型包 | 上一步的 `--local-dir` |
| LTX 文本编码器（可选） | Gemma 目录；留空则沿用运行器自己的 HF 默认（`mlx-community/gemma-3-12b-it-4bit`） |

提交前会检查：运行器可执行、模型包目录存在、以及 `--one-stage` 会读取的关键文件
（`transformer-dev.safetensors`、`connector.safetensors`、`vae_encoder.safetensors`、
`vae_decoder.safetensors`、`audio_vae.safetensors`、`vocoder.safetensors`）。更细的
版本/配置校验由 `ltx-2-mlx` 自己完成。

## 模型切换

生成工具栏的「模型」菜单可选 **MiniMax H3** / **LTX-Video**：

- 选择写入 `settings.json` 的 `family`，每个请求也带 `Request.family`。
  旧设置、旧队列、旧故事板没有该字段时一律按 H3 解析。
- 切换后「生成方式」只列出 **文生视频 / 首尾帧**；如果原来的模式不属于目标系列
  （例如 H3 的参考生成、超分、长片），会回退到文生视频并清掉首尾帧/参考图。
- H3 专属的 FastH3 配方、LoRA 会被清空；**时长预设、时间段脚本（仅文生视频）与 MLX 后置超分（RelayVSR / SeedVR2）** 已解耦并可直接复用到 LTX-Video。
  分辨率换回 32 的倍数画布（H3 定时任务的 854×480 → LTX 的 864×480）。
- 帧数按目标系列的潜空间网格重新取整：H3 为 17n+5，LTX-Video 为 8n+1。
  例如 5 秒 → 121 帧（LTX）/ 124 帧（H3，手动窗口）。
- LTX 默认 30 步，可直接输入 1–200 的步数；H3 的步数预设逻辑不变。
- 已提交/已保存的请求保留自己的 `family`，之后再切模型不会改变它们；故事板可以
  混合两个系列的镜头，逐个预检和提交。
- 预检也按 `family` 分流：LTX 走 `ltx-2-mlx` 的可执行/权重检查，H3 仍是 mmh3 与
  `assets/checkpoints.json` 的组件检查。

## 参数与行为

- 生成方式：`文生视频`；`首尾帧`（可只给首帧或只给尾帧）。
- 分辨率：宽、高均为 32 的倍数（32–8192）——与 `--one-stage` 的要求一致。
- 帧数：`8n+1`，9–1025；24 fps。
- 单镜头时长预设上限为 42 秒（约 1025 帧）；45 秒及以上的预设会禁用，校验也会拒绝单镜头超限。时间段脚本的总时长可超过 42 秒，但每个镜头都必须不超过 42 秒。
- 时间段脚本逐镜头调用外部 `ltx-2-mlx` runner，当前没有常驻会话，镜头较多时会重复承担模型加载开销。
- 硬件：LTX-2.3 可通过 `ltx-2-mlx` 在 M1 及更新 Apple Silicon 上运行；上游最低要求 16GB 统一内存，16GB 机器建议使用 Q4 或配合 `--low-ram` 使用 Q8，8GB 机器不满足要求。
- 调用：`ltx-2-mlx generate --prompt … --model <包目录> --width … --height …
  --frames … --frame-rate 24 --seed … --output …`；
  首尾帧用 `--image <路径> 0 1.0 guide` / `--image <路径> last 1.0 guide`，
  文本编码器目录通过 `--gemma` 传入。
- 管线：单阶段传 `--one-stage --steps N`；两阶段传 `--two-stage --stage1-steps N`；
  HQ 传 `--two-stages-hq --stage1-steps N`；蒸馏传 `--distilled --stage1-steps N`。
  低内存模式追加 `--low-ram`；Two-stage 可追加 `--refine-audio`；CFG 管线（非蒸馏）
  可在 UI 填写反向提示词，通过 `--negative-prompt` 传入。旧请求/旧配置没有这些字段时
  按 One-stage 默认值解析。
- 产物：24 fps、带模型联合生成音频的 MP4，仍走原有的产物验收（尺寸/帧数/帧率/音轨）
  与队列发布流程。

## 尚未接入

- **参数透传扩展点**：LTX 的 DFR、extend/retake、a2v、IC-LoRA、LoRA、tile、Prompt Relay、2.5 自动时长等运行时能力尚未接入；待本机确认 `ltx-2-mlx` CLI 参数后，只需在 `src/ltx.rs` 的 `validate()` 与 `command()` 中扩展对应映射即可。
- 以上任何一项未接入时，UI 会隐藏对应控件或校验直接拒绝，不会把 H3 的选项传给 LTX。
