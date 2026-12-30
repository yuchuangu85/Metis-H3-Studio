# Metis H3 Studio：Apple Silicon 原生 MiniMax-H3 设计方案

**状态：技术选型与验收方案。首版交付范围、启动方式和验证边界见[技术说明与验收边界](./technical-notes.md)。** 已核对参考项目、上游源码和本机硬件能力；本机已用小型与合成权重完成 Metal 采样、解码及 MP4 出片；未用生产权重验收，不承诺生产耗时、内存峰值或画质。

## 1. 产品目标与选型

用 **Rust + GPUI** 构建 macOS 原生创作工作台。以 `Tela-H3-Studio v0.4.9` 的用户工作流作为功能对照，不移植其 Python/HTML 实现，不照搬 CUDA 专用参数。首要目标是让本地音视频生成稳定可用，再在相同质量约束下缩短端到端耗时。

| 角色 | 方案 | 选择依据与代价 |
| --- | --- | --- |
| 首选集成基线 | **mmh3 / Metal**，锁定 `63594b5` | 已有 Rust 音视频生成、首尾帧、多模态参考、H3-Image、部分 LoRA/加速配方，以及原生媒体输入输出；无需重写模型。项目仍早期，不能依赖其内部接口长期稳定。 |
| MLX 对照 | **mlx-serve / MLX**，从已支持的 H3/FastH3 配方开始 | 检验 MLX 算子、内存调度及实际速度；它是独立的推理实现，有 Python/MLX 运行时和打包成本，不默认进入正式产品。 |
| 可选对照 | **[h3.c / Metal][h3c]** | 有 C 库接口和本地 H3 管线，可用于兼容性对照；需要 FFmpeg/ffprobe，首期不并行维护第三个产品后端。 |

参考项目的渲染路径是 `浏览器 → FastAPI → tela render 子进程 → 成片与元数据`，而非 Studio 自己做模型推理（参考包 `README.zh-CN.md:9–13`、`studio/app.py:5918–5937,10968–10977`）。上游 `tela` 是 C++/CUDA 引擎，所核对版本未提供 macOS Metal/MLX 后端。桌面工作流和推理能力必须分别验收。

## 2. mmh3 有没有针对 MLX 优化的模型？

**在已核对的 mmh3 公开版本中，没有找到官方 MLX 执行后端、专用 MLX checkpoint 或面向 MLX 的转换流程。它针对的是 Apple Silicon 的原生 Metal，而不是 MLX 框架。** 核验时公开 HEAD 与所选版本均为 `63594b5070ac7a83403418362c759aab006e207f`。

- **模型文件。** mmh3 的 Metal 与 CUDA 后端使用同一套 checkpoint。默认视频配方包含 ComfyUI 格式的 FL2VA INT8 ConvRot DiT、Qwen3-VL-32B INT8 ConvRot 文本编码器、音频 VAE，以及配套的视频 VAE 和 FastH3 补丁。详见 [模型清单][mmh3-models]。
- **执行加速。** 在支持平台，mmh3 用 Metal Performance Primitives（MPP）执行 DiT 的 INT8/FP16 矩阵乘，M5 可利用 GPU Neural Accelerators。Attention 默认 FP16；也提供 DiT 的 `int8-fp16` 选项，即 INT8 Q/K 计算分数、V 和概率保持 FP16，不等于支持 CUDA 的 `int8-fp8`。这是 GPU 矩阵加速，不是独立 Neural Engine（ANE）。详见 [Metal 后端][mmh3-metal]及 [Cargo 功能开关][mmh3-cargo]。
- **格式兼容。** `.safetensors` 是容器，不是量化协议。mmh3 检查 `int8_tensorwise`、`convrot=true`、`convrot_groupsize=256` 等元数据，并按 Hadamard 变换语义执行。不能把这类权重直接交给 MLX 仿射量化矩阵乘，也不能仅凭同名文件判断兼容。有些独立实现可以显式适配同一来源的权重；要使用该实现明确支持的布局和配方，并验证数值，不能默认互换。
- **项目决策。** 首期复用 mmh3 的 Metal 路径，不为“使用 MLX”而转换权重。MLX 对照从 [mlx-serve][mlx-serve] 明确支持的模型配置开始。只有比较条件和数值契约一致时，才能把差异归因于执行后端；不同蒸馏版本、量化或步数只能比较完整生成方案。

## 3. 模型与本机边界

### H3 不是只有文本和视频

[MiniMax 公布的 H3-Base][h3] 包含 FL2VA（文生音视频、首尾帧）和 Ref2VA（图、音频、视频参考）。它使用 H3 tokenizer 与 Qwen3-VL-32B 的第 50 层隐藏状态，通过联合 DiT 预测音视频 latent，再由 VisualVAE 和 AudioVAE 解码。官方架构的 Omni Transformer 为 33B，其中约 13B 的 AdaLN 分支可预计算缓存，不代表每个部署版本都会加载完整 33B。

