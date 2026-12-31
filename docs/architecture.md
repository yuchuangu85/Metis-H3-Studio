# 代码架构与模块边界

项目按“表现层 → 应用层 → 编排层 → 工作流层 → 基础层”分层。新增功能应沿着这个方向依赖，避免低层模块反向引用 `queue`、`ui`、`runtime` 或 `validation`。

## 规模与维护重点（2026-12-31，治理前快照）

按 `scripts/check-architecture.py` 的模块归属统计 `src/**/*.rs`，包括空行、注释和测试。基线为 `3bb7e6a`，右侧为包含此前未提交整改的工作区，不能把差异都归因于本次续作。

| 层 | 基线文件 / 行 | 工作区文件 / 行 | 主要变化 |
| --- | ---: | ---: | --- |
| 表现 | 29 / 19,002 | 84 / 20,860 | 工作台按区域拆分，表单规则、动作和预览分别维护 |
| 应用 | 12 / 4,362 | 22 / 5,447 | 下载、模板、队列恢复和测试按职责组织 |
| 编排 | 2 / 1,274 | 4 / 1,778 | 四族分派、阶段计时及契约测试 |
| 工作流 | 13 / 4,010 | 14 / 4,464 | 定时和接力共享采样参数，定时测试单列 |
| 基础 | 13 / 3,328 | 23 / 4,205 | 安装检测、设置落盘、媒体与引擎会话 |
| 入口 | 1 / 158 | 1 / 158 | CLI 与桌面装配 |
| 合计 | 70 / 32,134 | 148 / 36,912 | 中位数 264 → 227 行；超过 500 行 22 → 13 个，超过 1,000 行 8 → 0 个 |

总行数增加，拆分的收益是职责更清楚，并非功能或代码量减少。原 `preview.rs` 2,491 行、`pages/setup.rs` 2,029 行，现入口分别为 293 和 210 行，具体功能仍在子模块。当前最大文件 `preview/generation/wide.rs`（766 行）集中描述同一宽屏布局，暂不按行数硬拆。更值得关注的是 `backend::engine_command` 中多种配方的组合；改动时应验证最终参数，而不只检查表单或 JSON。表现层约占 57%，高频进度与播放更新按面板隔离。

表外另有 `engine/` 的 6 份引擎适配源码和 6 份补丁、`native/media.m` 和 `src/video/playback.m` 的原生媒体实现与测试，以及 `tests/` 集成测试和 `scripts/` 的构建、安装与离线验证脚本。`.build/` 下的上游检出和生成目录不计入项目源码。

## 分层

### 基础层

| 模块 | 职责 |
| --- | --- |
| `model.rs` | 可序列化的 `Settings`、`ModelFamily`、`Mode`、`Request`、`Options`，不依赖应用层模块 |
| `model/capabilities.rs` | 模式能力、预设步数、参考素材数量与 LoRA、后置超分的可用条件 |
| `model/catalog.rs` | 已检入的模型目录类型（`Entry`、`MlxModel`）与 MLX 目录读取；供下载、工作流校验与 UI 共用 |
| `backend.rs`、`backend/installation.rs` | mmh3 命令、资源清单及各族共用的引擎路径、目录和权重包检测 |
| `tools.rs`、`tools/` | `tools.rs` 只保留统一导出；`hardware` 探测芯片和内存，`process` 查找和执行工具，`input` 校验输入，`ffmpeg` 构建命令，`frames` 限制帧管道读取，`probe` 解析媒体流，`validate` 检查交付规格，`convert` 处理滤镜、码率和音频混流。维持 `tools::` 调用路径，不反向引用 `backend` |
| `json.rs` | 原子 JSON 写入与原始 JSON 读取，不依赖 UI 或本地化 |
| `storage.rs` | 互斥锁、带本地化错误的 JSON 读取、设置保存 |
| `config.rs` | 默认引擎/模型/输出路径发现 |
| `i18n.rs` | 语言目录与当前语言状态；依赖 `json` 和 `model`，提供模式显示名称 |
| `changes.rs`、`media.rs`、`video.rs`、`engine_session.rs` | 事件通知、媒体校验、预览播放器与引擎会话 |

