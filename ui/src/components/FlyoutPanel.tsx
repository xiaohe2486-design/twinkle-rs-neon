import React, { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import type { AppConfig, MonitorInfo, VcpCode } from "../types";
import { MonitorSlider } from "./MonitorSlider";

interface Props {
  monitors: MonitorInfo[];
  config: AppConfig;
  onMonitorsChange: (next: MonitorInfo[]) => void;
  onConfigChange: (next: AppConfig) => void;
}

export const FlyoutPanel: React.FC<Props> = ({
  monitors,
  config,
  onMonitorsChange,
  onConfigChange,
}) => {
  const [inputSources, setInputSources] = useState<[number, string][]>([]);
  const [refreshing, setRefreshing] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.listInputSources().then(setInputSources).catch(() => {});
  }, []);

  const visibleMonitors = useMemo(() => {
    return monitors
      .filter((m) => !config.monitors[m.id]?.hidden)
      .sort((a, b) => {
        const oa = config.monitors[a.id]?.order ?? 0;
        const ob = config.monitors[b.id]?.order ?? 0;
        return oa - ob;
      });
  }, [monitors, config.monitors]);

  // Dynamically fit flyout height to rendered content
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const obs = new ResizeObserver(() => {
      const h = Math.ceil(el.scrollHeight) + 2;
      api.setFlyoutHeight(h).catch(() => {});
    });
    obs.observe(el);
    return () => obs.disconnect();
  }, [visibleMonitors.length]);

  const handleBrightness = (monitorId: string, value: number) => {
    if (config.link_all_displays) {
      onMonitorsChange(monitors.map((m) => ({ ...m, brightness: value })));
      api.setAllBrightness(value).catch(() => {});
    } else {
      onMonitorsChange(
        monitors.map((m) => (m.id === monitorId ? { ...m, brightness: value } : m))
      );
      api.setBrightness(monitorId, value).catch(() => {});
    }
  };

  const handleVcp = (monitorId: string, feature: VcpCode, value: number) => {
    api.setVcp(monitorId, feature, value).catch(() => {});
  };

  const toggleLinkAll = () => {
    const next = { ...config, link_all_displays: !config.link_all_displays };
    onConfigChange(next);
    api.saveConfig(next).catch(() => {});
  };

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      const updated = await api.refreshMonitors();
      onMonitorsChange(updated);
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <div className="flyout" ref={containerRef}>
      <div className="flyout-header">
        <span className="flyout-title">Adjust Brightness</span>
        {visibleMonitors.length > 1 && (
          <button
            className={`icon-btn ${config.link_all_displays ? "active" : ""}`}
            onClick={toggleLinkAll}
            title="Sync brightness across all displays"
          >
            {config.link_all_displays ? "Linked" : "Link All"}
          </button>
        )}
      </div>

      {visibleMonitors.length === 0 ? (
        <div className="empty-state">
          No controllable displays detected.
          <br />
          Ensure DDC/CI is enabled in your monitor OSD.
        </div>
      ) : (
        <div className="monitor-list">
          {visibleMonitors.map((m) => (
            <MonitorSlider
              key={m.id}
              monitor={m}
              displayName={config.monitors[m.id]?.custom_name || m.name}
              inputSources={inputSources}
              onBrightnessChange={handleBrightness}
              onVcpChange={handleVcp}
            />
          ))}
        </div>
      )}

      <div className="flyout-footer">
        <button className="icon-btn" onClick={handleRefresh} disabled={refreshing}>
          {refreshing ? "Scanning..." : "Refresh"}
        </button>
        <button
          className="icon-btn"
          onClick={() => api.openSettingsWindow().catch(() => {})}
        >
          Settings
        </button>
      </div>
    </div>
  );
};
