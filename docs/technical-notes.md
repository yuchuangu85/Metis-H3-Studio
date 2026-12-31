# Metis H3 Studio · macOS

> 新用户入口：**[English README](../README.md)** · **[中文总览](../README.zh-CN.md)**。以下为原有技术说明与验收边界。

用 Rust + GPUI 构建的本地 MiniMax-H3 创作工作台，以 Tela-H3-Studio v0.4.9 的工作流为参照。H3 在独立的 **mmh3 / Metal** 子进程推理，图像与视频超分使用本地 **MLX Swift**。无需云端 API 密钥或 Python；视频生成队列需要 `ffprobe` 验收产物，高级视频工作流还需要 `ffmpeg`（Homebrew 的 `ffmpeg` 包包含两者）。当前是可运行的首版，**不是 Tela 的全功能替代品**。

**高级模式：** [Viggle Swap/Edit、蒙版重绘、多成员 RefMod、MLX 超分与联合分窗：使用条件和验收边界](./local_workflows.md)。

**生产权重：** [H3 / Viggle Swap / Edit 的离线校验、按需安装和真实权重短片验收](./production_weights.md)。

**视频提示词：** [写法、4 条可复制范例与案例网站](./video_prompt_guide.md)。

**LTX-Video（可选）：** [外部 ltx-2-mlx MLX 运行器、手动准备权重与模型切换规则](./ltx_video.md)。LTX-Video 独立于 mmh3，不随 App 打包，只支持文生视频 / 首尾帧。

**质量基线：** [A 组默认参数（5 秒 / 720p / 20 步 / 无 LoRA / seed 42）与 A/B 对照记录](./ab_quality_baseline.md)。属性面板的「使用质量基线」可一键恢复。

**速度与画质优化：** [Sol-Attn / INT8-FP16 / 两阶段草稿采样、自适应高码率导出与跨任务常驻/提示词缓存说明](./video_speed_and_quality_optimizations.md)。属性面板的「高速高质量预设」可一键启用。

## 启动与第一次生成

1. 双击 `dist/release/Metis H3 Studio.app`，或在仓库运行 `open "dist/release/Metis H3 Studio.app"`。构建产物已包含 mmh3；模型未随包分发。
2. 在顶部 **生成** 工作区的生成方式菜单中选择文生视频、首尾帧、多模态参考或 H3 生图；点击顶部「引擎与模型」或底部状态栏的引擎状态进入该页，选择已有 ComfyUI 格式权重根目录，或下载当前配方所需模型。界面先列出文件、目标目录及体积；确认模型许可后才下载。默认为 Hugging Face HTTPS，大文件使用独立临时目录，支持取消、续传、SHA-256 校验；已有文件不覆盖、不默认宣称已校验。
3. 在右侧 **属性** 面板输入场景、运动和声音描述。文生视频默认 **5 秒 / 720p（质量基线）**，在「输出与采样」可选 **5、8、10、15、20、30、45、60 秒、2 分钟、5 分钟**，或用 **自定义** 输入 5–300 的整数秒；分辨率可选 **480p、720p、1080p、4K（3840×2160）**，并可选择竖屏版本（宽高互换，例如 1080×1920、2160×3840）。按 24 fps 精确导出；H3 内部画布向上对齐后居中裁切。长片会自动分窗：单镜头在联合去噪的窗口和内存上限内自动联合去噪；超过上限会拒绝并提示拆分，不会退回重复提示词的逐窗接力。时间段脚本的镜内长段也按同样规则自动联合，超出时需拆成更短镜头；需要逐窗接力时必须用 `||` 为每个窗口提供一个分段。不是拉伸或循环短片。1080p/4K 和长时长会大幅增加推理成本，4K 长片还会受联合去噪内存上限约束；建议先用质量基线（5 秒 720p、20 步）试片，想快速看动作可临时切 480p + FastH3。手动原生网格及历史参数仍可用；原生帧数遵循 `17n+5`。基础配方 20 步，FastH3 的 4 步需要配套补丁，不是把基础模型任意改成 4 步。
4. 选择顶部工具栏的 **加入生成队列**。任务逐个运行，进度显示在底部队列；底部状态栏汇总引擎状态、各任务状态数量和当前选中任务状态；点击队列的展开按钮进入 **生成任务**，可取消、查看任务信息，在历史中复用参数。**故事板**可保存当前参数、排序和整板提交；每镜独立成片，不自动拼接。
5. 成功结果在 **作品** 工作区出现缩略图。选中作品后，在右侧信息面板的「删除」中确认，可永久移除该作品的本地文件、缩略图和任务记录；正在被排队或运行任务使用的文件不会删除。生成页与故事板预览中的视频可直接播放、暂停、逐帧查看、拖动进度、静音和最大化预览（在应用窗口内放大视频，不切换窗口全屏），也可从系统播放器打开；静态图使用系统查看器。缺失、不可解码或尺寸不符的结果不作为成功作品发布。