- Tela Studio 模型目录标注 Qwen3-VL-32B INT4 文件约 **14.73 GB**、INT8 ConvRot 约 **27.1 GB**；并非原方案的 4.5 GB。这些是参考项目的文件体积，不是 mmh3 支持所有这些变体的证据，也不是运行内存峰值。
- mmh3 的 Metal 文档估算基础模型约需 **55 GB 磁盘**。下载前按选定模型及校验、临时文件空间计算；Ref2VA、H3-Image 等扩展额外占盘。
- 官方发布的两个 checkpoint 已做 CFG 蒸馏；采样器、步数与 guidance 应以具体模型和配方为准。不默认启用“前半双分支、后半关 CFG”。
- **ConvRot 是量化相关的 Hadamard 变换，不是 MM-RoPE。** Norm/量化/GEMM、Q/K norm/MM-RoPE/attention 与 SwiGLU 是不同数据流，不预设把它们合成一个 kernel。参见 [mmh3 元数据校验][convrot-metadata]和 [Metal 实现][convrot-metal]。
- 官方初版未公开原生稀疏 attention 实现，也未开放 Context-IR 和 Regenerate-2K。第三方 FastH3/VSA、滑窗或超分是各自的实现，不能标为官方闭源能力的等价复现。

### 本机环境（前轮现场探针）

| 项目 | 记录 |
| --- | --- |
| 硬件与系统 | M5 Pro、20 核 GPU、64 GiB 统一内存；macOS 27.2.1、arm64、Metal 4 / Apple GPU family 10。 |
| Metal 推荐工作集 | `recommendedMaxWorkingSetSize ≈ 51.84 GiB`，是性能建议，不是硬阈值或应用独占额度。仍需给系统、GPUI、媒体和临时分配留余量。 |
| 页大小 | 16 KiB。映射对齐、读盘/首次触页、张量可用和实际驻留需要分别测量。 |
| 构建与分析 | 安装了 Xcode 27.2；显式指定其 `DEVELOPER_DIR` 能找到 Metal System Trace。前轮缺失的 Metal 编译组件已补齐（27B47），并用于本机两款 MLX 超分 helper 构建。 |
| 媒体 | 系统枚举到 H.264、HEVC、ProRes 硬件编码器；实际编码会话是否走硬件路径需另测。 |

不要求用户改全局 `iogpu.wired_limit_mb`，也不从该 sysctl 的值推导可用 GPU 内存。以上不是实际生成证据。

### 更早的 Apple silicon（M1 系列）

支持范围覆盖 Apple M1、M1 Pro / Max / Ultra 和后续 Apple silicon（arm64），系统仍需 macOS 26 或更新。mmh3 的 Metal 入口要求 `macOS 26 + supportsFamily(.apple7)`；Apple 的 `apple7` 对应 A14 / M1 系列 GPU，Metal 4 也覆盖 M1 及以后。M1 不含 M5 才有的 GPU Neural Accelerators：`supports_tensor_ops()` 的 fragment 探测决定默认走 MPP INT8/FP16，还是回退到 MPS FP16 / FP32；MLX 的 NAX 同样只在满足条件的 GPU 上启用，M1 使用普通 Metal kernel。两者都是性能路径，不是启动门槛。神经隐空间超分权重（`--latent-upscaler`）只支持带 GPU 矩阵单元的 M5 及更新芯片，M1–M4 会跳过并回退为双线性草稿上采样；H3 完整权重约 48GB，M1 机器内存较小时引擎会按层流式加载，速度会明显变慢。

内存按可用工作集自适应：默认 DiT 约 20.97 GB、文本编码器约 27.14 GB。64 GB 更利于整模型加载；空间不足时 mmh3 保留放得下的层，其余层在运行时从磁盘读取（上游文档记录了 24 GB Mac 的例子）。32 GB 能运行，但可能明显更慢，4K 与长窗口还会受联合去噪上限约束。`--doctor` 会显示当前芯片与统一内存。

验收状态：本仓库的性能与内存记录来自 M5 Pro，尚无 M1 实机数据。可在 M1 上运行 `mmh3-tools device` 与 672×384 / 73 帧 / FastH3 4 步短文生视频，记录 `tensor operations`、`recommendedMaxWorkingSetSize`、是否出现 `keeping N of 52 DiT blocks` 以及每步耗时。

## 4. 架构与能力边界

```text
Metis H3 Studio.app
  GPUI：新手 / 专业工作区、素材与参数、播放器、队列、画廊
    Rust 应用核心：任务持久化、模型注册、能力校验和结果归档
      本地推理进程：mmh3 / Metal（首选）；MLX（对照）
      媒体层：AVFoundation / CoreVideo / VideoToolbox
```

