# Wan 2.2 与 HunyuanVideo 1.5 接入

Wan 2.2 与 HunyuanVideo 1.5 都通过外部 Python/MLX 运行器执行，Studio 不打包 Python 环境或
权重。Wan 与 Hunyuan 的官方权重可在「引擎与模型」对应页面通过固定 revision + SHA-256 下载，
支持「路径配置 → 国内下载镜像」（hf-mirror.com），也可手动指定本地已有目录。
HunyuanVideo 另外可选社区 **PocketAI Q8** 量化包；该仓库是 gated，应用不自动下载，需要手动
安装后在「路径配置」选择其目录。

运行器可以用一条命令安装并自动写入设置（只装 Python 环境与代码，不下载模型）：

```bash
./scripts/setup-mlx-runners.sh all   # 或 wan / hunyuan
```

脚本把仓库与 venv 放在 `~/.metis-h3-studio/runners/`，并把解释器、运行器与模型目录写入
`settings.json`；模型仍需在 Wan 2.2 / HunyuanVideo 页面点击下载（或手动指定本地目录）。
已打开的 Studio 需重启后读取新路径。PocketAI Q8 的自带运行器不在此脚本中，需按下文手动安装。

## Wan 2.2（MLX-Ultra Q8）

- 权重：`ronovatr/Wan2.2-TI2V-5B-MLX-Ultra` 的 `q8-ultra` DiT、`t5/t5_encoder_q8max.safetensors`、
  `vae/vae.safetensors`，以及 `google/umt5-xxl` 的离线 tokenizer，共约 **15.1 GB**。
  选择社区 Q8-ultra 是因为它在 5B 档位保留 Q8 全部线性层并保护敏感层为 BF16，质量最好且
  64 GB Mac 内存充足；Q8-max T5 相比更低比特词表编码器可避免长提示词的软最大翻转。
- 运行器：`ronovatr/mlx-video-ultra`（`mlx-video` 的 MIT fork，量化权重支持补丁）：
  `git clone https://github.com/ronovatr/mlx-video-ultra && cd mlx-video-ultra && python3.11 -m venv .venv && .venv/bin/pip install -e .`
- 设置：
  - **Wan 2.2 Python 解释器**：`<repo>/.venv/bin/python`
  - **Wan 2.2 模型目录**：下载完成后自动设为 `models/wan22`，或手动选择本地目录
- 能力：文生视频、首帧图生视频（首尾帧模式中只使用首帧图片，不接收尾帧）；`4n+1` 帧、
  24 fps、无声视频，画布上限 1280×704（901,120 像素），1–200 步，默认 40 步。
- 离线：下载包内含 tokenizer，Studio 会通过运行器 shim 把 `google/umt5-xxl` 指向本地
  `tokenizer/` 目录；如果缺少本地分词器，开启国内镜像时会设置 `HF_ENDPOINT` 兜底。
- 许可：Wan2.2/UMT5 权重 Apache-2.0；`mlx-video-ultra` 运行时为 MITNC-1.0（非 OSI
  source-available，限制 Anthropic 使用），商业/再分发前请自行审查。

## HunyuanVideo 1.5（480p T2V distilled MLX）

HunyuanVideo 页面顶部可在两个后端间切换；官方后端仍为默认值，旧配置和旧任务没有 `backend`
字段时自动按官方后端读取。两个后端的模型族、能力、分辨率上限和队列流程一致（均只支持文生
视频 480p、无声、`4n+1` 帧、24 fps）。

### 官方 MLX 后端（默认）

- 权重：`hunyuanvideo-community/HunyuanVideo-1.5-Diffusers-480p_t2v_distilled`（diffusers
  格式，pinned commit），包含 shared（Qwen2.5-VL 文本编码器、T5 glyph 编码器、SigLIP、
  tokenizer、3D VAE）与 `480p_t2v_distilled` transformer/scheduler/guider，共约 **53.4 GB**。
  首次运行会把 fp32 transformer 转换为约 16.6 GB 的 bf16 MLX 副本，请预留约 70 GB 磁盘。
