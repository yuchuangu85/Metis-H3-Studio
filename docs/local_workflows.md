# Tela v0.4.9 对标：Mac 本地工作流与验收

**结论：五项都有本地执行路径，不等于全功能或生产画质已经对齐。** 比较对象是 Tela-H3-Studio v0.4.9 的交互与所调用的引擎配方，不是要求移植 CUDA 开关。Metis 的 H3 / Viggle 在 Rust + Metal 执行，超分在单独的 MLX Swift 程序执行，GPUI 不负责推理。没有远程任务地址；不会上传提示词或素材。模型管理器的联网下载另行确认。

| 工作流 | 在工作台怎样使用 | 实现和边界 |
|---|---|---|
| Viggle | 选「Viggle 六步换人」，选 Swap 或 Edit，添加源片和角色图。可选 0.38 / 0.57 MP 尺寸，按角色图顺序填锚帧（如 `none,12`），设释放阈值；0 表示不提前释放。 | 两个不同的专用 INT8 checkpoint、各自的 Euler 六步 sigma、引导视频与角色条件、源音频条件；有原音轨则优先导出原音。Ref2VA 经典换人是独立模式，不作回退。尚无 INT4、0.28 MP 单独引导加速；预览区可用原片首帧与成片封面做并排/卷帘静帧对比，不是同步双播放器。 |
| 蒙版重绘 | 选择图片或视频源片，可选 PNG/JPEG 或逐帧视频亮度蒙版；黑保留、白重绘、灰过渡。可在重绘面板打开「蒙版画笔」在预览区涂抹/擦除并调笔刷与羽化，也可用 Vision 自动人脸/人物或边缘蒙版工具。静态图片重绘导出 PNG，视频重绘导出 MP4；可不加蒙版做整片编辑，或启用「局部精修」放大有蒙版的局部。选参考素材时用 Ref2VA，否则用 FL2VA。 | VAE 编码画布；重绘强度调整初始噪声与采样区间；逐步约束底板 latent，导出时用原蒙版合成。自动蒙版在源图方向与像素几何上检测，再让重绘流程按相同裁切缩放对齐。局部精修按整段蒙版并集定位。静态图片可启用「扩图」：源图等比居中放入目标画布，未提供蒙版时自动生成羽化边缘蒙版并重绘外部区域；边缘工具仍可单独用于不扩展画布的边缘重绘。源片/蒙版按 24 fps 正规化，必须覆盖选定帧数；透明通道仍未接入。 |
| RefMod | 「编译 RefMod」有序添加图像、H.264 MP4、声音，可设保留率。画廊点「用于生成视频」，可叠加其他模块、分别调强度。 | 单成员 v4、多成员 v5；图/视频/声音走各自 VAE，编译 F32、读取 F32/F16/BF16，渲染无需原素材。强度通过与平滑 latent 混合，而不是直接缩放振幅。每包 1–9 成员、叠加最多 9 包、最多 16 个生效成员、总文件 ≤256 MiB。视频编译取画面，需 5–124 帧且符合 H3 网格；声音单独添加。保留率数值/预设支持，帧/步曲线、训练/优化和外部 sidecar 未接，不静默忽略。 |
| RelayVSR / SeedVR2 | 可独立导入 PNG/JPEG 或视频、从画廊送入，或在生成面板选「成片后自动超分」。选择与执行器匹配的本地快照。 | 两款 MLX 执行器随 App 打包。RelayVSR：关键帧间隔、残差细节、种子；原生 4×，2× 对 4× 结果做降采样。SeedVR2：3B / 7B / 7B Sharp 快照路径、INT8 / FP16、色彩校正、时窗和分块。图片导出 PNG；视频校验分辨率、帧数、时长、音轨及可解码首帧。尚无这些生产模型的本机画质/速度结论。 |
| 长视频 | 新建任务默认「联合去噪」；支持单一整片提示词，也支持用 `||` 为每个联合窗口提供分镜提示词，支持首/尾帧。也可选择「逐窗接力」，用 `||` 指定剧情段落。示例：141 帧、73 帧/窗、5 帧重叠。 | 联合模式只加载一次 DiT，所有窗口在每个去噪步骤共享全局音视频状态，每窗使用其对应的提示词上下文，用归一化金字塔权重合并预测，最后解码一次，不是已编码视频拼接。接力模式逐窗锁定前窗音视频 latent，最终交叉淡化；历史任务保留原模式。接力最多 64 窗，导出按最多 8 路分组；联合模式最多 16 窗，另限全局视频 latent ≤512 MiB；未覆盖 Tela 两阶段 warmup 等其余窗口配置，未证明生产素材无可见接缝。时间预设里的单镜头长任务也在上限内自动联合去噪；超出上限时会拒绝并提示拆分，不再回退到重复提示词的逐窗接力。时间段脚本仍按镜分别推理，镜内长段在上限内自动联合去噪，超出时需拆成更短镜头。选择逐窗接力时，必须为每个窗口提供一个 `||` 分段。 |