- **后端边界。** 先用固定版本 CLI 验证；产品化时将后端放进 App 管理的独立辅助进程，以 UDS 或 stdio 传输版本化请求、进度和文件引用，不跨进程传模型张量或逐帧 RGB。需要模型热驻留时复用长驻进程，不把临时 HTTP 适配当成永久接口。
- **队列与恢复。** 单 GPU 默认一条生成任务；下载、校验和轻量准备可并行。Rust 应用核心统一维护队列、进度和历史。运行中取消优先在采样步或解码块边界实现；现有 [mmh3 服务][mmh3-server] 的运行中 DELETE 返回 409，首期无合作取消时，只能受控终止并回收本 App 拥有的任务进程，再验证能够接下一条任务。成片先写临时文件，校验后提交；失败或取消不得进入成功画廊。
- **媒体。** 首期复用 mmh3 的 H.264/AAC MP4 输出。成片播放验证 AVFoundation → CVPixelBuffer → GPUI surface，显式处理像素格式、色彩范围、时间戳和音画同步。只有测到传输瓶颈再做 IOSurface 共享与 GPU 色转；使用有上限的 buffer pool 和背压。VideoToolbox 负责编码，容器/音轨封装需独立处理。HEVC/MP4、ProRes/MOV 都是后续各自验收的导出选项。
- **接口与发布。** 首发目标是 arm64 `.app`，可包含签名的辅助进程和 Metal 资源，权重外置。不要求单 Mach-O 或 25 MB 体积。按需添加 CLI、HTTP/MCP；OpenAI 视频协议兼容是独立验收项，不能把 mmh3 的 `/v1/generations` 称为 OpenAI 视频兼容接口。参考 HTTP 服务没有认证，不对外暴露。

| 功能对照 | 实施安排 |
| --- | --- |
| 文生音视频、图生/首尾帧、图/音频/视频参考、H3-Image | mmh3 上游已有相应路径；逐项本机验证后开放，不默认任意素材数量或分辨率可用。 |
| 新手/专业、拖放素材、预检、进度、取消、历史、画廊、复跑、模型下载管理 | Metis 自行实现；用功能测试和原生 GUI 验收。进阶补主题、简繁英、提示词辅助及 HTTP/MCP。 |
| 故事板、长视频/分窗、部分 LoRA/采样配方 | 工作台分别记录逐镜参数和后端能力；按具体模型、版本和配方验证，不复制 CUDA 开关。 |
| Viggle Remake 换人、蒙版局部编辑、RefMod、RelayVSR/SeedVR2 | 已在固定 mmh3 基线上扩展 Metal：专用 Viggle Swap/Edit、动态蒙版 latent 重绘、多成员 RefMod 与联合分窗；两款独立 MLX Swift helper 负责图像与视频超分。小型 Metal 实验通过，不代替生产画质/性能验收。详见[本地执行与验收矩阵](local_workflows.md)。 |

## 5. 性能策略与基准

### 先建立基线，再决定优化

1. **分阶段驻留。** 分开测文本/参考编码、DiT、音视频 VAE、媒体导出。优先使用后端现有的整模型/分层驻留、流式读盘和空闲卸载；重复任务根据内存压力选择保留热模型。缓存只在模型、量化、tokenizer、LoRA、输入和有关参数身份一致时复用。
2. **测内存而不是猜。** 分别记录 GPU allocator 的 active/cache/peak、进程物理内存、系统内存压力及 swap 变化，不能相加或互相替代。Rust RAII 不保证 GPU 工作结束、缓存清空或物理内存立即回收。控制 VAE 分块边界、时间上下文及导出背压，不预定每 8 帧分块或固定峰值。
3. **证实格式瓶颈才改封装。** 优先读取现有 checkpoint，分开计量索引、映射、首次触页、权重准备。16 KiB 页或 `mmap` 不自动提供零拷贝与毫秒级模型冷启；仅在 profiling 证实收益后评估对齐、预打包或流式方案，不把 `.h3pack` 当成前置任务。
4. **用形状和 trace 确认硬件路径。** 对比现有 MPP INT8/FP16、attention 与兼容量化方案；不把 NVIDIA NVFP4 当成 Apple 默认，也不宣称量化无损。MLX 的 NAX 是否可用受构建、系统和 GPU 条件限制，是否命中还看算子、形状、精度和布局。结合 [MLX v0.32.5 的设备检查][mlx-device]、运行时探针和 Metal System Trace 验证，而不是看到 M5 就判定所有算子走 NAX。
5. **优化热点而不是先写内核。** 先用现成融合算子；若 MLX 路径被选中，优先用[官方 custom Metal kernel][mlx-kernels] 与所锁版本的 C API，确需外部资源互操作或自定义 Primitive 时才加窄桥接。图内调度不保证单个 CommandBuffer 或零同步；非连续布局也可能触发复制。TeaCache、稀疏和减少采样步数作为独立速度档位，必须过画质门槛。

