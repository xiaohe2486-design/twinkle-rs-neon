import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppConfig,
  DiagnosticsInfo,
  MonitorInfo,
  OsdPayload,
  SolarPreview,
  SystemThemeInfo,
  VcpCode,
  VcpValue,
} from "./types";

export const api = {
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  refreshMonitors: () => invoke<MonitorInfo[]>("refresh_monitors"),
  setBrightness: (monitorId: string, brightness: number) =>
    invoke<number>("set_brightness", { monitorId, brightness }),
  setSdrBrightness: (monitorId: string, brightness: number) =>
    invoke<number>("set_sdr_brightness", { monitorId, brightness }),
  setAllBrightness: (brightness: number) =>
    invoke<[string, number][]>("set_all_brightness", { brightness }),
  setVcp: (monitorId: string, feature: VcpCode, value: number) =>
    invoke<void>("set_vcp", { monitorId, feature, value }),
  setVcpRaw: (monitorId: string, code: number, value: number) =>
    invoke<void>("set_vcp_raw", { monitorId, code, value }),
  readVcpRaw: (monitorId: string, code: number) =>
    invoke<VcpValue>("read_vcp_raw", { monitorId, code }),
  getMonitorCapabilities: (monitorId: string) =>
    invoke<string>("get_monitor_capabilities", { monitorId }),
  getSolarPreview: (latitude: number, longitude: number) =>
    invoke<SolarPreview | null>("get_solar_preview", { latitude, longitude }),
  testOsd: () => invoke<void>("test_osd"),
  getOsdPayload: () => invoke<OsdPayload | null>("get_osd_payload"),
  getHotkeyWarnings: () => invoke<string[]>("get_hotkey_warnings"),
  getDiagnostics: () => invoke<DiagnosticsInfo>("get_diagnostics"),
  listRunningApps: () => invoke<string[]>("list_running_apps"),
  readLogTail: (maxLines?: number) =>
    invoke<string>("read_log_tail", { maxLines }),
  clearLog: () => invoke<void>("clear_log"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  listInputSources: () => invoke<[number, string][]>("list_input_sources"),
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<AppConfig>("save_config", { config }),
  getSystemTheme: () => invoke<SystemThemeInfo>("get_system_theme"),
  hideFlyout: () => invoke<void>("hide_flyout"),
  setFlyoutHeight: (height: number) => invoke<void>("set_flyout_height", { height }),
  openSettingsWindow: () => invoke<void>("open_settings_window"),

  onMonitorsUpdated: (cb: (monitors: MonitorInfo[]) => void): Promise<UnlistenFn> =>
    listen<MonitorInfo[]>("monitors-updated", (e) => cb(e.payload)),
  onConfigUpdated: (cb: (config: AppConfig) => void): Promise<UnlistenFn> =>
    listen<AppConfig>("config-updated", (e) => cb(e.payload)),
  onSystemThemeUpdated: (cb: (theme: SystemThemeInfo) => void): Promise<UnlistenFn> =>
    listen<SystemThemeInfo>("system-theme-updated", (e) => cb(e.payload)),
  onHotkeyWarningsUpdated: (cb: (warnings: string[]) => void): Promise<UnlistenFn> =>
    listen<string[]>("hotkey-warnings-updated", (e) => cb(e.payload)),
  onFlyoutShown: (cb: () => void): Promise<UnlistenFn> =>
    listen<void>("flyout-shown", () => cb()),
  onTaskbarPosition: (
    cb: (pos: "BOTTOM" | "TOP" | "LEFT" | "RIGHT") => void
  ): Promise<UnlistenFn> =>
    listen<"BOTTOM" | "TOP" | "LEFT" | "RIGHT">("taskbar-position", (e) =>
      cb(e.payload)
    ),
};
