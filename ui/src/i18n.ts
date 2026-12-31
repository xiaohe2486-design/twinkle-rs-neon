import type { LanguageMode } from "./types";

export type Locale = "en-US" | "zh-CN";

const EN_US = {
  // Flyout
  flyoutTitle: "Adjust Brightness",
  linkAll: "Link All",
  linked: "Linked",
  linkAllTitle: "Sync brightness across all displays",
  emptyTitle: "No controllable displays detected.",
  emptyHint: "Ensure DDC/CI is enabled in your monitor OSD.",
  refresh: "Refresh",
  scanning: "Scanning...",
  settings: "Settings",
  powerOffAll: "Off",
  powerOffAllTitle: "Put all DDC/CI displays to standby (0xD6 = 0x04)",
  confirmOff: "Confirm Off?",

  // MonitorSlider / Badges
  badgeInternal: "Internal",
  badgeHdrSdr: "HDR/SDR",
  badgeGamma: "Gamma",
  badgeDdcHdr: "DDC · HDR",
  badgeDdc: "DDC/CI",
  vcpButton: "VCP",
  vcpButtonTitle: "Contrast, Volume, Input & Power",
  contrast: "Contrast",
  volume: "Volume",
  input: "Input",
  switchInputPlaceholder: "Switch input...",
  powerOff: "Off",
  powerOffConfirm: "Confirm?",
  powerOffTitle: "Send DDC/CI Standby (0xD6 = 0x04)",
  wheelHint: "Scroll wheel to adjust brightness",

  // Settings Shell
  navGeneral: "General",
  navMonitors: "Monitors",
  navSchedule: "Time Adjustments",
  navHotkeys: "Hotkeys",
  statusSaved: "Saved",
  statusErrorPrefix: "Error",

  // Settings: General
  headingGeneral: "General & Appearance",
  languageLabel: "Language",
  languageDesc: "Follow Windows display language or choose manually",
  langSystem: "System Default",
  langEnUs: "English (US)",
  langZhCn: "简体中文",

  themeLabel: "Theme",
  themeDesc: "Follow Windows 11 theme, Accent color, and transparency",
  themeSystem: "System Default",
  themeDark: "Dark",
  themeLight: "Light",

  trayIconLabel: "Tray Icon",
  trayIconDesc: "Choose an adaptive icon style for your Windows taskbar",
  trayDefault: "Amber Sun",
  trayAdaptiveSun: "Adaptive Sun",
  trayContrast: "Contrast",
  trayMoon: "Crescent",
  trayRing: "Sun Ring",

  autostartLabel: "Start with Windows",
  autostartDesc: "Launch minimized to the system tray via HKCU\\...\\Run (--minimized)",

  headingBehavior: "Behavior & Display Backends",
  taskbarWheelLabel: "Taskbar Scroll Wheel Dimming",
  taskbarWheelDesc: "Scroll mouse wheel over the taskbar to adjust brightness",
  scrollStepLabel: "Scroll / Step Size (%)",
  scrollStepDesc: "Brightness delta per wheel tick or Shift+Arrow step",
  debounceLabel: "Write Debounce (ms)",
  debounceDesc: "Coalesce rapid slider updates to protect monitor EEPROM",
  sdrPrimaryLabel: "HDR: SDR White Level as Primary",
  sdrPrimaryDesc: "Control Windows SDR brightness slider directly when HDR is active",
  gammaFallbackLabel: "Gamma Ramp Fallback",
  gammaFallbackDesc: "Enable software dimming for monitors without DDC/CI or WMI support",

  headingOsd: "Brightness OSD Overlay",
  osdEnabledLabel: "Enable On-Screen Display",
  osdEnabledDesc: "Show focusless overlay on hotkeys and taskbar wheel scroll",
  osdHideFullscreenLabel: "Hide in Exclusive Fullscreen",
  osdHideFullscreenDesc: "Suppress OSD while a fullscreen game or presentation is active",
  osdDurationLabel: "Display Duration (ms)",
  osdPositionLabel: "OSD Position",
  osdPosTopLeft: "Top Left",
  osdPosTopCenter: "Top Center",
  osdPosTopRight: "Top Right",
  osdPosBottomLeft: "Bottom Left",
  osdPosBottomCenter: "Bottom Center",
  osdPosBottomRight: "Bottom Right",

  headingIdle: "Idle Detection Dimming",
  idleEnabledLabel: "Idle Dimming",
  idleEnabledDesc: "Automatically lower brightness when AFK and restore on input",
  idleMinutesLabel: "Idle timeout (minutes)",
  idleDimLevelLabel: "Dimmed brightness (%)",

  // Settings: Monitors
  headingMonitors: "Monitors",
  monitorsEmpty: "No displays detected yet. Open the flyout and click Refresh.",
  hideMonitor: "Hide",
  customName: "Custom Name",
  orderLabel: "Sort Order",
  minRemapLabel: "Min Remap (%)",
  maxRemapLabel: "Max Remap (%)",
  remapHint: "Maps logical 0–100% slider to hardware min–max% uniformly across all controls.",

  // Settings: Time Adjustments
  headingSchedule: "Time Adjustments",
  addRule: "+ Add Rule",
  allDisplays: "All Displays",
  delete: "Delete",

  // Settings: Hotkeys
  headingHotkeys: "Global Hotkeys",
  addHotkey: "+ Add Hotkey",
  hotkeyPlaceholder: "Ctrl+Alt+Up",
  actionIncrease: "Increase %",
  actionDecrease: "Decrease %",
  actionSet: "Set %",
  actionInput: "Input VCP",
  actionToggleLink: "Toggle Link All",
  actionPowerOff: "Display Standby",
  valueLabel: "Value",
  targetLabel: "Target",
} as const;