默认数据：`~/Library/Application Support/Metis H3 Studio/`（设置、故事板和队列），模型默认在 `~/.metis-h3-studio/models/`，作品在 `~/Movies/Metis H3 Studio/`。**引擎与模型** 可更换模型和作品目录；右上角齿轮的 **设置** 可切换外观与界面语言。建议使用本地 APFS 卷（原子发布用硬链接）。模型下载可能需要数十 GB，网络不可达时可改选已有的兼容权重。不要把 NVFP4 或任意 MLX 同名文件当成兼容模型。

仅桌面启动会在取得队列锁后迁移旧版默认模型目录。目标为空或不存在时，迁移后同步更新待执行任务的默认模型路径。若目标非空或迁移失败，保留旧目录并在工作台提示，不合并或覆盖模型。自定义目录不自动迁移。查看 `--help` 或 `--doctor` 不会迁移模型或改写设置。

生成任务页固定显示运行项，其余任务按最近优先每页 120 条展示。故事板保存完成后才能提交整板。

## 切换模型（LTX-Video）

生成工具栏的「模型」菜单可在 MiniMax H3 与 LTX-Video 之间切换。切换会保存到设置，并按模型能力收窄生成方式：LTX-Video 只保留文生视频和首尾帧，清空 FastH3 / LoRA / 时长预设 / 后置超分，H3 的 17n+5 帧数会改算为 LTX 的 8n+1（例如 5 秒 → 121 帧），分辨率也改用 32 的倍数画布。已保存的镜头和已入队任务保留各自的模型族，可混合提交。

LTX-Video 通过外部 `ltx-2-mlx` MLX 运行器执行，需要手动准备运行器与本地模型包，在「引擎与模型」的 LTX-Video 区域指定路径；详见 [docs/ltx_video.md](./ltx_video.md)。

## 按脚本时间轴生成

在「文生视频」使用时长预设或自定义秒数时，可粘贴多镜头脚本。支持每行一个时间段、以时间段开头的 Markdown/制表符表格、「镜头 1【0–5 秒｜街景】」加正文，以及行首带括号的「(0-5秒)正文」（也可写作「（0–5秒）」「[0-5s]」，后续未标时间的行归入同一镜头）。第一个时间段之前的标题和备注不会进入任何镜头。时间写法无法识别、段落不连续或某镜缺少内容时，提交会被拒绝，提示会指出出错的行号与原因，并附上正确示例。例如选择 10 秒，再输入：

```text
0–5秒：黄昏，固定远景。街角咖啡店亮灯，传来轻微街声。
5–10秒：切到店内。店主将热咖啡递给坐在窗边的客人。
```

从 0 秒起按顺序填写连续、不重叠的整数秒时间段；最后一镜必须在所选时长结束。不同镜头各自推理，按时点硬切；镜内长段在联合去噪上限内自动联合，超出时需拆成更短镜头。时间轴不自动延长音轨，也不保证跨镜人物身份一致。表格之外的全片备注不会自动分配到每镜；必要的环境、人物、台词或声音条件请写进对应镜头。`||` 接力仍可用，但每个窗口必须对应一个分段。时间轴和单窗口任务不能使用 `||`，表格中的空列请用 `| |` 表示。

## 模块与性能

[架构与依赖检查](./architecture.md) 说明 UI 六组状态、模式规则、队列快照与分镜调度。[性能验证记录](./reuse_and_queue.md) 列出队列读测试和 Metal 短镜头、联合分窗、混合镜头对照的复测命令和适用范围。

## 构建与检查

在「引擎与模型」开启「模型复用（实验）」，或用 `METIS_MODEL_REUSE=1` 启动 Studio / `--local-workflow`。工作流可在镜头和分窗之间复用 DiT；桌面队列还可在相邻的兼容 H3 任务间保留会话，空闲 5 分钟释放。后置超分不借用跨任务常驻引擎。复用默认关闭，减少加载次数不一定缩短总耗时。具体条件见[队列与模型复用验证](reuse_and_queue.md)。可在后端日志中查看 `Metis local session: reused DiT`。对比同一多镜头或长片请求开启/关闭复用，可运行 `python3 scripts/benchmark-model-reuse.py STUDIO SPEC EVIDENCE_DIR`：脚本交替运行并记录总耗时、DiT 加载耗时、复用次数和最大 RSS，核对解码哈希是否一致。本机双镜头 5 秒 480p FastH3 的单次样本中，关闭复用 130.1 秒（两次加载合计 22.7 秒），开启复用 136.3 秒（一次加载 11.8 秒），因此默认仍关闭；请用脚本在自己的任务上复测。

