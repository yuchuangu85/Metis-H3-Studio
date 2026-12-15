# 队列与模型复用验证

## 队列读取

使用 Debug 测试构建，在 Apple M5 Pro 上创建 5,000 条已完成的合成记录，指向同一份测试文件。每组读取最近任务、最近作品、浏览器条目及状态概览，重复 100 组。原实现单次试跑共 460.62 ms。改动后一次后台快照构建为 8.43 ms，随后 100 组读取共 0.146 ms。此测量不含 GPUI 布局、图像解码、窗口绘制或队列写入。真实磁盘路径分布及文件缓存会影响构建成本。

```sh
cargo test --locked --bin metis-h3-studio queue_read_cost -- --ignored --nocapture
```

## Metal 会话

短镜头和联合分窗共用任务内会话。引擎缓存键忽略只改变采样计划的窗口大小，模型和权重选项仍参与匹配。任务结束后释放会话。默认关闭复用，旧引擎握手不成功时沿用单次进程。

使用 Apple M5 Pro、固定 mmh3 基线 `63594b5070ac7a83403418362c759aab006e207f` 和项目适配补丁，直接调用 Metal 引擎。每个场景进行 4 轮开关顺序交替的双镜头对照，输出 64×64，2 步，预编码文本上下文和 tiny / 合成权重。表中为中位数。

| 双镜头场景 | 关闭耗时 | 开启耗时 | 关闭峰值 RSS | 开启峰值 RSS |
| --- | ---: | ---: | ---: | ---: |
| 短镜头 22 + 22 帧 | 0.383 s | 0.263 s | 65.80 MiB | 68.58 MiB |
| 联合分窗 39 + 39 帧 | 0.436 s | 0.317 s | 66.75 MiB | 69.88 MiB |
| 混合 22 + 39 帧 | 0.403 s | 0.292 s | 66.66 MiB | 70.09 MiB |

12 对结果的解码音视频哈希全部匹配。打开复用后，DiT 加载从每对 2 次降至 1 次。RSS 取每轮各串行 mmh3 进程峰值中的最大值，无法代表 GPU、整机或进程树合计占用。小模型结果不能推算生产权重的速度、画质和峰值内存。

本地 tiny 复测需要 `.build/validation` 中脚本校验过的五份权重。生产对照需准备完整模型和同一份多镜头定时请求，运行以下最后一条命令时将 `SPEC` 替换为其 JSON 路径。每次生成独立证据目录，详见其中的 `report.json`。

```sh
./scripts/build-engine.sh
python3 -B scripts/test-latent-metal.py --reuse-evidence .build --rounds 4
cargo build --locked --release
python3 -B scripts/benchmark-model-reuse.py target/release/metis-h3-studio SPEC .build --rounds 2
```
