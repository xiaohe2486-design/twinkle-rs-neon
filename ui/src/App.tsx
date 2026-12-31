import React, { useEffect, useMemo, useState } from "react";
import { api } from "./api";
import { FlyoutPanel } from "./components/FlyoutPanel";
import { OsdOverlay } from "./components/OsdOverlay";
import { SettingsPanel } from "./components/SettingsPanel";
import { resolveLocale } from "./i18n";
import type { AppConfig, MonitorInfo, SystemThemeInfo } from "./types";

const DEFAULT_CONFIG: AppConfig = {
  theme: "system",
  ui_style: "win10",
  use_acrylic: true,
  panel_vcp_features: {
    contrast: false,
    volume: false,
    input_source: false,
    power_state: false,
  },
  language: "system",
  tray_icon: "default",
  link_all_displays: false,
  debounce_ms: 60,
  scroll_step: 5,
  taskbar_wheel_enabled: true,
  autostart: false,
  sdr_replaces_primary: true,
  gamma_fallback_enabled: false,
  safe_mode: false,
  ddc_retries: 3,
  ddc_retry_delay_ms: 45,
  custom_vcp_codes: [],
  solar_location: { latitude: 35.6762, longitude: 139.6503 },
  app_profiles_restore_previous: true,
  app_profiles: [],
  osd: {
    enabled: true,
    hide_in_fullscreen: true,
    duration_ms: 1800,
    position: "bottom_center",
  },
  idle_dimming: { enabled: false, idle_minutes: 10, dim_level: 10 },
  monitors: {},
  time_adjustments: [],
  hotkeys: [],
};

function applyThemeAttributes(
  info: SystemThemeInfo | null,
  config: AppConfig,
  taskbarPos: "BOTTOM" | "TOP" | "LEFT" | "RIGHT",
  mode: "normal" | "overlay" | "settings"
) {
  const root = document.documentElement;
  const appRoot = document.getElementById("root");
  const body = document.body;

  const effectiveTheme =
    config.theme !== "system"
      ? config.theme
      : info?.effective_theme ?? "dark";
  const osIsWin11 = info?.os_is_win11 ?? false;
  const effectiveUiStyle =
    config.ui_style === "system"
      ? osIsWin11
        ? "win11"
        : "win10"
      : config.ui_style;
  const isWin11 = effectiveUiStyle === "win11";
  const transparent = info?.transparency_enabled ?? true;
  const useAcrylic = transparent && config.use_acrylic;

  root.setAttribute("data-theme", effectiveTheme);
  root.setAttribute("data-transparency", useAcrylic ? "on" : "off");

  body.dataset.theme = effectiveTheme;
  body.dataset.isWin11 = isWin11 ? "true" : "false";
  body.dataset.transparent = transparent ? "true" : "false";
  body.dataset.acrylic = useAcrylic ? "true" : "false";
  body.dataset.coloredTaskbar = info?.colored_taskbar ? "true" : "false";
  body.dataset.fluentIcons = isWin11 ? "true" : "false";
  body.dataset.segoeUIVariable = isWin11 ? "true" : "false";
  body.dataset.nativeMica = isWin11 && useAcrylic && osIsWin11 ? "true" : "false";

  if (appRoot) {
    appRoot.dataset.mode = mode;
    appRoot.dataset.visible = "true";
    appRoot.dataset.position = taskbarPos;
    appRoot.dataset.fluentIcons = isWin11 ? "true" : "false";
    appRoot.dataset.segoeUIVariable = isWin11 ? "true" : "false";
  }

  if (info) {
    const vars: Record<string, string> = {
      "--system-accent-color": info.accent,
      "--system-accent-light": info.accent_light,
      "--system-accent-medium": info.accent_medium,
      "--system-accent-dark": info.accent_dark,
      "--system-accent-light1": info.accent_light1,
      "--system-accent-light2": info.accent_light2,
      "--system-accent-light3": info.accent_light3,
      "--system-accent-dark1": info.accent_dark1,
      "--system-accent-dark2": info.accent_dark2,
      "--system-accent-dark3": info.accent_dark3,
      "--system-accent-transparent": `rgba(${info.accent_rgb}, 0.85)`,
      "--accent": info.accent,
      "--accent-hover": info.accent_hover,
      "--accent-rgb": info.accent_rgb,
      "--accent-fg": info.accent_fg,
    };
    for (const [k, v] of Object.entries(vars)) {
      root.style.setProperty(k, v);
      body.style.setProperty(k, v);
    }
  }
}

export const App: React.FC = () => {
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [systemTheme, setSystemTheme] = useState<SystemThemeInfo | null>(null);
  const [taskbarPos, setTaskbarPos] = useState<
    "BOTTOM" | "TOP" | "LEFT" | "RIGHT"
  >("BOTTOM");

  const hash = window.location.hash;
  const isSettings = hash.startsWith("#/settings");
  const isOsd = hash.startsWith("#/osd");
  const mode = isOsd ? "overlay" : isSettings ? "settings" : "normal";

  // Track window focus for official titlebar caption dimming.
  useEffect(() => {
    document.body.dataset.focused = document.hasFocus() ? "true" : "false";
    const onFocus = () => {
      document.body.dataset.focused = "true";
    };
    const onBlur = () => {
      document.body.dataset.focused = "false";
    };
    window.addEventListener("focus", onFocus);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  // Sync Windows theme, UI style, transparency, Accent palette, and taskbar edge.
  useEffect(() => {
    api.getSystemTheme().then(setSystemTheme).catch(() => {});
    let unlistenTheme: (() => void) | undefined;
    let unlistenPos: (() => void) | undefined;

    api.onSystemThemeUpdated(setSystemTheme).then((fn) => {
      unlistenTheme = fn;
    });
    api.onTaskbarPosition(setTaskbarPos).then((fn) => {
      unlistenPos = fn;
    });

    return () => {
      unlistenTheme?.();
      unlistenPos?.();
    };
  }, []);

  useEffect(() => {
    api.getConfig().then(setConfig).catch(() => {});
    let unlistenConfig: (() => void) | undefined;
    api.onConfigUpdated(setConfig).then((fn) => {
      unlistenConfig = fn;
    });

    let unlistenMonitors: (() => void) | undefined;
    if (!isOsd) {
      api.listMonitors().then(setMonitors).catch(() => {});
      api.onMonitorsUpdated(setMonitors).then((fn) => {
        unlistenMonitors = fn;
      });
    }

    return () => {
      unlistenMonitors?.();
      unlistenConfig?.();
    };
  }, [isOsd]);

  useEffect(() => {
    applyThemeAttributes(systemTheme, config, taskbarPos, mode);
  }, [systemTheme, config, taskbarPos, mode]);

  const effectiveTheme =
    config.theme !== "system"
      ? config.theme
      : systemTheme?.effective_theme ?? "dark";

  const locale = useMemo(
    () => resolveLocale(config.language, systemTheme?.system_locale),
    [config.language, systemTheme?.system_locale]
  );

  if (isOsd) {
    return <OsdOverlay />;
  }

  if (isSettings) {
    return (
      <SettingsPanel
        monitors={monitors}
        config={config}
        locale={locale}
        effectiveTheme={effectiveTheme}
        onConfigChange={setConfig}
      />
    );
  }

  return (
    <FlyoutPanel
      monitors={monitors}
      config={config}
      locale={locale}
      effectiveTheme={effectiveTheme}
      onMonitorsChange={setMonitors}
      onConfigChange={setConfig}
    />
  );
};
