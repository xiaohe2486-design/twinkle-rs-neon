Twinkle RS v0.2.0-m1 Windows x64 真机测试包说明
================================================

一、压缩包内文件说明
1. twinkle-rs.exe (5.80 MiB)
   SHA-256: 424ecd5bfb7143a73cad4bbf1ed9583906b43b415e5e3a572681a2899cc9afbd
   [推荐优先测试] 绿色免安装单文件主程序，解压后直接双击运行即可。

2. Twinkle RS_0.1.0_x64-setup.exe (1.74 MiB)
   SHA-256: 04ea3c722e9fca8a738016252c9269625cbef13a405de1989009e3515e6a6861
   [可选] NSIS 安装包，用于测试安装流程、快捷方式与卸载（如只想测功能，优先用上面的 twinkle-rs.exe）。

3. probe.exe (356 KiB)
   SHA-256: fec599ce87dc50f689de0dd0888cb53a0ad93339bb5b571c7631812688514c3c
   [硬件诊断工具] 在 PowerShell 或 CMD 进入解压目录后执行：
     .\probe.exe --verbose
   可输出 DisplayConfig EDID/HDR/SDR 状态、DDC/CI VCP 值与 MCCS Capabilities 解析结果。

二、Windows SmartScreen 提示说明
本构建为未签名的云端本地构建产物。如双击时弹出“Windows 已保护你的电脑”，点击“更多信息” -> “仍要运行”即可。

三、M1 核心冒烟测试清单
1. 启动与托盘：双击 twinkle-rs.exe，确认系统托盘出现图标、首次启动浮窗正常显示且不闪退。
2. 单实例校验：保持运行状态再次双击 twinkle-rs.exe，不应出现第二个托盘图标，而是唤起已有浮窗。
3. 显示器识别与调光：检查外接屏（DDC/CI）与笔记本内屏（WMI）的名称、滑块拖动响应速度，以及对比度 / 音量 / 输入源等 VCP 控制是否正常。
4. HDR 联动（若显示器开启了 HDR）：拖动亮度滑块时，观察 Windows 设置 -> 显示 中的 SDR 亮度滑块是否同步变化。
5. 全局快捷键 + OSD：在设置中绑定或触发亮度快捷键，确认屏幕角落出现无焦点 OSD 且不抢走当前窗口焦点；在独占全屏游戏 / 视频下应自动静默不弹出。
6. 空闲变暗恢复 / 任务栏滚轮（如在设置里开启）：确认闲置变暗后动鼠标能自动恢复，鼠标悬停任务栏滚轮可调光且无卡顿。
7. 异常反馈：如出现崩溃、识别异常或调光失效，请收集以下两项发回排查：
   - 日志文件：%APPDATA%\twinkle-rs\twinkle-rs.log
   - 探针输出：在解压目录执行 .\probe.exe --verbose 的完整终端输出
