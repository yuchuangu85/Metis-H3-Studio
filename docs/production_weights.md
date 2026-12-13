# H3 / Viggle 生产权重：安装、校验与本机出片验收

此处使用已经发布的权重，在 Mac 本机通过 mmh3 / Metal 推理，不训练、转换或重新分发新权重。模型目录可以复用已有 ComfyUI 目录，素材、提示词与输出均不上传。以下命令在项目根目录运行。

| 配方 | 专用 DiT | 共用组件 | 固定采样（验收脚本） |
| --- | --- | --- | --- |
| `h3` | MiniMax H3 FL2VA INT8 ConvRot | Qwen3-VL 32B INT8、视频 VAE INT8、音频 VAE FP32 | 基础 20 步 |
| `swap` | Viggle Remake Swap INT8 ConvRot | 同上 | Swap sigma，Euler 6 步 |
| `edit` | Viggle Remake Edit INT8 ConvRot | 同上 | Edit sigma，Euler 6 步 |

每个配方四个文件，**51.51 GB**；三者合计六个不重复文件，**93,455,421,136 字节**。GB 为十进制。完整相对路径、固定上游提交、字节数和 SHA-256 见 [checkpoints.json](../assets/checkpoints.json)。不把 FP16 视频 VAE、FastH3、Ref2VA、微型权重或同名文件当作此验收配方。

**统一内存：** Viggle 的 Qwen 阶段只接收文本与时间标记。工作流在该阶段之后才解码引导视频，VAE 完成编码后释放原始浮点帧，再加载 DiT，避免大模型与整段引导画布同时占用统一内存。不据此推算实测峰值或帧速。

## 使用

在 App 选「文生视频」（非 Fast）或「Viggle 六步换人」的 Swap/Edit，再到「引擎与模型」。**检查所需下载**用于安装，**离线校验生产权重**在后台读取全部所需文件核对 SHA-256，不等于已跑过模型。

命令行等价操作：

```sh
APP="$PWD/dist/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio"
MODELS="$HOME/Library/Application Support/Metis H3 Studio/models"
"$APP" --verify-production-weights all "$MODELS"    # 只读，JSON；缺失或不匹配即非零退出
```

如需安装，请先审阅 [MiniMax 许可](https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE)、[Viggle 模型卡及许可](https://huggingface.co/Viggle/Viggle-Remake)、[Comfy 量化版本](https://huggingface.co/Comfy-Org/MiniMax-H3)及 [mmh3 视频 VAE 来源](https://huggingface.co/yniw/MiniMax-H3-mmh3)。以下命令明确同意相应许可才联网；最后一项可显式改为 `hf-mirror`（第三方 HTTPS 镜像，不改变提交或哈希），不自动切换来源。

```sh
"$APP" --install-production-weights all "$MODELS" --accept-model-licenses official
```

可把 `all` 改为单个配方。已有文件先检查大小与 SHA，不匹配即报错并保留原件；中断后重跑可续传暂存文件。不会将未核验的文件发布到模型目录。所有文件位于模型目录，不打入 App。

### 可选 FastH3 四步补丁

基础四个文件不含 `patches/minimax_h3_fasth3_vsa_datafree_patch_rank64.safetensors`（2,696,628,160 字节）。在工作台选 FastH3 后点「查看所需下载」，确认许可再安装。基础文件齐全时仅需补这一个文件。命令行安装和离线校验可将 profile 写作 `fasth3`；原有 `all` 仍指基础 H3 + Viggle Swap/Edit，并不含可选加速补丁。

## 出片验收（不联网）

```sh
python3 scripts/verify-production-h3.py h3 "$MODELS" .build/production-evidence
python3 scripts/verify-production-h3.py all "$MODELS" .build/production-evidence \
  --source /absolute/path/guide.mp4 --character /absolute/path/character.png
```

源视频需覆盖 22 帧（24 fps），参考图为本地 PNG/JPEG。对单个配方可加 `--prompt`。工具先调用包内 CLI 复核模型，再通过与桌面相同的引擎在新的目录出片；共用组件在同一次 `all` 验收仅散列一次。每个配方使用固定种子 1489、384×224、22 帧。输出保存 `workflow.json`、`render.log` 和 MP4；总报告 `report.json` 区分权重验证、推理退出码、耗时、完整解码和输出摘要。缺权重不会启动推理。检查视频实际解码帧数、24 fps、尺寸、音轨时长和逐轨全片解码。**通过只说明用这套权重产出了技术上有效的短片**；不代表生产分辨率性能、身份还原、动作质量或 Tela 同素材画质对齐。用于这些判断的素材与人工对比应另行记录。