### 工作流层

| 模块 | 职责 |
| --- | --- |
| `timed.rs` | 单段定时成片、分辨率/方向、画布与联合去噪选择 |
| `timeline.rs` | 逐镜调度。语法解析在 `timeline/parser.rs`，分批拼接在 `timeline/assembler.rs` |
| `longclip.rs` | 手动长片分窗、联合/接力规划 |
| `repaint.rs`、`facefix.rs` | 局部重绘与蒙版/修复 |
| `upscale.rs` | RelayVSR / SeedVR2 超分 |
| `ltx.rs` | LTX-Video 外部 `ltx-2-mlx` 适配：帧网格与请求校验、运行器/权重预检、CLI 命令构造 |
| `wan.rs` | Wan 2.2 文生视频及首帧条件、4n+1 帧网格、外部 MLX 运行器 |
| `hunyuan.rs` | HunyuanVideo 1.5 文生视频、官方和 PocketAI 两种后端的权重与参数 |
| `refmod.rs` | 参考模型包校验与预处理 |

工作流可以依赖基础层和其他工作流（例如 `timeline` 调用 `timed` 的镜头渲染），但不得依赖 `runtime`、`validation`、`queue` 或 `ui`。

### 编排层

- `validation.rs`：H3 的模式、采样、素材、LoRA、工作流与时间段校验。外部族各自校验，避免基础模型定义反向依赖运行器。
- `runtime.rs`：`runner(Request.family)` 穷举注册四个模型族的校验、预检、命令与阶段执行。`Settings.family` 只决定新表单的初始选择，不覆盖排队或历史请求。

`runtime` 可以依赖工作流层；`validation` 只负责校验，两者都不能被工作流层反向引用。

### 应用层

- 队列相关模块位于 `queue/`：
  - `queue.rs`：公开队列 API、共享状态、生命周期与并发控制。
  - `job.rs`：`Job` / `Status` 模型。
  - `delete.rs`：带暂存与恢复的成片删除流程。
  - `store.rs`：队列 JSON 保存、发布文件恢复和启动时的模型路径同步。
  - `list.rs`：工作台共享的 `QueueSnapshot`，含任务 ID 索引、各状态计数、作品及缩略图可用性和分页。
  - `worker.rs`：worker 循环、子进程监控、产物发布。
  - `validate.rs`：成片/超分/参考包产物校验。
  - `tests.rs`：共享夹具与核心行为；`tests/` 分离启动、删除、旧记录兼容、常驻进程回收和基准。
- `main.rs` 只保留 CLI 入口和启动装配。
- `production.rs`、`download.rs` 是独立的后台运维功能。
- `prompt_templates.rs` 负责按模式生成提示词模板、自定义模板持久化以及时间段格式校验。

### 表现层

- `ui.rs`：`Studio` 状态、页面枚举、对话框与顶层启动。
- `ui/state/`：`initial.rs` 创建表单，`bindings.rs` 保持控件订阅，`refresh.rs` 处理变化通知。`form/rules.rs` 用纯函数处理切族、回放与提交；`actions/` 按任务、分镜、设置、素材、遮罩等分工。
- `ui/model_snapshot.rs`：在设置页后台读取权重和运行器状态，同一时间仅一个扫描，切目录或切换后端时使旧结果失效。只用于展示，不取代下载、删除或生成的文件检查。
- `ui/view/`：`components.rs`（基础控件）、`pages.rs`（设置/指南/模型页）、`controls.rs`（模式参数控件）、`job_actions.rs`（任务操作）。
- `ui/view/workspace/`：`presentation` 和 `widgets` 复用展示逻辑与控件。`preview/generation` 的宽窄布局共享进度解析，`inspector/advanced` 仅在展开时构造选项。
- `ui/view/workspace/panels.rs`：播放、生成、任务详情等各有独立 GPUI Entity。`Studio` 负责轻量布局，常规通知更新整体；播放帧和进度变化只通知对应的可见面板，其他面板复用 GPUI 的布局、绘制和事件处理缓存。隐藏时更新快照但不触发进度重绘，切回时读取最新状态。切换页面、最大化、主题修改和任务状态变化仍需要整体刷新。
- `ui/state/actions/brush/save.rs`：抬笔后在后台编码不可变 PNG。立即提交、种子批次和保存分镜按点击时的请求及画布版本等待同一次保存。只有显式操作需要保留中间版本，普通连续笔画合并到最新版本。失败不入队，释放忙碌标志并保留可重试画布。切换后恢复失败草稿时还原源文件、原输出尺寸及对应预设。过期且未使用的文件在后台清理。