### 记录与判定

| 维度 | 要求 |
| --- | --- |
| 可复现输入 | 固定机器、电源与热状态、构建 SHA、checkpoint/配方内容哈希、精度、prompt、seed、参考素材、画幅、帧数、步数、采样器及导出格式。起点可用上游文档中的 **672×384 / 73 帧 / 4 步 FastH3**，再扩充首尾帧、参考、H3-Image 和压力用例。 |
| 冷热分开 | 分开记录 UI 可用、后端启动、有无 OS 文件缓存、模型 ready、首次出片和热驻留复跑。拆分加载、编码、逐步去噪、VAE、导出耗时；报告重复次数、P50，样本足够才报告 P95。 |
| 正确性与质量 | 验证结果可解码、分辨率和帧数正确、时间戳连续、音轨与画面同步，无 NaN/Inf 或坏帧。固定输入比较提示词贴合、参考保持、运动连贯与音画质量；不要求不同精度产生逐像素一致结果。 |
| 可靠性与收益 | 记录峰值内存、压缩/换页变化、取消与下一任务恢复、GUI 响应。优化必须在明确的质量和内存约束下带来可复现的收益；不外推上游不同 Mac 的跑分，也不预承诺 2×、100ms 模型冷启、零 swap 或 90% GPU 利用率。 |

## 6. 实施里程碑

| 阶段 | 可交付结果与退出条件 |
| --- | --- |
| **P0：本机推理基线** | 核对开发组件、盘量和权重许可；固定 mmh3 构建与模型清单，分别生成可播放的文生音视频、首尾帧、Ref2VA 和 H3-Image 样片，记录性能及错误、取消、后端重启足迹。 |
| **P1：GPUI 工作台闭环** | 跑通参数/素材 → 持久化队列 → 本地生成 → 成片播放 → 历史复跑；验证原生界面不被推理阻塞，失败和取消不会发布残缺产物。 |
| **P2：逐项功能对齐** | 建立功能验收矩阵，按模型与受支持参数补故事板、配方、编辑和超分；未验证项保持不可用，不静默切换后端或降级。 |
| **P3：性能与发布** | 在 P0 已有正确性基线上尽早完成 Metal/MLX 对照；有明确持续收益才引入第二正式后端。完成 arm64 `.app` 的签名、公证和独立环境验收。 |

## 7. 许可与参考

Tela Studio 的 [Source-Available Community License][studio-license]、tela 引擎的 [BUSL-1.1][tela-license]、mmh3 的 [MIT 与 NOTICE][mmh3-notice]、[MiniMax H3 Community License][h3-license] 适用于不同部分。以参考包的公开功能和交互作为验收依据，不直接翻译其实现或复制资产。模型、量化衍生权重、补丁和 LoRA 还需逐项审查下载、商用和再分发条件；本轮未完整验证模型许可正文，不将引擎 MIT 推及权重。

[mmh3-cargo]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/Cargo.toml
[mmh3-models]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/docs/models.md
[mmh3-metal]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/docs/metal.md
[mmh3-server]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/docs/server.md
[mmh3-notice]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/NOTICE
[convrot-metadata]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/crates/mmh3-core/src/safetensors.rs#L107-L115
[convrot-metal]: https://github.com/mmh3-org/mmh3/blob/63594b5070ac7a83403418362c759aab006e207f/crates/mmh3-metal/src/model.rs#L878-L880
[h3]: https://github.com/MiniMax-AI/MiniMax-H3/blob/199b7d0e1fd95e7b3eafa8c15eca692534142427/README.md
[h3-license]: https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE
[mlx-serve]: https://github.com/ddalcu/mlx-serve/tree/99835e0e202a414a7045d67b40f495364eed6358
[h3c]: https://github.com/antirez/h3.c/tree/8974cc055ea9c02fcd14cc27dfda3e1027c05153
[mlx-kernels]: https://ml-explore.github.io/mlx/build/html/dev/custom_metal_kernels.html
[mlx-device]: https://github.com/ml-explore/mlx/blob/cfc675e9e59cb6ee29a647cf8fe87ef844eff879/mlx/backend/metal/device.cpp#L1052-L1070
[studio-license]: https://github.com/panxxpan/Tela-H3-Studio/blob/v0.4.9/LICENSE
[tela-license]: https://github.com/sfumato-ai/tela/blob/181e218e45b15e0d383b516f39f5855f22948f0a/LICENSE
