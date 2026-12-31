export type MonitorBackend = "ddc_ci" | "wmi" | "sdr_white_level" | "gamma";

export type VcpCode =
  | "brightness"
  | "contrast"
  | "input_source"
  | "volume"
  | "power_mode";

export interface MonitorInfo {
  id: string;
  name: string;
  backend: MonitorBackend;
  brightness: number;
  min_brightness: number;
  max_brightness: number;
  contrast: number | null;
  max_contrast: number;
  volume: number | null;
  max_volume: number;
  input_source: number | null;
  supported_inputs: number[];
  is_primary: boolean;
  controllable: boolean;
  gdi_device_name: string | null;
  hdr_supported: boolean;
  hdr_enabled: boolean;
  sdr_brightness: number | null;
  adapter_luid_low: number | null;
  adapter_luid_high: number | null;
  target_id: number | null;
}

export type ThemeMode = "system" | "dark" | "light";

export type TrayIconStyle =
  | "default"
  | "adaptive_sun"
  | "contrast"
  | "moon"
  | "ring";

export type LanguageMode = "system" | "en-US" | "zh-CN";

export interface SystemThemeInfo {
  effective_theme: "dark" | "light";
  system_is_light: boolean;
  taskbar_is_light: boolean;
  transparency_enabled: boolean;
  accent: string;
  accent_hover: string;
  accent_rgb: string;
  accent_fg: string;
  system_locale: string;
}

export type OsdPosition =
  | "top_left"
  | "top_center"
  | "top_right"
  | "bottom_left"
  | "bottom_center"
  | "bottom_right";

export interface OsdConfig {
  enabled: boolean;
  hide_in_fullscreen: boolean;
  duration_ms: number;
  position: OsdPosition;
}

export interface IdleDimmingConfig {
  enabled: boolean;
  idle_minutes: number;
  dim_level: number;
}

export interface MonitorPreference {
  custom_name: string | null;
  hidden: boolean;
  order: number;
  min_remap: number;
  max_remap: number;
}

export interface TimeAdjustmentRule {
  id: string;
  enabled: boolean;
  time_hhmm: string;
  brightness: number;
  monitor_id: string | null;
}

export type HotkeyAction =
  | "increase_brightness"
  | "decrease_brightness"
  | "set_brightness"
  | "switch_input_source"
  | "toggle_link_all"
  | "power_off";

export interface HotkeyBinding {
  id: string;
  accelerator: string;
  action: HotkeyAction;
  monitor_id: string | null;
  value: number;
}

export interface AppConfig {
  theme: ThemeMode;
  language: LanguageMode;
  tray_icon: TrayIconStyle;
  link_all_displays: boolean;
  debounce_ms: number;
  scroll_step: number;
  taskbar_wheel_enabled: boolean;
  autostart: boolean;
  sdr_replaces_primary: boolean;
  gamma_fallback_enabled: boolean;
  osd: OsdConfig;
  idle_dimming: IdleDimmingConfig;
  monitors: Record<string, MonitorPreference>;
  time_adjustments: TimeAdjustmentRule[];
  hotkeys: HotkeyBinding[];
}

export interface OsdItem {
  id: string;
  name: string;
  brightness: number;
  backend: MonitorBackend;
  hdr_enabled: boolean;
}

export interface OsdPayload {
  items: OsdItem[];
  notice: string | null;
}