## 依赖与素材

- Apple Silicon、Xcode 与 MetalToolchain。运行打包好的 App 无需安装 Rust、Swift 或 Python。视频工作流需要本地 FFmpeg / ffprobe；图片独立超分不依赖 FFmpeg。
- `scripts/build-app.sh` 固定版本构建 mmh3 和两款 Swift helper，分别携带自己的 Metal 库，执行签名检查及 MLX 运算探针；不下载生产模型。App 是开发者本地 ad-hoc 签名，不是已公证发行版。
- H3 / Viggle 文件及 SHA-256 见 `assets/checkpoints.json`。默认模型根目录为 `~/.metis-h3-studio/models/`；通过「引擎与模型」检查、选择或按需下载。勿将同名 NVFP4、GGUF、MLX 权重当成 INT8 ConvRot。
- MLX 快照另选本地目录：[RelayVSR BF16](https://huggingface.co/mlx-community/RelayVSR-bf16)、[SeedVR2 3B INT8](https://huggingface.co/mlx-community/SeedVR2-3B-mlx-int8)、[7B INT8](https://huggingface.co/benc0/SeedVR2-7B-mlx-int8)、[7B Sharp FP16](https://huggingface.co/benc0/SeedVR2-7B-sharp-mlx)。Relay 需要 config、generator、decoder、prompt；Seed 需要 config、transformer、pos_emb、vae。文件预检不是 checksum 或质量验收。Swift 上游和精确版本见 `scripts/build-mlx-helper.sh` 和 `packaging/mlx-locks/`。

## 怎样复核

```sh
cargo test --locked
cargo test --locked --test workflows -- --ignored --nocapture
cargo clippy --all-targets --locked -- -D warnings
./scripts/build-app.sh
"dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio" --doctor
python3 scripts/test-latent-metal.py /path/to/mmh3-tests/fixtures
```

最后一项使用固定 mmh3 版本的 `dit_tiny`、`video_encoder_tiny`、`audio_encoder_tiny`、`vae_tiny`、`audio_vae_tiny` 五个 safetensors（均核对 Git blob）。在 M5 Pro 上使用预计算文本 context、小型和合成权重，**真的做了 Metal 推理、VAE 解码与 MP4 编码**：Swap、Edit、重绘、RefMod 各 22 帧，联合分窗 39 帧，64×64，五个文件均验音轨、尺寸、帧数并完整解码。此测试不加载生产 Qwen 或 Viggle 权重，不评价身份、动作、画质或生产速度。

`tests/workflows.rs` 用受控替代进程验证桌面工作流的参数、图像/视频出口、蒙版合成、短源拒绝、分窗与后置超分；这不是 MLX 模型出片。两个打包的 MLX 程序均运行了真实 MLX 运算探针，但该探针不加载模型。

生产验收需显式提供权重、授权素材与同一输入的 Tela 参考成片。可使用 `scripts/verify-local-render.py 工作流.json 本地证据目录`，JSON 为现有队列条目的 `[settings, request]`。脚本使用打包引擎、创建独立目录，记录设置、日志、运行时间、媒体轨及全片解码结果，不下载权重，也不写正式画廊。生成视频需要匹配请求尺寸、帧数、24 fps 和音轨时长，独立超分按源文件和倍率验证，图片要求单帧 PNG。验收失败时脚本返回非零退出码，报告中的 `media_verified` 保持为 `false`。对同种子、尺寸、帧数分别比较换人身份与动作、蒙版边界、RefMod 一致性、超分纹理与闪烁、窗边界音画连续性；另行测冷/热延时及峰值统一内存。**缺少这些证据时不标记生产对齐或性能领先。**