`Studio` 分开维护工作区、生成表单、播放器、故事板、画笔、任务与模型管理状态。工作区切换在 `ui/state/workspace.rs`，预览媒体切换与清理在 `ui/state/preview.rs`。表单和请求校验共同使用 `Mode` 能力规则。UI 中基础配方提供 8、12、16、20 步，FastH3 使用 4 步。CLI 与历史基础请求仍接受 1–200 步。

`ModelFamily` 在模式能力上再收窄可用范围。旧请求缺省为 H3。LTX-Video 支持文生与首尾帧（8n+1）；Wan 2.2 支持文生与首帧，不支持尾帧；Hunyuan 只支持文生。Wan 和 Hunyuan 输出静音视频。切换模型族与回放历史使用不同规则：前者选择默认值，后者保留合法的自定义步数和尺寸。

连续设置修改先写入 `SettingsWrites` 的待保存槽，后台按顺序提交，等待期间只保留最新快照；正常销毁 `Studio` 时同步收尾。不把磁盘同步锁放到普通输入路径。异常断电不能保证尚未提交的修改落盘。

队列初始加载、任务状态变化和窗口重新激活会触发后台刷新。快照在锁内复制 `Arc<Job>` 引用，锁外检查成片、海报和可比较的源文件；单项修改使用写时复制。进度按 FIFO 游标定位；删除游标前的项目须在提交成功后调整游标。故事板按种子筛选后再匹配完整请求与文件。快照索引仍占线性空间。JSON 使用缓冲读写，提交前刷出缓冲、同步文件、原子重命名，再同步目录；仍在队列锁内执行完整提交以保持回滚顺序。

预览绘制直接使用快照中的文件状态，实际打开、生成和删除仍需以真实文件为准。切换视频重置时长与帧率缓存；遮罩编辑器或已可显示的静态对比覆盖视频时暂停拉帧，不改变用户的播放意图。分屏宽度变化后只补一次局部刷新，避免暂停播放时沿用旧宽度。

## 主流程

桌面启动先取得 `queue.lock` 并读取队列，再处理默认模型迁移。迁移前在状态目录记录 `models-migration.json`，通过设备号和 inode 识别中断前已移动的目录。迁移冲突时保留原路径，已完成任务和自定义路径不改写。`queue/store.rs::restore` 只在首次创建、修复排队路径或恢复运行中记录时写回历史，成功后才启动 worker。已有且未变化的历史不重写。`storage::FileLock` 在正常退出或启动失败时都显式解锁，不依赖最后一个文件描述符的关闭时机。