对比单条视频推理性能可运行 `python3 scripts/benchmark-single-video.py STUDIO SPEC BASELINE_MMH3 CANDIDATE_MMH3 EVIDENCE_DIR`。脚本使用同一份 5 秒定时文生视频请求，交替运行两个本地引擎，记录采样、加载、解码提交、总耗时和最大 RSS，并核对完整解码的音视频哈希。哈希相同仅证明该样本输出相同；单机计时不代表所有设备的性能。

本机 Apple M5 Pro 的 5 秒 480p FastH3（4 步）样本中，单块 VAE 解码和帧提交分别用时 17.0、19.1 秒，双块批处理用时 17.1、19.4 秒，且两组对照的最大 RSS 都更高。四次输出的解码音视频哈希一致，但未观察到稳定的总耗时改善，因此保留逐块解码。

用新版引擎运行同一请求时，设置 `METIS_DIT_PROFILE=1` 可在后端日志中查看每个本地 DiT 前向的 `metis-dit-profile` 记录。该开关会同步 GPU，仅用于定位瓶颈；基准脚本会关闭它。同一 480p 样本的 4 步剖析中，注意力段（含归一化、打包和投影）合计 45.4 秒，MLP 段（含归一化和残差更新）合计 32.4 秒，其余记录约 0.2 秒。该样本未启用权重流式加载。剖析输出的解码音视频哈希与原样本一致，不代表其他配方也具有相同耗时分布。

Apple Silicon，构建脚本需要 Python 3 读取 Cargo 产物信息。建议 macOS 26+、完整 Xcode 和支持 Edition 2024、标准库文件锁的 Rust（本机使用 Rust 1.100）。从项目根目录运行：

```sh
./scripts/build-app.sh                   # Release .app，含 Metal 引擎与两款 MLX 执行器，不下载权重
./scripts/package-app.sh                 # Apple Silicon 的 DMG / PKG 与 SHA-256 → dist/release/
open "dist/release/Metis H3 Studio.app"
"dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio" --doctor
./scripts/check.sh                      # 日常快速检查
./scripts/check-all.sh --fetch          # 完整验收，允许首次取得 GPUI 测试依赖
```

`./scripts/build-app.sh debug` 生成 `dist/debug/Metis H3 Studio.app`，不覆盖 Release。只有 Studio 主程序使用 Debug，mmh3 和两款 MLX 执行器仍使用 Release。`build-app.sh` 不传参数等同于 `build-app.sh release`。`package-app.sh [应用路径] [输出目录]` 默认打包 Release 应用，拒绝 Debug 应用。验证脚本只使用 `dist/release/` 下的应用，不回退到旧目录。

`.github/workflows/ci.yml` 对 `main` 推送、PR、`v*` tag 和 `workflow_dispatch` 运行。`checks` 用 `./scripts/check.sh --ci --fetch` 执行分层与规模检查、格式、严格 Clippy、全目标测试、ShellCheck、离线脚本和 GPUI TestWindow，归档健康报告。另有只读的 `governance.yml` 定时压力测试，不触发发布。命令和证据边界见[开发指南](../DEVELOPMENT.md)。

`package` job 在 `macos-26` arm64 runner 上认证 `uname -m == arm64`，构建并上传 Apple Silicon 的 `.dmg`、`.pkg` 及 SHA-256；`v*` tag 还会校验 tag 与 App 版本一致，并用 GitHub CLI 创建或更新同版本 GitHub Release。需要 FFmpeg + VideoToolbox 的端到端合同测试（`tests/workflows.rs` 的 `local_media_contracts`）不在每次推送运行：手动触发 CI 并勾选 `local_media` 输入即可运行 `local-media` job（`gh workflow run ci.yml -f local_media=true`）。手动 CI：`gh workflow run ci.yml`。发版：推送与 App 版本一致的 `v*` tag（例如 `git tag -a v0.1.9 -m 'Metis H3 Studio v0.1.9' && git push origin v0.1.9`）。

首次构建需要下载 Cargo 依赖和 mmh3 源码。单独运行 `cargo run` 不会自动打包引擎，可以在「引擎与模型」指定，或在首次启动前传入 `METIS_MMH3=/absolute/path/mmh3`、`MMH3_MODELS=/absolute/path/models`。隔离测试使用 `METIS_STUDIO_HOME`。分发脚本使用本地 ad-hoc 签名，未做 Developer ID 签名与公证。

