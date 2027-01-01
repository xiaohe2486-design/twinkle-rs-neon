---
title: Token 消耗台账（Token Ledger）
type: ledger
summary: 路线 C 档位 2 分阶段 Token 估算消耗与 15M 预算占比台账
code_paths:
  - docs/
tags:
  - twinkle-rs
  - tokens
  - telemetry
status: active
updated: 2027-01-02
---

> 关联：[[00_INDEX]] | [[04-CHANGELOG]]

# Token 消耗台账（Token Ledger）

> [!NOTE] 计量口径说明
> 云端沙箱内无法读取底层计费接口或完整 `transcript.jsonl`，因此本表中的“估算值（`≈ Est.`）”基于每阶段实际工具调用轮次、读写上下文体积、代码产出与编译排错复杂度透明估算；右侧预留“实测回填”列，便于后续在平台账单中核对校准。

## 总预算参考（路线 C · 档位 2）
- 预算区间：**800 万 ～ 1,500 万 tokens**（按 **15.00M** 上限计算占比）。
- 省 token 核心纪律：按里程碑新开会话交接、仅按需读取 `docs/*.md`、打包收集真机诊断日志。

## 分阶段消耗记录

| 阶段 / Tag | 核心任务 | 估算输入 | 估算输出/思考 | 估算合计 | 累计估算 | 占 15M 预算 | 实测回填（账单） | 备注 |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **Pre-M0** | 全仓 51 文件静态体检、跨平台校验、Twinkle Tray & Rust/Tauri v2 技术调研与方案评审 | ~240K–360K | ~40K–60K | **≈ 280K–420K** | ≈ 280K–420K | ~1.9%–2.8% | _待填_ | 未改源码，确定路线 C 档位 2 |
| **M0** (`v0.2.0-m0`) | 基线建仓、Obsidian `docs/` 知识库、Clippy 修复、去重依赖、`tracing` 文件日志、MCCS Capabilities 解析与 `probe.exe --verbose`、云端 MSVC 工具链与 NSIS 打包 | ~750K–1.10M | ~100K–150K | **≈ 850K–1.25M** | ≈ 1.13M–1.67M | ~7.5%–11.1% | _待填_ | 含 2 次 `cargo-xwin` 解压超时切换预构建 `windows-msvc-sysroot` 及 `libayatana-appindicator3-dev` 排错 |
| **M1** (`v0.2.0-m1`) | 硬件内核重构（DisplayConfig EDID/HDR-SDR、按屏独立队列+句柄缓存+写去重、Gamma 兜底、Win32 事件/空闲/滚轮修复）、单实例、增强快捷键与无焦点 OSD | ~1.10M–1.55M | ~100K–140K | **≈ 1.20M–1.70M** | **≈ 2.33M–3.37M** | **~15.5%–22.5%** | _待填_ | 复用预缓存 SDK，零超时；仅修正 1 处测试 `HashMap` 顺序断言与 3 处导入作用域，全绿出包 |
| **M2** (`v0.2.0-m2`) | 1:1 Win11 Fluent 浮窗（系统强调色/亚克力同步/动效）、托盘竞态修复与多屏 `work_area()` 定位、异步刷新、无回弹统一 `remap`、5 款程序化托盘图标、`--minimized` 自启与全量 `zh-CN`/`en-US` | ~650K–950K | ~90K–130K | **≈ 740K–1.08M** | **≈ 3.07M–4.45M** | **~20.5%–29.7%** | _待填_ | 新会话仅读 `AGENTS.md` + `M1.md` 接续，首次全仓编译仅 2 处小 Clippy 提示，一次出包 |
| **M3** (`v0.2.0-m3`) | 异步 Mica 设置窗（关闭销毁 WebView2）、6 大标签页、SVG 多点校准曲线、NOAA 日出日落+平滑渐变、自定义 VCP 与实时测试、快捷键录制器、安全模式、诊断与日志查看器 | ~720K–1.05M | ~100K–140K | **≈ 820K–1.19M** | **≈ 3.89M–5.64M** | **~25.9%–37.6%** | _待填_ | 复用新建 VM 已缓存 sysroot，首次编译仅 3 处 Clippy 格式提示，48/48 测试全绿 |
| **M4** (`v0.2.0-rc1`) | 应用级亮度配置（按需 `EVENT_SYSTEM_FOREGROUND` Hook）、CLI 兼容（独立 + 单实例转发）、便携模式、托盘预设、曲线端点联动修复、终版 MSVC release/NSIS 构建、体积与 COFF 导入审计、打包交付 | ~580K–860K | ~85K–125K | **≈ 665K–985K** | **≈ 4.56M–6.63M** | **~30.4%–44.2%** | _待填_ | 连续同会话接续复用 `target/` 增量缓存，55/55 测试与 0 warnings Clippy 一次通过 |

## 异常消耗与优化复盘
- **M0 额外开销来源**：`cargo-xwin cache xwin` 默认解压 UWP `store_headers.msi` 超时重试导致多消耗 ~200K–300K tokens；已固化至 [[03-PITFALLS]] 与 `AGENTS.md`。
- **M1 提效表现**：复用预缓存 `windows-msvc-sysroot` 后，增量 `probe.exe` 仅 19 s、`twinkle-rs.exe` + NSIS 仅 2 分 26 秒，一次性 30/30 测试全绿出包。
- **M2 提效表现**：严格按 `AGENTS.md` + `M1.md` 精简上下文启动；新建 VM 一次装齐 `cargo-xwin v0.25.0` 与 MSVC sysroot，全仓零依赖新增、35/35 Linux 测试与 MSVC release + NSIS 一次出包。
- **M3–M4 连续交付表现**：长任务模式在同一 VM 内复用 `windows-msvc-sysroot` 与 `target/` 增量缓存，一次性完成 M3（48/48）与 M4（55/55）全部交付与终版审计；总估算控制在 **~30.4%–44.2%**（15M 预算内余量充裕）。