export type I18nKey = keyof typeof EN_US;

const ZH_CN: Record<I18nKey, string> = {
  // Flyout
  flyoutTitle: "调节亮度",
  linkAll: "全部同步",
  linked: "已同步",
  linkAllTitle: "同步调节所有显示器亮度",
  emptyTitle: "未检测到可控制的显示器。",
  emptyHint: "请确认显示器 OSD 中已开启 DDC/CI 功能。",
  refresh: "刷新",
  scanning: "扫描中...",
  settings: "设置",
  powerOffAll: "息屏",
  powerOffAllTitle: "发送 DDC/CI 待机指令到所有外接显示器 (0xD6 = 0x04)",
  confirmOff: "确认息屏?",

  // MonitorSlider / Badges
  badgeInternal: "内置屏",
  badgeHdrSdr: "HDR/SDR",
  badgeGamma: "Gamma",
  badgeDdcHdr: "DDC · HDR",
  badgeDdc: "DDC/CI",
  vcpButton: "高级",
  vcpButtonTitle: "对比度、音量、输入源与待机",
  contrast: "对比度",
  volume: "音量",
  input: "输入源",
  switchInputPlaceholder: "切换输入源...",
  powerOff: "息屏",
  powerOffConfirm: "确认?",
  powerOffTitle: "发送 DDC/CI 待机指令 (0xD6 = 0x04)",
  wheelHint: "使用滚轮微调亮度",

  // Settings Shell
  navGeneral: "常规",
  navMonitors: "显示器",
  navSchedule: "定时调节",
  navHotkeys: "快捷键",
  statusSaved: "已保存",
  statusErrorPrefix: "错误",

  // Settings: General
  headingGeneral: "常规与外观",
  languageLabel: "界面语言",
  languageDesc: "跟随 Windows 系统语言或手动指定",
  langSystem: "跟随系统",
  langEnUs: "English (US)",
  langZhCn: "简体中文",

  themeLabel: "主题外观",
  themeDesc: "实时跟随 Windows 11 明暗主题、强调色与亚克力透明度",
  themeSystem: "跟随系统",
  themeDark: "深色",
  themeLight: "浅色",

  trayIconLabel: "托盘图标",
  trayIconDesc: "选择适配深/浅色任务栏的系统托盘图标样式",
  trayDefault: "暖阳",
  trayAdaptiveSun: "自适应太阳",
  trayContrast: "对比度",
  trayMoon: "新月",
  trayRing: "光环",

  autostartLabel: "开机自启动",
  autostartDesc: "登录 Windows 时静默启动到系统托盘 (--minimized)",

  headingBehavior: "交互与显示后端",
  taskbarWheelLabel: "任务栏滚轮调光",
  taskbarWheelDesc: "鼠标悬停在任务栏空白处滚动滚轮调节亮度",
  scrollStepLabel: "滚轮 / 快捷键步进 (%)",
  scrollStepDesc: "每次滚轮刻度或 Shift+方向键变化的百分比",
  debounceLabel: "写入防抖间隔 (ms)",
  debounceDesc: "合并连续拖动事件以保护显示器 EEPROM 寿命",
  sdrPrimaryLabel: "HDR 下以 SDR 白电平为主滑块",
  sdrPrimaryDesc: "开启 HDR 时直接调节 Windows SDR 内容亮度",
  gammaFallbackLabel: "启用 Gamma 软调光回退",
  gammaFallbackDesc: "对不支持 DDC/CI 或 WMI 的显示器启用软件调光",

  headingOsd: "屏幕亮度提示 (OSD)",
  osdEnabledLabel: "启用无焦点 OSD 提示",
  osdEnabledDesc: "触发快捷键或任务栏滚轮时显示悬浮亮度条",
  osdHideFullscreenLabel: "独占全屏时自动隐藏",
  osdHideFullscreenDesc: "玩全屏游戏或演示文稿时不弹出 OSD",
  osdDurationLabel: "显示时长 (ms)",
  osdPositionLabel: "OSD 位置",
  osdPosTopLeft: "左上角",
  osdPosTopCenter: "顶部居中",
  osdPosTopRight: "右上角",
  osdPosBottomLeft: "左下角",
  osdPosBottomCenter: "底部居中",
  osdPosBottomRight: "右下角",

  headingIdle: "空闲自动调暗",
  idleEnabledLabel: "启用空闲调暗",
  idleEnabledDesc: "长时间无键鼠操作时降低亮度，移动鼠标后自动恢复",
  idleMinutesLabel: "空闲超时（分钟）",
  idleDimLevelLabel: "调暗目标亮度 (%)",

  // Settings: Monitors
  headingMonitors: "显示器管理",
  monitorsEmpty: "暂未检测到显示器，请在主面板点击刷新。",
  hideMonitor: "隐藏",
  customName: "自定义名称",
  orderLabel: "排序权重",
  minRemapLabel: "最低映射 (%)",
  maxRemapLabel: "最高映射 (%)",
  remapHint: "将逻辑 0–100% 滑块统一映射到硬件最低–最高区间（热键、滚轮与定时任务同步生效）。",

  // Settings: Time Adjustments
  headingSchedule: "定时调节",
  addRule: "+ 添加规则",
  allDisplays: "所有显示器",
  delete: "删除",

  // Settings: Hotkeys
  headingHotkeys: "全局快捷键",
  addHotkey: "+ 添加快捷键",
  hotkeyPlaceholder: "Ctrl+Alt+Up",
  actionIncrease: "增加 %",
  actionDecrease: "降低 %",
  actionSet: "设为 %",
  actionInput: "切换输入源",
  actionToggleLink: "切换全部同步",
  actionPowerOff: "显示器待机",
  valueLabel: "数值",
  targetLabel: "目标",
};

export function resolveLocale(mode: LanguageMode, systemLocale?: string): Locale {
  if (mode === "zh-CN") return "zh-CN";
  if (mode === "en-US") return "en-US";
  const candidate = (systemLocale || navigator.language || "").toLowerCase();
  return candidate.startsWith("zh") ? "zh-CN" : "en-US";
}

export function t(locale: Locale, key: I18nKey): string {
  return locale === "zh-CN" ? ZH_CN[key] : EN_US[key];
}