1. 提交：UI `state/form/request.rs` 生成 `Request` → `queue.submit` → `runtime::preflight` 批量预检 → 持久化并唤醒 worker → 执行前再预检 → `runtime::command`。成功后先校验产物，再发布并更新历史。
2. 复合工作流：`runtime::command` 校验后通过 `--local-workflow` 启动子进程，`runtime::run` 调用族对应的执行阶段，必要时再做后置超分。
3. H3 时间段脚本：校验总时长和每个镜头，再调用 `timeline::run`。单镜头不超过 362 个网格帧时单次生成，更长的镜头使用重叠窗口；交付按 24 fps 剪切，不能按填充后的帧数定位剪辑点。`timed` 和 `longclip` 只传递共享采样字段，派生镜头保留合法的 LoRA 强度与堆栈、注意力和采样器；定时请求另保留支持的 FastH3 v2 或 π-H3 DWD 配方。
4. 删除：`queue/delete` 以 JSON intent 和暂存目录完成可恢复删除，`recover_delete` 在启动时处理中断。JSON 重命名后若父目录同步失败，内存保留已提交的修改。删除操作保留暂存文件及删除意图，等待确认队列目录同步成功后再清理。有删除意图却缺失 `queue.json` 时停止恢复，保留意图和暂存作品。应恢复原历史，不能手工写入 `[]` 冒充已提交的空队列。
5. `--render-batch` 独立于桌面队列，每项单独预检并输出一条 NDJSON；只清理本项成功创建的工作目录。使用硬链接原子发布，目标文件出现冲突或文件系统不支持硬链接时该项失败，不覆盖已有成片。批处理检查产物非空，不等同于桌面队列的媒体校验。

## 修改约定

- 队列和下载通过 `storage::FileLock` 持有各自的目录锁。只在成功加锁后创建 guard，退出（含异常返回）时显式解锁，避免并发进程启动短暂继承描述符时阻塞立即重试。不要用删除锁文件、静默重试或关闭测试并发掩盖这一问题。
- 新增参数：先改 `model.rs`，再改 `validation.rs`、UI form 和相应工作流；不要把新字段放回 UI 状态类型。
- 新增模型族：在 `ModelFamily` 补能力和默认值，在 `runtime.rs` 的 `runner` 注册工作流，在架构检查脚本登记模块，并验证历史请求、表单、下载清单与音轨约束。工作流层不引用编排层。
- 按[项目规模与复杂度规范](../AGENTS.md#规模与复杂度)审查是否混合多种职责，先提取可独立测试的规则，不机械拆开同一段逻辑。
- 新增队列行为：优先落到 `queue/delete.rs`、`queue/worker.rs` 或 `queue/validate.rs`，不要把文件恢复/进程管理重新塞回 `queue.rs`。
- 需要本地化错误时使用 `storage.rs` / `tools.rs` 中的包装；纯 JSON 层 `json.rs` 不依赖 i18n，避免基础设施循环依赖。

## 依赖检查

运行 `python3 -B scripts/check-architecture.py` 检查五层之间的显式反向引用，CI 同时运行 `scripts/test-architecture.py`。加 `--sizes` 可按行数列出全部文件和超限统计；行数只供审查，不改变退出码。独立的 `scripts/quality.py` 按[开发指南](../DEVELOPMENT.md)检查文件和函数上限、存量增长、UI 同步风险及重复块。基础模块 `storage`、`config` 及编排层 `validation` 有额外同层约束，禁止根别名和根通配导入。新增顶层模块须在检查脚本的 `LAYERS` 中归类，子目录沿用所属模块的层级。检查器按词法分析显式路径，无法解析宏展开、间接重导出、别名传播或 `#[path]` 映射。

## 验证

- `cargo test`
- `python3 -B scripts/test-ui-performance.py --release`：在临时副本里执行工作台、局部刷新与画笔异步提交的 GPUI TestWindow 测试。
- `cargo test --test workflows -- --ignored`（需要 FFmpeg 与 macOS VideoToolbox）
- `cargo clippy --all-targets --locked -- -D warnings`
- `python3 -B scripts/test-local-render.py`：覆盖有声、静音、图像和超分的离线媒体契约。
- `cargo test --locked --bin metis-h3-studio queue_history_cost -- --ignored --nocapture --test-threads=1`：默认比较 512 条 JSON 以及 5,000 项快照、锁内复制和保存、空闲重开；设置 `METIS_HISTORY_JOBS` 可统一规模。实测与边界见[队列与复用验证](reuse_and_queue.md)。
- `cargo test --locked --release --bin metis-h3-studio brush_preview_benchmark -- --ignored --nocapture`：回放同一轨迹，比较前台耗时并验证最终 PNG 逐字节一致。不含真实窗口和 GPU 呈现。
