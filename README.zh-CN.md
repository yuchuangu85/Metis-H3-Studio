# Metis H3 Studio v0.1.9 · macOS

[![Language: 9 种](https://img.shields.io/badge/Language-9%20%E7%A7%8D-blue)](#界面语言)
[![Release: v0.1.9](https://img.shields.io/badge/Release-v0.1.9-2563EB)](https://github.com/yuchuangu85/Metis-H3-Studio/releases)
[![Platform: macOS Apple Silicon](https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-000000)](#需要准备什么)
[![Engine: mmh3 / Metal](https://img.shields.io/badge/Engine-mmh3%20%2F%20Metal-10B981)](https://github.com/mmh3-org/mmh3)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](./LICENSE)

**简体中文** | [English](./README.md) | [技术说明与验收边界](./docs/technical-notes.md) | [本地工作流](./docs/local_workflows.md) | [提示词指南](./docs/video_prompt_guide.md)

Metis H3 Studio 是 Apple Silicon Mac 上的本地 MiniMax-H3 创作工作台，用 Rust + GPUI 原生实现。H3 推理由独立的 **mmh3 / Metal** 子进程完成，图像与视频超分由随包的 **MLX Swift** 执行器完成；无需云端 API 密钥，也无需 Python。工作流以 Tela-H3-Studio v0.4.9 为参照，但本项目是独立实现，与 Tela、Sfumato、MiniMax 无隶属关系，也不是 Tela 的全功能替代品。

> 安装包含 mmh3 和两款 MLX 超分执行器，**不包含模型权重与 LoRA**。首次使用请在「引擎与模型」选择已有 ComfyUI 格式权重目录，或按当前配方下载。模型下载会单独联网，并在你确认相应许可后开始。提示词与素材不会上传。

## 界面截图

![Metis H3 Studio 生成工作区](./docs/images/wechat/generate-workspace.png)

| 故事板 | 作品 |
| :---: | :---: |
| [![故事板工作区 — 镜头板、预览与属性](./docs/images/wechat/storyboard-workspace.png)](./docs/images/wechat/storyboard-workspace.png) | [![作品工作区 — 已完成作品、提示词与信息](./docs/images/wechat/gallery-workspace.png)](./docs/images/wechat/gallery-workspace.png) |

点击截图可查看原图。

---

## 界面语言

Metis H3 Studio 支持 **简体中文、繁體中文、English、Deutsch、Español、Français、日本語、한국어、Русский** 九种界面语言。

- 在右上角齿轮的「设置 → 界面语言」中即时切换，无需重启；选择保存在本地 `locale.json`。
- 只影响界面文案，提示词、任务参数、已有历史和第三方引擎原始日志不会被翻译或改写。
- 文案位于 [assets/locales/](assets/locales/)，打包时复制到 App 的 `Contents/Resources/locales/`。`cargo test --locked` 会检查资源覆盖和占位符；命令行可用 `METIS_LOCALE=en` 临时覆盖。

## 需要准备什么

- **系统与芯片**：Apple M1 及后续 Apple Silicon（arm64），macOS 26 或更新。不支持 Intel Mac、NVIDIA 显卡或 CUDA。M1 系列满足 mmh3 的 Apple GPU family 7 门槛；若 Metal tensor-ops 探测不通过会回退到 MPS。当模型不能整份驻留时，mmh3 会保留放得下的层并从磁盘读取其余层。4K 与长时间任务受统一内存和联合去噪上限约束。
- **运行环境**：打包好的 App 已包含 mmh3（固定版本）及 RelayVSR / SeedVR2 的 MLX Swift 执行器，不需要安装 Rust、Swift 或 Python。
- **FFmpeg**：视频工作流需要 `ffmpeg` 与 `ffprobe`（`brew install ffmpeg`，程序会查找 `/opt/homebrew/bin` 和 `/usr/local/bin`）。只有图片独立超分时不依赖 FFmpeg。
- **磁盘空间**：基础 H3 配方 51.51 GB；`h3` + `swap` + `edit` 三套配方合计 93.46 GB；可选 FastH3 补丁另需约 2.7 GB。默认模型目录为 `~/.metis-h3-studio/models/`。
- **模型权重**：可通过「引擎与模型」复用已有 ComfyUI 格式权重根目录，或按当前配方下载。默认走 Hugging Face HTTPS，可切 `hf-mirror`；下载前确认模型许可，支持取消、断点续传和 SHA-256 校验。不要把同名 NVFP4、GGUF 或 MLX 文件当成 INT8 ConvRot 权重。
- **构建环境（仅源码构建时需要）**：Xcode 与 Metal 工具链、支持 Edition 2024 的 Rust（本机使用 Rust 1.100）、Python 3。首次构建还需联网。

## 安装

1. 获取 Apple Silicon 安装包：`Metis-H3-Studio-v0.1.9-macOS-arm64.dmg`（拖入「应用程序」）或同名的 `.pkg`（安装到 `/Applications`），以及对应的 `.sha256` 校验文件。也可从 [GitHub Releases](https://github.com/yuchuangu85/Metis-H3-Studio/releases) 获取。当前包是本机 ad-hoc 签名，未做 Developer ID 签名和公证。
2. 打开 Metis H3 Studio，在顶部进入「引擎与模型」：
   - 选「选择已有目录」可指向 ComfyUI 格式模型根目录（只读复用，不复制）；
   - 或按当前配方查看所需文件、目标路径与体积，确认许可后下载。
3. 回到「生成」：选择生成方式（文生视频、首尾帧、多模态参考、H3 生图等），在右侧「属性」填写提示词与参数，点击顶部「加入生成队列」。
4. 在底部队列 /「生成任务」页查看进度与日志；成功后作品出现在「作品」工作区，可预览、复用参数或删除。

默认位置：

| 内容 | 默认路径 |
| --- | --- |
| 设置、故事板、队列 | `~/Library/Application Support/Metis H3 Studio/` |
| 模型 | `~/.metis-h3-studio/models/` |
| 作品 | `~/Movies/Metis H3 Studio/` |

模型与作品目录可在「引擎与模型」修改。查看 `--help` 或 `--doctor` 不会迁移模型或改写设置。

## 主要功能

- **原生 macOS 工作台**：Rust + GPUI，不依赖浏览器。包含生成、故事板、作品三个工作区和生成任务页；支持新手 / 专业模式，以及浅色、深色和跟随系统配色。
- **文生视频与 H3 生图**：支持时长预设（5、8、10、15、20、30、45、60 秒、2 分钟、5 分钟）和 5–300 的整数自定义时长；分辨率提供 480p、720p、1080p、4K 及竖屏版本，按 24 fps 输出。H3 内部按 17n+5 网格生成后在交付时裁切到精确尺寸与帧数。
- **首尾帧、多模态参考**：支持首帧 / 尾帧、图片 / 音频 / 视频多模态参考；各模式的素材数与时长会按能力预检。
- **长视频**：默认使用自动联合去噪，也可用 `||` 分段做逐窗接力；在去噪窗口或内存上限内自动联合，超过上限会拒绝并提示拆分。
- **时间轴与故事板**：可在「文生视频」里粘贴多镜头时间段脚本（支持每行时间段、Markdown 标题、表格和行首括号等写法），按镜推理、按时间点硬切。故事板最多保存 64 镜，可排序、复跑和整板提交；整板提交按镜顺序排队。
- **进阶本地工作流**：Viggle 六步换人（Swap / Edit，实验）、蒙版重绘与局部精修、RefMod 编译 / 生成、Ref2VA 参考换人、跨窗联合去噪与音视频 latent 接力。
- **MLX 超分**：RelayVSR 与 SeedVR2（3B / 7B / 7B Sharp）可独立使用，也可作为生成后的自动超分；随包提供两款 MLX Swift 执行器，权重需另行选择。
- **速度与画质选项**：FastH3 四步配方、「质量基线」与「高速高质量预设」一键切换；Sol-Attn、INT8-FP16 注意力、两阶段草稿采样、可选极速模式；H.264 High 码率随分辨率提升，AAC 音轨为 192 kbps。
- **LoRA、LTX-Video、Wan 2.2、HunyuanVideo 1.5 与模型切换**：可按需添加 LoRA；通过工具栏「模型」菜单在 MiniMax H3、LTX-Video、Wan 2.2（MLX-Ultra Q8）与 HunyuanVideo 1.5（480p T2V distilled MLX，可选 PocketAI Q8 量化后端）间切换，历史任务保留自己的模型族。LTX/Wan/Hunyuan 都需要各自的外部运行器与模型，详见 [docs/ltx_video.md](docs/ltx_video.md) 与 [docs/wan22_hunyuan_video.md](docs/wan22_hunyuan_video.md)。
- **队列、历史与作品**：任务串行执行，可取消、恢复上次运行、在历史中复用参数；作品可预览播放（暂停、逐帧、拖动、静音、窗口内最大化），也可从系统播放器打开。缺失、不可解码或尺寸不符的文件不会作为成功作品发布。
- **模型复用与缓存**：在「引擎与模型」开启「模型复用（实验）」，或设置 `METIS_MODEL_REUSE=1`；连续任务可复用已加载的模型，并缓存最近 16 条提示词上下文。空闲 5 分钟或取消 / 退出时释放。
- **模型与权重管理**：本地目录清单、按模式下载、SHA-256 校验和许可确认；`--verify-production-weights` 可离线校验，`--install-production-weights ... --accept-model-licenses` 可命令行安装。权重清单见 [assets/checkpoints.json](assets/checkpoints.json)。

## 文档导览

- [本地工作流与验收边界](./docs/local_workflows.md)
- [生产权重：安装与校验](./docs/production_weights.md)
- [视频提示词写法与范例](./docs/video_prompt_guide.md)
- [LTX-Video 接入](./docs/ltx_video.md)
- [质量基线 A/B 记录](./docs/ab_quality_baseline.md)
- [速度与画质优化说明](./docs/video_speed_and_quality_optimizations.md)
- [代码架构](./docs/architecture.md)
- [性能验证记录](./docs/reuse_and_queue.md)
- [Apple Silicon 设计方案](./docs/apple_silicon_minimax_h3.md)

## 从源码构建

参与开发：[项目规范](AGENTS.md) · [开发、质量检查与性能验收](DEVELOPMENT.md)。

需要 Apple Silicon macOS、Xcode、Python 3 与 Rust。在项目根目录运行：

```sh
./scripts/build-app.sh                   # Release .app：含 Metal 引擎与两款 MLX 执行器，不含权重
./scripts/package-app.sh                 # 生成 DMG、PKG 与 SHA-256 → dist/release/
open "dist/release/Metis H3 Studio.app"
"dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio" --doctor
"dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio" --render-batch jobs.json

cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
```

`./scripts/build-app.sh debug` 生成 `dist/debug/Metis H3 Studio.app`，不覆盖 Release。只有 Studio 主程序使用 Debug，mmh3 和两款 MLX 执行器仍使用 Release。

首次构建需要下载 Cargo 依赖和 mmh3 源码。单独运行 `cargo run` 不会打包引擎；可在「引擎与模型」指定引擎，或在首次启动前设置 `METIS_MMH3` 与 `MMH3_MODELS`。隔离测试可使用 `METIS_STUDIO_HOME`。更多构建 / CI 说明见 [技术说明与验收边界](./docs/technical-notes.md) 和 [.github/workflows/](.github/workflows/)。

`--render-batch` 接受单个 `[settings, request]`、条目数组，或包含 `settings`、`request` 和可选 `out` 的对象条目。每条结果在 stdout 输出一行 JSON，引擎与 FFmpeg 日志转到 stderr；不会覆盖已有输出，并会清理每个条目的独立临时目录。

## 致谢

- [mmh3](https://github.com/mmh3-org/mmh3) — MiniMax-H3 的 Metal 推理引擎。
- [MiniMax-H3](https://huggingface.co/MiniMaxAI/MiniMax-H3) — 模型与权重。
- [MLX Swift](https://github.com/ml-explore/mlx-swift) 及 [MLX](https://github.com/ml-explore/mlx) — 超分执行器的 MLX 运行时。
- [RelayVSR](https://huggingface.co/mlx-community/RelayVSR-bf16) 与 [SeedVR2](https://huggingface.co/mlx-community/SeedVR2-3B-mlx-int8) 的模型与社区实现。
- [ltx-2-mlx](https://github.com/dgrauet/ltx-2-mlx) — 可选的 LTX-Video MLX 运行器。
- [LBH-123-AI/Minimax_h3_latent_Upscaler](https://huggingface.co/LBH-123-AI/Minimax_h3_latent_Upscaler) — 3D 神经隐空间超分权重（Apache-2.0）。
- [Veda-Sparse](https://huggingface.co/Veda-Sparse/Minimax-H3-T2VA-Veda-8NFE-600Step-Preview) — 学习型稀疏注意力预测器。
- [FastVideo-FastH3-Comfy](https://huggingface.co/FastVideo/FastVideo-FastH3-Comfy) — FastH3 8 步 v2 权重。
- [Wan 2.2](https://huggingface.co/Wan-AI/Wan2.2-TI2V-5B) 与 [Wan2.2-TI2V-5B-MLX-Ultra](https://huggingface.co/ronovatr/Wan2.2-TI2V-5B-MLX-Ultra) — Wan 2.2 权重与混合精度 MLX 转换；运行器 [mlx-video-ultra](https://github.com/ronovatr/mlx-video-ultra)。
- [HunyuanVideo 1.5](https://huggingface.co/hunyuanvideo-community/HunyuanVideo-1.5-Diffusers-480p_t2v_distilled)、[hunyuanvideo-1.5-mlx](https://github.com/fredriklindstrom/hunyuanvideo-1.5-mlx) 与 [PocketAI HunyuanVideo 1.5 MLX](https://huggingface.co/PocketAiHub/HunyuanVideo-1.5-Distilled-MLX) — HunyuanVideo 1.5 权重、官方 MLX 运行器以及可选的社区 Q8 转换权重/运行器。
- [Tela-H3-Studio](https://github.com/panxxpan/Tela-H3-Studio) — 工作流与交互的参照项目。

## 许可与第三方

Metis H3 Studio 以 Apache License 2.0 发布（见 [LICENSE](./LICENSE) 与 [NOTICE](./NOTICE)）。随包的 mmh3 的许可与声明位于 App 的 `Contents/Resources/mmh3-LICENSE` 与 `mmh3-NOTICE`；MiniMax-H3 权重、FastH3 补丁/权重、神经隐空间超分、Veda-Sparse、Viggle、LTX-Video、Wan 2.2/UMT5、HunyuanVideo 1.5、PocketAI 权重转换、RelayVSR、SeedVR2、MLX 运行器分支及所用 LoRA 各自遵循其上游许可。商业分发 / 再发布前，请自行审查所有依赖、权重与素材的许可。
