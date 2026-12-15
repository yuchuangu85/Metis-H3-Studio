# 代码架构与模块边界

项目按“表现层 → 应用层 → 编排层 → 工作流层 → 基础层”分层。新增功能应沿着这个方向依赖，避免低层模块反向引用 `queue`、`ui`、`runtime` 或 `validation`。

## 分层

### 基础层

| 模块 | 职责 |
| --- | --- |
| `model.rs` | 可序列化的 `Settings`、`Mode`、`Request`、`Options`，不依赖应用层模块 |
| `backend.rs` | mmh3 引擎命令构造、资源文件名与文件存在性等底层辅助 |
| `tools.rs` | 进程、FFmpeg、探测与检查等共享工具 |
| `json.rs` | 原子 JSON 写入与原始 JSON 读取，不依赖 UI 或本地化 |
| `storage.rs` | 互斥锁、带本地化错误的 JSON 读取、设置保存 |
| `config.rs` | 默认引擎/模型/输出路径发现 |
| `i18n.rs` | 语言目录与当前语言状态；只依赖 `json`，不依赖 `storage` |
| `changes.rs`、`media.rs`、`video.rs`、`engine_session.rs` | 事件通知、媒体校验、预览播放器与引擎会话 |

### 工作流层

| 模块 | 职责 |
| --- | --- |
| `timed.rs` | 单段定时成片、分辨率/方向、画布与联合去噪选择 |
| `timeline.rs` | 时间段脚本解析、逐镜调度与拼接 |
| `longclip.rs` | 手动长片分窗、联合/接力规划 |
| `repaint.rs`、`facefix.rs` | 局部重绘与蒙版/修复 |
| `upscale.rs` | RelayVSR / SeedVR2 超分 |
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
  - `store.rs`：队列 JSON 保存与发布文件恢复。
  - `worker.rs`：worker 循环、子进程监控、产物发布。
  - `validate.rs`：成片/超分/参考包产物校验。
  - `tests.rs`：队列单元测试。
- `main.rs` 只保留 CLI 入口和启动装配。
- `production.rs`、`download.rs` 是独立的后台运维功能。

### 表现层

- `ui.rs`：`Studio` 状态、页面枚举、对话框与顶层启动。
- `ui/state/`：`options.rs`（可选值）、`form.rs`（模式切换/请求构建）、`actions.rs`（提交、打开、删除确认等动作）。
- `ui/view/`：`components.rs`（基础控件）、`pages.rs`（设置/指南/模型页）、`controls.rs`（模式参数控件）、`job_actions.rs`（任务操作）。
- `ui/view/workspace/`：按持久面板拆分：`chrome`、`browser`、`preview`、`inspector`、`storyboard`、`gallery`、`jobs`、`queue`。

表现层只依赖应用层和更低层，不把 UI 字段写回基础模块。

## 主流程

1. 提交：UI `state/form.rs` 生成 `Request` → `queue.submit` → `runtime::preflight` 校验 → worker 调用 `runtime::command`。
2. 长片：`runtime::command` 选择工作流 → `validation` 校验 → worker 启动 `--local-workflow` → `runtime::run` → 对应工作流。
3. 时间段脚本：`runtime` 先校验总时长和每个镜头，再调用 `timeline::run`；每个镜头通过 `timed::render_clip` 渲染。
4. 删除：`queue/delete` 以 JSON intent 和暂存目录完成可恢复删除，`recover_delete` 在启动时处理中断。

## 修改约定

- 新增参数：先改 `model.rs`，再改 `validation.rs`、UI form 和相应工作流；不要把新字段放回 UI 状态类型。
- 新增工作流：在独立模块实现，再在 `runtime.rs` 的 `run_stage` 和 `validation.rs` 注册，保持工作流层不引用编排层。
- 新增队列行为：优先落到 `queue/delete.rs`、`queue/worker.rs` 或 `queue/validate.rs`，不要把文件恢复/进程管理重新塞回 `queue.rs`。
- 需要本地化错误时使用 `storage.rs` / `tools.rs` 中的包装；纯 JSON 层 `json.rs` 不依赖 i18n，避免基础设施循环依赖。

## 验证

- `cargo test`
- `cargo test --test workflows -- --ignored`（需要 FFmpeg 与 macOS VideoToolbox）
- `cargo clippy --all-targets --locked -- -D warnings`