- 运行器：`fredriklindstrom/hunyuanvideo-1.5-mlx`（原生 MLX，无需 PyTorch/CUDA）：
  `git clone https://github.com/fredriklindstrom/hunyuanvideo-1.5-mlx && cd hunyuanvideo-1.5-mlx && python3.11 -m venv .venv && .venv/bin/pip install -r requirements.txt`
- 设置：
  - **HunyuanVideo Python 解释器**：`<repo>/.venv/bin/python`
  - **HunyuanVideo 运行器**：`<repo>/generate.py`
  - **HunyuanVideo 模型目录**：下载完成后自动设为 `models/hunyuan`，或手动选择本地目录
- 能力：当前接入 **文生视频 480p distilled**（guidance 1，50 步默认），`4n+1` 帧、24 fps、
  无声视频，画布 32 的倍数；图像到视频/720p 等变体尚未接入。64 GB 统一内存推荐，M1/M2 可运行
  但会明显变慢（上游 M2 Max 96 GB 实测 121 帧 50 步约 2.6 小时，建议先小分辨率/短帧验证）。
- 许可：Tencent Hunyuan Community License（不适用于欧盟、英国、韩国），使用前请阅读并接受。

### PocketAI Q8 后端（社区 MLX 量化，可选）

- 权重与运行时：`PocketAiHub/HunyuanVideo-1.5-Distilled-MLX` 的 `v1.1.0-q8` 版本，约
  **21.08 GB**（8-bit group-32 transformer + 8-bit Qwen 编码器 + BF16 VAE + 自带运行器）。
  这是社区衍生物，受 Tencent Hunyuan Community License 约束（不适用于欧盟、英国、韩国），
  仓库为 gated，必须先申请访问并接受许可；没有官方 Glyph ByT5 编码器，带引号的画面文字
  提示词会被拒绝。当前只发布文生视频，不包含 I2V 或 720p。
- 运行要求：Apple Silicon、Python 3.11、`ffmpeg` 在 PATH 中；官方建议 24 GB 以上统一内存。
- 手动安装（终端执行；`<dir>` 可放在 Studio 模型目录，例如 `~/.metis-h3-studio/models/pocketai-hunyuan`）：

  ```bash
  hf auth login
  hf download PocketAiHub/HunyuanVideo-1.5-Distilled-MLX \
    --revision v1.1.0-q8 --local-dir <dir>
  cd <dir>
  python3.11 -m venv .venv
  .venv/bin/pip install .
  ```

- 设置：在 HunyuanVideo 页面选择 **PocketAI Q8**，再到「路径配置」选择 `<dir>`。应用会自动
  使用 `<dir>/.venv/bin/pocketai-video`，以 `<dir>` 为工作目录，传入 prompt、`--height`、
  `--width`、`--frames`、`--steps`、`--seed` 和 `--output`。预检会检查该可执行文件以及
  `transformer/`、`text_encoder/`、`vae/` 目录；缺少时在提交前报错。
- 能力差异：PocketAI 版仅支持文生视频，不暴露负向提示词参数（UI 在 PocketAI 后端下隐藏该
  输入框）；`--seed` 用于随机种子。若需要 Glyph 文字编码或后续 I2V，请切回官方后端。
- 下载限制：gated 仓库需要 HF 登录和访问授权，Studio 的自动下载与 hf-mirror 按钮不适用；
  `pocketai-video` 下载完成后仍需在目录内执行一次 `pip install .`。

## 流程行为

- 模型族下拉新增 **Wan 2.2** 与 **HunyuanVideo 1.5**；选择后生成方式只保留对应支持的模式，
  步数、帧数按 `4n+1` 网格取整，关闭时长预设/时间段脚本/FastH3/LoRA，保留 MLX 后置超分。
- 请求、队列、故事板、产物校验、画廊/预览走同一套流程；两个新模型族产物无声，因此校验
  不要求音轨，但同样要求 24 fps、帧数与画布尺寸匹配。
- 输出、历史请求会保存 `family` 与各自选项；旧配置缺少新字段时使用默认值。
- Hunyuan 的后端选择保存在 `hunyuan.backend`（默认官方 MLX）；每个队列任务保存提交时的
  `Settings` 快照，因此之后切换后端不会改变已保存或已排队的任务。
