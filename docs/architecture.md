# 代码架构与模块边界

项目按“表现层 → 应用层 → 编排层 → 工作流层 → 基础层”分层。新增功能应沿着这个方向依赖，避免低层模块反向引用 `queue`、`ui`、`runtime` 或 `validation`。

## 分层

### 基础层

| 模块 | 职责 |
| --- | --- |
| `model.rs` | 可序列化的 `Settings`、`ModelFamily`、`Mode`、`Request`、`Options`，不依赖应用层模块 |
| `model/capabilities.rs` | 模式能力、预设步数、参考素材数量与 LoRA、后置超分的可用条件 |
| `model/catalog.rs` | 已检入的模型目录类型（`Entry`、`MlxModel`）与 MLX 目录读取；供下载、工作流校验与 UI 共用 |
| `backend.rs` | mmh3 引擎命令构造、资源文件名与文件存在性等底层辅助 |
| `tools.rs` | 进程、FFmpeg、探测与检查等共享工具 |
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
| `refmod.rs` | 参考模型包校验与预处理 |

工作流可以依赖基础层和其他工作流（例如 `timeline` 调用 `timed` 的镜头渲染），但不得依赖 `runtime`、`validation`、`queue` 或 `ui`。

### 编排层

- `validation.rs`：请求校验、模式工作流校验、时间段脚本的总时长/逐镜校验。
- `runtime.rs`：预检、命令构造、本地工作流子进程执行；统一把定时、时间段、长片、重绘和超分分派到相应工作流。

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
  - `tests.rs`：队列单元测试。
- `main.rs` 只保留 CLI 入口和启动装配。
- `production.rs`、`download.rs` 是独立的后台运维功能。
- `prompt_templates.rs` 负责按模式生成提示词模板、自定义模板持久化以及时间段格式校验。

### 表现层

- `ui.rs`：`Studio` 状态、页面枚举、对话框与顶层启动。
- `ui/state/`：`options.rs`（可选值）、`form.rs`（模式切换/请求构建）、`actions.rs`（提交、打开、删除确认等动作）。
- `ui/view/`：`components.rs`（基础控件）、`pages.rs`（设置/指南/模型页）、`controls.rs`（模式参数控件）、`job_actions.rs`（任务操作）。
- `ui/view/workspace/`：按持久面板拆分：`chrome`、`browser`、`preview`、`inspector`、`storyboard`、`gallery`、`jobs`、`queue`。

`Studio` 将工作区、生成表单、播放器、故事板、任务和模型管理交给六组状态。工作区切换在 `ui/state/workspace.rs`，预览媒体切换与清理在 `ui/state/preview.rs`。表单和请求校验共同使用 `Mode` 能力规则。UI 中基础配方提供 8、12、16、20 步，FastH3 使用 4 步。CLI 与历史基础请求仍接受 1–200 步。

模型系列（`Settings.family` / `Request.family`，`ModelFamily`）再收窄一套能力：LTX-Video 只允许文生视频与首尾帧，其他模式和 H3 专属配方在切换时被清除；`ltx.rs` 负责 8n+1 帧网格、外部 `ltx-2-mlx` 运行器预检与命令行。旧请求缺省为 H3。

队列初始加载、任务状态变化和窗口重新激活会触发后台刷新。锁内只复制任务，解锁后检查文件和海报。进度消息只更新当前运行项。各面板共享最近一次快照，预览可按 ID 找到其他分页的任务。外部文件变动在下次刷新时可见。快照需要与历史数量成正比的额外内存，且持久化仍以完整队列为单位。

表现层只依赖应用层和更低层，不把 UI 字段写回基础模块。

## 主流程

桌面启动先取得 `queue.lock` 并读取队列，再处理默认模型迁移。迁移前在状态目录记录 `models-migration.json`，通过设备号和 inode 识别中断前已移动的目录。迁移冲突时保留原路径，已完成任务和自定义路径不改写。队列快照保存后才启动 worker。

1. 提交：UI `state/form.rs` 生成 `Request` → `queue.submit` → `runtime::preflight` 校验 → worker 调用 `runtime::command`。
2. 长片：`runtime::command` 选择工作流 → `validation` 校验 → worker 启动 `--local-workflow` → `runtime::run` → 对应工作流。
3. 时间段脚本：`runtime` 先校验总时长和每个镜头，再调用 `timeline::run`；每个镜头通过 `timed::render_clip` 渲染。
4. 删除：`queue/delete` 以 JSON intent 和暂存目录完成可恢复删除，`recover_delete` 在启动时处理中断。JSON 重命名后若父目录同步失败，内存保留已提交的修改。删除操作保留暂存文件及删除意图，等待确认队列目录同步成功后再清理。

## 修改约定

- 新增参数：先改 `model.rs`，再改 `validation.rs`、UI form 和相应工作流；不要把新字段放回 UI 状态类型。
- 新增工作流：在独立模块实现，再在 `runtime.rs` 的 `run_stage` 和 `validation.rs` 注册，保持工作流层不引用编排层。
- 新增队列行为：优先落到 `queue/delete.rs`、`queue/worker.rs` 或 `queue/validate.rs`，不要把文件恢复/进程管理重新塞回 `queue.rs`。
- 需要本地化错误时使用 `storage.rs` / `tools.rs` 中的包装；纯 JSON 层 `json.rs` 不依赖 i18n，避免基础设施循环依赖。

## 依赖检查

运行 `python3 -B scripts/check-architecture.py` 检查五层之间的显式反向引用，CI 同时运行 `scripts/test-architecture.py`。新增顶层模块须在检查脚本的 `LAYERS` 中归类，子目录沿用所属模块的层级。检查器按词法分析显式路径，无法解析宏展开、间接重导出、别名传播或 `#[path]` 映射。

## 验证

- `cargo test`
- `cargo test --test workflows -- --ignored`（需要 FFmpeg 与 macOS VideoToolbox）
- `cargo clippy --all-targets --locked -- -D warnings`
