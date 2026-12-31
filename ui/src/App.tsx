import React, { useEffect, useState } from "react";
import { api } from "./api";
import { FlyoutPanel } from "./components/FlyoutPanel";
import { SettingsPanel } from "./components/SettingsPanel";
import type { AppConfig, MonitorInfo } from "./types";

const DEFAULT_CONFIG: AppConfig = {
  theme: "system",
  link_all_displays: false,
  debounce_ms: 60,
  scroll_step: 5,
  taskbar_wheel_enabled: true,
  autostart: false,
  idle_dimming: { enabled: false, idle_minutes: 10, dim_level: 10 },
  monitors: {},
  time_adjustments: [],
  hotkeys: [],
};

export const App: React.FC = () => {
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const isSettings = window.location.hash.startsWith("#/settings");

  useEffect(() => {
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
  }, []);

  useEffect(() => {
    if (config.theme === "system") {
      document.documentElement.removeAttribute("data-theme");
    } else {
      document.documentElement.setAttribute("data-theme", config.theme);
    }
  }, [config.theme]);

  if (isSettings) {
    return (
      <SettingsPanel
        monitors={monitors}
        config={config}
        onConfigChange={setConfig}
      />
    );
  }

  return (
    <FlyoutPanel
      monitors={monitors}
      config={config}
      onMonitorsChange={setMonitors}
      onConfigChange={setConfig}
    />
  );
};
