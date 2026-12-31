import React, { useEffect, useMemo, useState } from "react";
import { api } from "./api";
import { FlyoutPanel } from "./components/FlyoutPanel";
import { OsdOverlay } from "./components/OsdOverlay";
import { SettingsPanel } from "./components/SettingsPanel";
import { resolveLocale } from "./i18n";
import type { AppConfig, MonitorInfo, SystemThemeInfo } from "./types";

const DEFAULT_CONFIG: AppConfig = {
  theme: "system",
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

function applySystemThemeVars(info: SystemThemeInfo) {
  const root = document.documentElement;
  root.setAttribute("data-theme", info.effective_theme);
  root.setAttribute(
    "data-transparency",
    info.transparency_enabled ? "on" : "off"
  );
  root.style.setProperty("--accent", info.accent);
  root.style.setProperty("--accent-hover", info.accent_hover);
  root.style.setProperty("--accent-rgb", info.accent_rgb);
  root.style.setProperty("--accent-fg", info.accent_fg);
}

export const App: React.FC = () => {
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [systemTheme, setSystemTheme] = useState<SystemThemeInfo | null>(null);
  const hash = window.location.hash;
  const isSettings = hash.startsWith("#/settings");
  const isOsd = hash.startsWith("#/osd");

  // Sync Windows 11 theme, transparency & Accent palette in ALL windows (including OSD).
  useEffect(() => {
    api
      .getSystemTheme()
      .then((info) => {
        setSystemTheme(info);
        applySystemThemeVars(info);
      })
      .catch(() => {});

    let unlistenTheme: (() => void) | undefined;
    api
      .onSystemThemeUpdated((info) => {
        setSystemTheme(info);
        applySystemThemeVars(info);
      })
      .then((fn) => {
        unlistenTheme = fn;
      });

    return () => {
      unlistenTheme?.();
    };
  }, []);

  useEffect(() => {
    if (isOsd) {
      return;
    }

    api.listMonitors().then(setMonitors).catch(() => {});
    api.getConfig().then(setConfig).catch(() => {});

    let unlistenMonitors: (() => void) | undefined;
    let unlistenConfig: (() => void) | undefined;

    api.onMonitorsUpdated(setMonitors).then((fn) => {
      unlistenMonitors = fn;
    });
    api.onConfigUpdated(setConfig).then((fn) => {
      unlistenConfig = fn;
    });

    return () => {
      unlistenMonitors?.();
      unlistenConfig?.();
    };
  }, [isOsd]);

  useEffect(() => {
    if (config.theme !== "system") {
      document.documentElement.setAttribute("data-theme", config.theme);
    } else if (systemTheme) {
      document.documentElement.setAttribute(
        "data-theme",
        systemTheme.effective_theme
      );
    } else {
      document.documentElement.removeAttribute("data-theme");
    }
  }, [config.theme, systemTheme]);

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
        onConfigChange={setConfig}
      />
    );
  }

  return (
    <FlyoutPanel
      monitors={monitors}
      config={config}
      locale={locale}
      onMonitorsChange={setMonitors}
      onConfigChange={setConfig}
    />
  );
};
