# Metis H3 Studio v0.1.9 · macOS

[![Language: 9](https://img.shields.io/badge/Language-9%20languages-blue)](#interface-languages)
[![Release: v0.1.9](https://img.shields.io/badge/Release-v0.1.9-2563EB)](https://github.com/yuchuangu85/Metis-H3-Studio/releases)
[![Platform: macOS Apple Silicon](https://img.shields.io/badge/Platform-macOS%20Apple%20Silicon-000000)](#requirements)
[![Engine: mmh3 / Metal](https://img.shields.io/badge/Engine-mmh3%20%2F%20Metal-10B981)](https://github.com/mmh3-org/mmh3)
[![License: Apache 2.0](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](./LICENSE)

**English** | [简体中文](./README.zh-CN.md) | [Technical notes and acceptance boundaries (中文)](./docs/technical-notes.md) | [Local workflows](./docs/local_workflows.md) | [Prompt guide](./docs/video_prompt_guide.md)

Metis H3 Studio is a local MiniMax-H3 creation studio for Apple Silicon Macs, built natively with Rust + GPUI. H3 inference runs in a separate **mmh3 / Metal** subprocess, and image and video upscaling run in bundled **MLX Swift** helpers. No cloud API key or Python is required. The workflow is modeled on Tela-H3-Studio v0.4.9, but this is an independent implementation: it is not affiliated with Tela, Sfumato, or MiniMax, and it is not a full-featured replacement for Tela.

> The app bundle includes mmh3 and the two MLX upscaling helpers, but **no model weights or LoRA files**. For first use, point Engine & Models at an existing ComfyUI-format weights directory or download the files for your recipe. Model downloads are a separate online step that starts after you confirm the applicable license. Prompts and source media are never uploaded.

## Screenshots

![Metis H3 Studio — Generate workspace](./docs/images/wechat/generate-workspace.png)

| Storyboard | Gallery |
| :---: | :---: |
| [![Storyboard workspace — shot board, preview and properties](./docs/images/wechat/storyboard-workspace.png)](./docs/images/wechat/storyboard-workspace.png) | [![Gallery workspace — generated works, prompts and details](./docs/images/wechat/gallery-workspace.png)](./docs/images/wechat/gallery-workspace.png) |

Click a screenshot to open it at full size.

---

## Interface languages

Metis H3 Studio ships with nine interface languages: **简体中文, 繁體中文, English, Deutsch, Español, Français, 日本語, 한국어, Русский**.

- Switch instantly under Settings → Language (gear icon, top right); no restart is required. The choice is saved in `locale.json`.
- Only interface text changes. Prompts, job parameters, saved history, and raw third-party engine logs are not translated or rewritten.
- Copy lives in [assets/locales/](assets/locales/) and is copied to the app's `Contents/Resources/locales/` at build time. `cargo test --locked` checks resource coverage and placeholders; `METIS_LOCALE=en` can override the language from the command line.

## Requirements

- **System and chip**: Apple M1 or newer Apple Silicon Mac (arm64), macOS 26 or later. Intel Macs, NVIDIA GPUs, and CUDA are not supported. M1-series GPUs meet mmh3's Apple GPU family 7 gate and fall back to MPS when the Metal tensor-ops probe is unavailable. When a model does not fit, mmh3 keeps the layers that fit and streams the rest from disk. 4K and long jobs are limited by unified memory and joint-denoising limits.
- **Runtime**: the packaged app includes mmh3 (pinned version) and the RelayVSR / SeedVR2 MLX Swift helpers. Rust, Swift, and Python are not required to run the app.
- **FFmpeg**: video workflows require `ffmpeg` and `ffprobe` (`brew install ffmpeg`; the app searches `/opt/homebrew/bin` and `/usr/local/bin`). Standalone image upscaling does not require FFmpeg.
- **Disk space**: the base H3 recipe is 51.51 GB; `h3` + `swap` + `edit` together are 93.46 GB; the optional FastH3 patch adds about 2.7 GB. The default model directory is `~/.metis-h3-studio/models/`.
- **Model weights**: reuse an existing ComfyUI-format model root from Engine & Models, or download the files for the current recipe. Downloads use Hugging Face HTTPS by default, with `hf-mirror` available. Review the model license first; cancel, resume, and SHA-256 checks are supported. Do not treat identically named NVFP4, GGUF, or MLX files as INT8 ConvRot weights.
- **Build environment (source builds only)**: Xcode with the Metal toolchain, Rust with Edition 2024 support (Rust 1.100 was used locally), and Python 3. The first build also needs network access.

## Install

1. Get the Apple Silicon package: `Metis-H3-Studio-v0.1.9-macOS-arm64.dmg` (drag the app to Applications) or the matching `.pkg` (installs to `/Applications`), plus its `.sha256` file. It is also available from [GitHub Releases](https://github.com/yuchuangu85/Metis-H3-Studio/releases). This package is locally ad-hoc signed; it is not Developer ID signed or notarized.
2. Open Metis H3 Studio and go to Engine & Models from the top bar:
   - Choose Existing directory to point at a ComfyUI-format model root (reused in place, without copying);
   - Or review the files, destination, and sizes for the current recipe, confirm the license, and download.
3. Go back to Generate, pick a workflow (Text to Video, First / Last Frame, Multimodal Reference, H3 Image, and so on), fill in the prompt and parameters in the Properties panel on the right, then click Add to queue.
4. Follow progress and logs in the queue / Generation tasks page. Completed work appears in the Gallery, where it can be previewed, its settings reused, or the work deleted.

Default locations:

| Content | Default path |
| --- | --- |
| Settings, storyboard, queue | `~/Library/Application Support/Metis H3 Studio/` |
| Models | `~/.metis-h3-studio/models/` |
| Works | `~/Movies/Metis H3 Studio/` |

The model and output directories can be changed in Engine & Models. `--help` and `--doctor` never migrate models or rewrite settings.

## Main features

- **Native macOS workspace**: Rust + GPUI with no browser. Includes the Generate, Storyboard, and Gallery workspaces plus a Generation tasks page; Basic / Advanced modes; Light, Dark, and Follow system appearance.
- **Text to Video and H3 Image**: duration presets (5, 8, 10, 15, 20, 30, 45, 60 seconds, 2 minutes, 5 minutes) and custom integer durations from 5–300 seconds; 480p, 720p, 1080p, 4K, and portrait formats; output at 24 fps. H3 generates on a 17n+5 grid and crops to the exact requested size and frame count on delivery.
- **First / Last Frame and Multimodal Reference**: start / end frames and image / audio / video references; reference counts and durations are preflighted per mode.
- **Long videos**: automatic joint denoising by default, or `||`-segmented window relay. Windows are joined automatically within denoising-window or memory limits; going beyond them is rejected with a suggestion to split the shot.
- **Script timeline and storyboard**: paste a multi-shot timed script in Text to Video (one time range per line, Markdown headings, tables, and leading-bracket forms are supported); shots run independently and cut at the planned time marks. A storyboard holds up to 64 shots and supports sorting, reruns, and whole-board submission queued in shot order.
- **Advanced local workflows**: Viggle six-step swap (Swap / Edit, experimental), masked repaint and local refinement, RefMod compilation / generation, Ref2VA reference swap, cross-window joint denoising, and audio/video latent relay.
- **MLX upscaling**: RelayVSR and SeedVR2 (3B, 7B, 7B Sharp) can be used standalone or as automatic post-generation upscaling. The two MLX Swift helpers ship with the app; weights are selected separately.
- **Speed and quality options**: FastH3 four-step recipe, one-click Quality baseline and Fast High-Quality Preset, Sol-Attn, INT8-FP16 attention, two-stage draft sampling, and an optional Turbo mode. H.264 High bitrate scales with resolution; audio is 192 kbps AAC.
- **LoRA, LTX-Video, Wan 2.2, HunyuanVideo 1.5, and model switching**: add a LoRA when needed; switch between MiniMax H3, LTX-Video, Wan 2.2 (MLX-Ultra Q8) and HunyuanVideo 1.5 (480p T2V distilled MLX, with an optional PocketAI Q8 quantized backend) from the Model menu, and saved jobs keep their own model family. LTX/Wan/Hunyuan each require their external runner and weights; see [docs/ltx_video.md](docs/ltx_video.md) and [docs/wan22_hunyuan_video.md](docs/wan22_hunyuan_video.md).
- **Queue, history, and gallery**: jobs run one at a time; cancel, recover the previous run, or reuse settings from history. Works can be previewed (pause, frame step, scrub, mute, maximize inside the window) or opened in the system player. Missing, undecodable, or wrong-size files are never published as successful work.
- **Model reuse and caching**: enable Model reuse (experimental) in Engine & Models, or set `METIS_MODEL_REUSE=1`; consecutive jobs can reuse loaded models and cache the 16 most recent prompt contexts. Resources are released after 5 minutes idle, on cancel, or on quit.
- **Model and weight management**: local inventory, per-recipe download, SHA-256 verification, and license confirmation; `--verify-production-weights` verifies offline and `--install-production-weights ... --accept-model-licenses` installs from the command line. The weight manifest is [assets/checkpoints.json](assets/checkpoints.json).

## Documentation

- [Local workflows and acceptance boundaries](./docs/local_workflows.md)
- [Production weights: install and verify](./docs/production_weights.md)
- [Video prompt writing and examples](./docs/video_prompt_guide.md)
- [LTX-Video integration](./docs/ltx_video.md)
- [Quality baseline A/B record](./docs/ab_quality_baseline.md)
- [Speed and quality optimization notes](./docs/video_speed_and_quality_optimizations.md)
- [Code architecture](./docs/architecture.md)
- [Performance validation notes](./docs/reuse_and_queue.md)
- [Apple Silicon design notes](./docs/apple_silicon_minimax_h3.md)

## Build from source

Contributing: [project rules](AGENTS.md) · [development, checks and benchmarks](DEVELOPMENT.md).

Requires Apple Silicon macOS, Xcode, Python 3, and Rust. From the repository root:

```sh
./scripts/build-app.sh                   # Release .app with the Metal engine and both MLX helpers; no weights
./scripts/package-app.sh                 # DMG, PKG, and SHA-256 → dist/release/
open "dist/release/Metis H3 Studio.app"
"dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio" --doctor
"dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio" --render-batch jobs.json

cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
```

`./scripts/build-app.sh debug` writes `dist/debug/Metis H3 Studio.app` without replacing Release. Only the Studio binary uses Debug; mmh3 and both MLX helpers remain Release.

The first build downloads Cargo dependencies and the mmh3 source. Running `cargo run` alone does not bundle the engine; select an engine in Engine & Models or set `METIS_MMH3` and `MMH3_MODELS` before first launch. Use `METIS_STUDIO_HOME` for isolated tests. See the [technical notes](./docs/technical-notes.md) and [.github/workflows/](.github/workflows/) for additional build and CI details.

`--render-batch` accepts a single `[settings, request]` pair, an array of entries, or object entries with `settings`, `request`, and optional `out`. It prints one JSON status line per item on stdout, forwards engine/FFmpeg logs to stderr, refuses to overwrite an existing output, and removes each item's isolated scratch directory.

## Acknowledgements

- [mmh3](https://github.com/mmh3-org/mmh3) — the MiniMax-H3 Metal inference engine.
- [MiniMax-H3](https://huggingface.co/MiniMaxAI/MiniMax-H3) — models and weights.
- [MLX Swift](https://github.com/ml-explore/mlx-swift) and [MLX](https://github.com/ml-explore/mlx) — the MLX runtime for the upscaling helpers.
- [RelayVSR](https://huggingface.co/mlx-community/RelayVSR-bf16) and [SeedVR2](https://huggingface.co/mlx-community/SeedVR2-3B-mlx-int8) — models and community implementations.
- [ltx-2-mlx](https://github.com/dgrauet/ltx-2-mlx) — the optional LTX-Video MLX runner.
- [LBH-123-AI/Minimax_h3_latent_Upscaler](https://huggingface.co/LBH-123-AI/Minimax_h3_latent_Upscaler) — the 3D neural latent upscaler (Apache-2.0).
- [Veda-Sparse](https://huggingface.co/Veda-Sparse/Minimax-H3-T2VA-Veda-8NFE-600Step-Preview) — the learned sparse attention predictor.
- [FastVideo-FastH3-Comfy](https://huggingface.co/FastVideo/FastVideo-FastH3-Comfy) — the 8-step FastH3 v2 checkpoint.
- [Wan 2.2](https://huggingface.co/Wan-AI/Wan2.2-TI2V-5B) and [Wan2.2-TI2V-5B-MLX-Ultra](https://huggingface.co/ronovatr/Wan2.2-TI2V-5B-MLX-Ultra) — Wan 2.2 weights and mixed-bit MLX conversion; runtime [mlx-video-ultra](https://github.com/ronovatr/mlx-video-ultra).
- [HunyuanVideo 1.5](https://huggingface.co/hunyuanvideo-community/HunyuanVideo-1.5-Diffusers-480p_t2v_distilled), [hunyuanvideo-1.5-mlx](https://github.com/fredriklindstrom/hunyuanvideo-1.5-mlx) and [PocketAI HunyuanVideo 1.5 MLX](https://huggingface.co/PocketAiHub/HunyuanVideo-1.5-Distilled-MLX) — HunyuanVideo 1.5 weights, the official MLX runtime, and the optional community Q8 conversion/runtime.
- [Tela-H3-Studio](https://github.com/panxxpan/Tela-H3-Studio) — reference for workflows and interaction.

## License and third parties

Metis H3 Studio is licensed under the Apache License, Version 2.0; see [LICENSE](./LICENSE) and [NOTICE](./NOTICE). The bundled mmh3 license and notice are at `Contents/Resources/mmh3-LICENSE` and `mmh3-NOTICE` in the app. MiniMax-H3 weights, the FastH3 patch/checkpoints, the latent upscaler, Veda-Sparse, Viggle, LTX-Video, Wan 2.2/UMT5, HunyuanVideo 1.5, PocketAI weight conversions, RelayVSR, SeedVR2, the MLX runtime forks and any LoRA files remain under their upstream licenses. Review all dependency, weight, and material licenses before commercial distribution or redistribution.
