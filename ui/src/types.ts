export type MonitorBackend = "ddc_ci" | "wmi";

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
  volume: number | null;
  input_source: number | null;
  is_primary: boolean;
  controllable: boolean;
}

export type ThemeMode = "system" | "dark" | "light";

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
  | "switch_input_source";

export interface HotkeyBinding {
  id: string;
  accelerator: string;
  action: HotkeyAction;
  monitor_id: string | null;
  value: number;
}

export interface AppConfig {
  theme: ThemeMode;
  link_all_displays: boolean;
  debounce_ms: number;
  scroll_step: number;
  taskbar_wheel_enabled: boolean;
  autostart: boolean;
  idle_dimming: IdleDimmingConfig;
  monitors: Record<string, MonitorPreference>;
  time_adjustments: TimeAdjustmentRule[];
  hotkeys: HotkeyBinding[];
}
