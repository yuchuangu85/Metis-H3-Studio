# Metis H3 Studio · 开发与验收

先读 [AGENTS.md](AGENTS.md) 的工程规范、[架构与模块归属](docs/architecture.md) 和 [界面约定](DESIGN.md)。本页介绍如何执行，不另维护一套阈值。

## 准备与日常循环

以 Apple Silicon macOS 为准：完整 Xcode（打包还要 Metal 工具链）、Rust stable 含 rustfmt 和 Clippy、Python 3.9+、ShellCheck、FFmpeg/ffprobe。先在仓库根运行：

```sh
./scripts/install-hooks.sh
cargo check --locked
cargo run --locked
```

`cargo run` 会打开开发程序；测试不依赖用户模型。首次构建需要取得 Cargo 依赖。改动前确认基线，先写失败用例，再修改、最小验证，最后按下表检查。不要把源码构建与桌面 App 混用。

| 命令 | 作用与边界 |
| --- | --- |
| `./scripts/check.sh --report` | 仅检查入口、Rust 静态质量和五层依赖并生成健康报告，不运行编译和测试。 |
| `./scripts/check.sh --staged` | 在当前目录做静态检查和 `cargo fmt --check`。只有 Git hook 才负责导出真正的暂存快照。 |
| `./scripts/check.sh` | 提交前快速检查：以上项目、ShellCheck、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked --all-targets` 和离线 Python 测试（含真实媒体工具、Git 隔离仓库）。不运行长测、生产推理或打包。 |
| `./scripts/check.sh --ci --fetch` | 在快速检查上增加 GPUI TestWindow，首次允许拉取测试依赖。CI 的 `checks` 会归档检查结果。 |
| `./scripts/check-all.sh` | 快速检查 + Release 构建及常规测试、真实 FFmpeg/VideoToolbox 工作流、3 项基准、Release GPUI 和一轮压力冒烟。首次可加 `--fetch`。不下载权重、不发布。 |
| `./scripts/check-all.sh --baseline .build/governance/baseline.json` | 再执行同机 3 轮对照；超过阈值会使整次检查失败，结果在 `comparison.json`。 |

检查按顺序执行，首个错误后标记剩余步骤为 `skipped`。每次生成 `.build/governance/health.md` 和 `health.json`（最近一次运行，`--staged` 不写报告）。包含模式、时间、检出基点、实际步骤与测试数、最大文件和函数、风险位置、存量上限及新增问题。未列项目没有执行；`HEAD` 是工作区基点，不代表已提交或干净检出。CI 按 run ID 和重跑次数分别归档，不上传整个 `.build`。更改工作流后另运行 `actionlint`。

### Git 与 Agent 入口

- `./scripts/install-hooks.sh` 只设置本仓库 `core.hooksPath=.githooks`，可重复执行；有自定义钩子时退出，不覆盖。卸载：`./scripts/install-hooks.sh --uninstall`。每个新克隆需单独安装。钩子拒绝常见权重/缓存路径和暂存空白错误，导出 Git 选中的索引到临时目录，拒绝检查输入中的软链接再运行静态检查，不 stash、不暂存用户文件。首次引入时必须把这些规则、入口和检查脚本一并纳入提交，不能仅依赖未跟踪文件。完整检查仍由提交前命令和 CI 承担。
- Codex、DeepSeek Harness（dsh）、pi 等从仓库根的 `AGENTS.md` 获取规则。Claude Code 用 `CLAUDE.md` 的 `@AGENTS.md`，Gemini CLI 用 `GEMINI.md` 的 `@./AGENTS.md`；Copilot 入口使用相对链接。客户端需信任并启用项目上下文；若有本地覆盖或客户端不自动导入，请显式提供根文件。静态测试校验入口和导入目标，不证明某一会话实际加载了规则。

## 定位质量问题

```sh
python3 -B scripts/check-architecture.py --sizes
python3 -B scripts/quality.py --only complexity
python3 -B scripts/quality.py --only ui
python3 -B scripts/quality.py --only duplicates
python3 -B scripts/quality.py --json
```

- 架构检查范围为 `src/**/*.rs`，新顶层模块需分类。质量检查另包括 `tests/`、`engine/` 下的 Rust 文件及 `build.rs`；不扫描外部检出、生成物或补丁。物理行含注释、空行，测试文件指 `tests/` 路径、`tests.rs` 或 `*_tests.rs`；参数含 `self`，函数从 `fn` 到结束括号。复杂度近似为 1 加 `if/for/while/loop`、布尔短路和非 `_` 的 `=>`；嵌套按控制流块估算，非编译器 CFG。
- UI 扫描 `src/ui/view.rs`、`src/ui/view/` 的函数及 UI 其他模块的 `render` / `render_*`。检查常见文件访问、过滤探测、进程、同步等待、锁、JSON 和图片操作；跳过显式测试与已识别的后台派发。普通事件回调仍需审查。词法检查不能跟踪调用链、所有别名、宏展开、动态派发或实际耗时。重复检查按去注释的连续 ≥10 个含标识符/数字的代码行、≥80 个相同 token 匹配，保留字面值，报告原位置和重复位置；不判断语义等价。
- 告警和强制复核线见 [规模表](AGENTS.md#规模与复杂度)。新增强制复核项、UI 风险、重复块、已登记指标超过上限都返回非零。`scripts/quality-baseline.json` 逐项冻结存量（含普通告警）；`accepted` 表示已登记，**不是已修复**。优先消除问题；确需例外时提交精确路径、函数与指标上限、`reasons` 原因及回归证据，单独评审。移除/缩减后同步删除/调低上限；检查不会自行重建基线。新增一般告警在评审中处理，不直接阻断。

## 性能对照与耐久性

```sh
# 首次预热独立的 GPUI 测试依赖；不修改产品 Cargo.lock
python3 -B scripts/test-ui-performance.py --release --fetch
# 在控制版本生成，只创建新文件。切至待测版本，同机、同条件复测
python3 -B scripts/benchmark-regression.py --record .build/governance/baseline.json --rounds 3
python3 -B scripts/benchmark-regression.py --compare .build/governance/baseline.json --rounds 3 --output .build/governance/report.json
# 也可离线重算：--compare 原基线 --input 已有采样.json
python3 -B scripts/stress-test.py --cycles 1 --output .build/governance/stress-smoke.json
python3 -B scripts/stress-test.py --hours 4 --output .build/governance/stress-4h.json
```

GPUI 测试在临时副本编译 `test-support`，显式核对工作台交互、播放/生成局部刷新和画笔立即提交三项，零测试、缺项或缺少任一页帧采样均失败。新增必测 GPUI 用例时同步 `scripts/gpui_workspace.py` 的 `GPUI_TESTS`，新增必测离线套件时同步 `scripts/governance.py` 的 `REQUIRED_SUITES`。基准覆盖队列读取/快照、锁内历史保存、两档画笔输入/提交/解码和三页 TestWindow P95，共 14 项，以每项的多轮中位数对照。返回 0 为通过，1 为单项劣化 >10%，2 为证据无效或环境不匹配。不要覆写基线来消除告警；保留失败样本、排查系统负载和缓存，独立复测。使用同一台机器，清除 `METIS_HISTORY_JOBS`。硬件、系统、产品版本、锁文件、编译工具链和构建覆盖配置必须相符；环境升级时另建版本化基线。

[Apple M5 Pro 参考样本](docs/benchmarks/m5-pro-91e05f2.json) 来自 `91e05f2` 的 Rust 源码，不是跨机器门槛。对应实测与限制见[队列和复用记录](docs/reuse_and_queue.md)。无窗口计数和模拟推理不代表真实帧率或模型质量。实际推理另按[生产权重验收](docs/production_weights.md)进行，不能替代实体窗口走查。

`Studio endurance` 工作流每月 1 日 02:17 UTC 计划执行 4 小时，可手动选择 smoke 或 4h；只读权限，独立于发布。预热后先记录该 runner 的三轮样本，再离线循环队列、常驻进程、AVPlayer、画笔和 GPUI，超时终止测试进程组，逐轮记录 CPU、峰值 RSS、用时与失败阶段，保留部分报告。受托管机差异影响，趋势比较须在固定机上另跑 `--compare`。本地可用 `--hours 8` 延长；短进程循环不证明单进程无泄漏，长驻窗口、真实设备矩阵和断电恢复仍需专项验收。

## 构建与发布分离

```sh
./scripts/build-app.sh debug      # dist/debug/Metis H3 Studio.app
./scripts/build-app.sh            # 默认 release；dist/release/Metis H3 Studio.app
./scripts/package-app.sh          # 默认只打包 dist/release/ 下的 App
shasum -a 256 -c dist/release/*.sha256
```

Debug/Release 隔离的是 Studio 主程序与 App 输出；Metal/MLX 辅助程序仍使用优化构建。Debug 包带内部标识，改名后打包也会被拒绝。旧版 `dist/` 平铺产物不再自动选用或删除。发布前从同一干净提交复验，核对 Cargo、Info.plist、标签、架构、签名、DMG、PKG 载荷与摘要。开发签名不是 Developer ID 公证；仅在明确授权后执行发布。