## 对标范围与证据

| 功能 | 本版状态 |
| --- | --- |
| 文生视频、首/尾帧、图/声/视频多参、H3-Image | 已接真实 mmh3 CLI。基础文生视频在本机用生产权重（1 步管线测试，非画质基准）生成并完整解码了精确 5 秒、854×480、120 帧的有声 MP4；不据此宣称其他模式或长片完成生产验收。视频支持 H.264 MP4 参考，图像支持 PNG/JPEG。 |
| 基础 / FastH3 配方、可选 LoRA、素材拖放、新手/专业面板 | 已接入；LoRA 需与所选底座匹配，不做任意组合的质量保证。 |
| 模型管理 | 本地目录清单及按模式下载；固定来源/版本与 LFS 哈希见 `assets/checkpoints.json`。本机已下载并逐一校验基础文生视频四个文件（51.51 GB）；其他配方另行验收。 |
| LTX-Video | 通过外部 `ltx-2-mlx` MLX 运行器接入文生视频 / 首尾帧；工具栏「模型」菜单切换，按模型族校验并写入 `Request.family`。运行器与权重不由 App 打包或下载；蒸馏/LoRA/时长/参考等 H3 专属能力未接入。 |
| 故事板、队列、历史和作品 | 顺序保存/复跑、取消、异常退出状态恢复；已结束任务保存参数及路径。不是断点续推，也不是自动连续长视频。 |
| 播放 / 输出 | 系统检查视频轨、音轨、可解码首帧及尺寸，保存预览；不等于逐帧质量、口型或整段音画同步已验收。 |
| 本地高级任务 | 已接专用 Viggle Swap/Edit、动态蒙版 latent 重绘与局部精修、多成员/多模块 RefMod、图像与视频 MLX 超分及后置串联、跨窗联合去噪与音视频 latent 接力；详见高级模式文档。 |
| 尚未对齐 | 生产权重的五项同素材验收、RefMod 曲线、全部窗口策略、Viggle 自动选人/卷帘，以及 ComfyUI 导入、AI 写词、三语、HTTP/MCP。 |

本机编译且运行了固定 `63594b5070ac7a83403418362c759aab006e207f` 的 mmh3 Metal 构建；设备探针报告 `Apple M5 Pro`、`tensor operations true`。已另用小型/合成 checkpoint 在此机生成并完整解码五个有音轨的短 MP4（Viggle Swap/Edit、重绘、RefMod、联合分窗）；不是生产速度或画质基准。集成测试使用**合成 H.264/AAC 媒体和测试子进程**，验证系统解码、尺寸、画廊缩略图、失败/取消不发布和历史恢复。未把测试文件混入正式作品库。

当前实测硬件只有 M5 Pro。Apple M1 系列 GPU（Apple GPU family 7）满足同一 mmh3 门槛，Metal tensor-ops 不可用时有 MPS / FP32 回退路径；但 M1 实机的速度、内存峰值与长任务行为尚无本仓库数据。`--doctor` 会显示当前芯片与统一内存；`mmh3-tools device` 可查看 `tensor operations` 与工作集。

架构、许可边界及实测计划见 [Apple Silicon 设计文档](./apple_silicon_minimax_h3.md)，代码模块分层见 [代码架构](./architecture.md)。应用独立实现，未复制 Tela UI 或 CUDA 引擎。mmh3 的 LICENSE/NOTICE 打包在 App 的 Resources 中；商业再分发前仍需审查所用依赖、权重及 LoRA 许可。

## 界面语言

在右上角齿轮的「设置 → 界面语言」切换简体中文、繁體中文、English、Deutsch、Français、Русский、한국어、日本語或 Español，立即生效，选择保存在本地 `locale.json`。提示词、任务参数、已有历史和第三方引擎原始日志不会被翻译或改写。

文案在 [assets/locales/](../assets/locales/) 下，打包时作为独立 JSON 文件复制到 App 的 `Contents/Resources/locales/`，不是编译进 Rust。维护译文时保持各文件的键和占位符一致；例如 `{0}` 是位置参数，`{profile}` 是命名参数，可调整它们在译文中的顺序。新增语言可复制现有 JSON 后以语言代码命名，并提供 `locale.name`；应用启动时读取资源，设置面板会列出它。缺少单个译文时回退到英文、简体中文。使用 `cargo test --locked` 检查资源覆盖和占位符；命令行可用 `METIS_LOCALE=en` 临时覆盖。
