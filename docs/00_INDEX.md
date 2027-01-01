# Twinkle RS 知识库总索引（L0）

> **定位**：基于 **Rust + Tauri v2 + React 18 / TS + Vite 6** 的 Windows 11 x64 MSVC 轻量显示器亮度控制工具（目标：1:1 对齐 `xanderfrangos/twinkle-tray`，单文件 `< 10 MB`，低常驻内存）。

> [!TIP] Agent 渐进式读取协议（省 Token）
> 1. **先只读本文件**，在下方路由表 1 跳内锁定 1–2 篇目标文档。
> 2. 若仍需筛选，**仅读候选文档顶部 YAML Frontmatter**（`summary` / `code_paths`），确认相关再读正文。
> 3. **严禁**一次性遍历全库；**严禁**主动读取下方标注为 `archived` 的里程碑历史卡（`M0`–`M4`），除非用户明确要求追溯历史。

## 知识库目录树

```text
docs/
├── 00_INDEX.md                  # [L0] 唯一入口与场景路由表（本文件）
├── 00-ROADMAP.md                # [active] 里程碑规划与功能对齐矩阵
├── 01-ARCHITECTURE.md           # [active] Crate 边界、线程模型、IPC 与事件契约
├── 02-DECISIONS.md              # [active] 架构决策记录（ADR-001 ~ ADR-006）
├── 03-PITFALLS.md               # [active] Windows 11 踩坑与防回归红线（B1 ~ B18）
├── 04-CHANGELOG.md              # [active] 版本变更与本地/云端验证基线
├── 05-TOKEN-LEDGER.md           # [active] 分阶段 Token 消耗估算台账
├── 06-CODE-SIGNING.md           # [active] SignPath / Azure / PFX 代码签名指南
├── 07-LOCAL-WINDOWS-SETUP.md    # [active] Windows 11 最小化 MSVC 编译与分层验证
└── handover/
    ├── LOCAL-HANDOVER.md        # [active] 本地接手卡片与真机验证状态
    ├── M0.md                    # [archived] 历史里程碑交接卡（默认不读）
    ├── M1.md                    # [archived] 历史里程碑交接卡（默认不读）
    ├── M2.md                    # [archived] 历史里程碑交接卡（默认不读）
    ├── M3.md                    # [archived] 历史里程碑交接卡（默认不读）
    └── M4.md                    # [archived] 历史里程碑交接卡（默认不读）
```

## 任务场景路由表

| 开发 / 排障场景 | 必读文档（双链） | 关联源码路径 |
| :--- | :--- | :--- |
| 首次接手、查看当前状态与真机验证进度 | [[LOCAL-HANDOVER]] | `docs/`, `scripts/setup-local-dev.ps1` |
| 搭建/排查 Windows 11 本地 MSVC 编译与磁盘优化 | [[07-LOCAL-WINDOWS-SETUP]] | `scripts/setup-local-dev.ps1`, `scripts/minimum.vsconfig` |
| 理解 Crate 边界、线程模型、IPC 命令与事件契约 | [[01-ARCHITECTURE]] | `crates/twinkle-core/src/`, `crates/twinkle-config/src/`, `src-tauri/src/` |
| 查技术选型与已否决方案（避免重复讨论） | [[02-DECISIONS]] | `Cargo.toml`, `src-tauri/Cargo.toml`, `crates/` |
| 排查 Win32 / WebView2 / OSD / 热键 / CLI 踩坑与红线 | [[03-PITFALLS]] | `src-tauri/src/`, `crates/twinkle-core/src/events.rs`, `crates/twinkle-config/src/cli.rs` |
| 查看功能对齐矩阵与里程碑范围 | [[00-ROADMAP]] | `crates/`, `src-tauri/`, `ui/` |
| 配置代码签名、SmartScreen 声誉与 CI 发布 | [[06-CODE-SIGNING]] | `scripts/sign-windows.ps1`, `.github/workflows/` |
| 追溯版本变更与验证数据基线 | [[04-CHANGELOG]] | 全仓 |
| 查阅或回填阶段 Token 消耗统计 | [[05-TOKEN-LEDGER]] | `docs/` |

## 核心护栏速览（详见 [[03-PITFALLS]]）

- **工具链**：仅限 `x86_64-pc-windows-msvc`，禁用 MinGW（`webview2-com` COM ABI 崩溃）。
- **构建配置**：保留 `src-tauri/Cargo.toml` 的 `default = ["custom-protocol"]` 与根 `Cargo.toml` 的 `[profile.release]`；镜像与提速项仅写用户级配置。
- **单工作树**：保持单一持久化 `target/`，避免多 worktree 膨胀。
