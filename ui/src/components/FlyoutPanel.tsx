import React, { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import { type Locale, t } from "../i18n";
import type { AppConfig, MonitorInfo, VcpCode } from "../types";
import { LinkIcon, PowerIcon, RefreshIcon, SettingsIcon, SunIcon } from "./Icons";
import { MonitorSlider } from "./MonitorSlider";

interface Props {
  monitors: MonitorInfo[];
  config: AppConfig;
  locale: Locale;
  onMonitorsChange: (next: MonitorInfo[]) => void;
  onConfigChange: (next: AppConfig) => void;
}

export const FlyoutPanel: React.FC<Props> = ({
  monitors,
  config,
  locale,
  onMonitorsChange,
  onConfigChange,
}) => {
  const [inputSources, setInputSources] = useState<[number, string][]>([]);
  const [refreshing, setRefreshing] = useState(false);
  const [animKey, setAnimKey] = useState(0);
  const [powerArmed, setPowerArmed] = useState(false);
  const [cancelSignal, setCancelSignal] = useState(0);
  const powerTimerRef = useRef<number | null>(null);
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

  const ddcMonitors = useMemo(
    () => visibleMonitors.filter((m) => m.backend === "ddc_ci"),
    [visibleMonitors]
  );

  // Trigger Win11 Fluent entrance animation and focus first slider on every flyout open.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    api
      .onFlyoutShown(() => {
        setAnimKey((k) => k + 1);
        setPowerArmed(false);
        setCancelSignal((c) => c + 1);
        requestAnimationFrame(() => {
          const slider = containerRef.current?.querySelector<HTMLInputElement>(
            ".brightness-slider"
          );
          slider?.focus({ preventScroll: true });
        });
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    return () => {
      if (powerTimerRef.current !== null) {
        window.clearTimeout(powerTimerRef.current);
      }
    };
  }, []);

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
    const clamped = Math.max(0, Math.min(100, Math.round(value)));
    if (config.link_all_displays) {
      onMonitorsChange(
        monitors.map((m) =>
          config.monitors[m.id]?.hidden ? m : { ...m, brightness: clamped }
        )
      );
      api.setAllBrightness(clamped).catch(() => {});
    } else {
      onMonitorsChange(
        monitors.map((m) =>
          m.id === monitorId ? { ...m, brightness: clamped } : m
        )
      );
      api.setBrightness(monitorId, clamped).catch(() => {});
    }
  };

  const handleVcp = (monitorId: string, feature: VcpCode, value: number) => {
    api.setVcp(monitorId, feature, value).catch(() => {});
  };

  const handleCustomVcp = (monitorId: string, code: number, value: number) => {
    api.setVcpRaw(monitorId, code, value).catch(() => {});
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

  const handlePowerOffAllClick = () => {
    if (!powerArmed) {
      setPowerArmed(true);
      if (powerTimerRef.current !== null) {
        window.clearTimeout(powerTimerRef.current);
      }
      powerTimerRef.current = window.setTimeout(() => {
        setPowerArmed(false);
        powerTimerRef.current = null;
      }, 3500);
      return;
    }

    if (powerTimerRef.current !== null) {
      window.clearTimeout(powerTimerRef.current);
      powerTimerRef.current = null;
    }
    setPowerArmed(false);
    for (const mon of ddcMonitors) {
      api.setVcp(mon.id, "power_mode", 0x04).catch(() => {});
    }
  };

  // Global flyout keyboard navigation: Esc cancels confirm or hides; Arrows nudge brightness.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (powerArmed) {
          e.preventDefault();
          setPowerArmed(false);
          if (powerTimerRef.current !== null) {
            window.clearTimeout(powerTimerRef.current);
            powerTimerRef.current = null;
          }
          return;
        }
        setCancelSignal((c) => c + 1);
        e.preventDefault();
        api.hideFlyout().catch(() => {});
        return;
      }

      const target = e.target as HTMLElement | null;
      const tag = target?.tagName;
      if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") {
        return;
      }

      if (
        visibleMonitors.length > 0 &&
        (e.key === "ArrowUp" ||
          e.key === "ArrowRight" ||
          e.key === "ArrowDown" ||
          e.key === "ArrowLeft")
      ) {
        e.preventDefault();
        const dir = e.key === "ArrowUp" || e.key === "ArrowRight" ? 1 : -1;
        const step = e.shiftKey ? Math.max(1, config.scroll_step) : 1;
        const first = visibleMonitors[0];
        handleBrightness(first.id, first.brightness + dir * step);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  return (
    <div
      className="flyout flyout-enter"
      ref={containerRef}
      key={animKey}
    >
      <div className="flyout-header">
        <span className="flyout-title">
          <SunIcon size={15} className="flyout-title-icon" />
          {t(locale, "flyoutTitle")}
        </span>
        {visibleMonitors.length > 1 && (
          <button
            className={`icon-btn ${config.link_all_displays ? "active" : ""}`}
            onClick={toggleLinkAll}
            title={t(locale, "linkAllTitle")}
          >
            <LinkIcon size={13} />
            {config.link_all_displays
              ? t(locale, "linked")
              : t(locale, "linkAll")}
          </button>
        )}
      </div>

      {visibleMonitors.length === 0 ? (
        <div className="empty-state">
          {t(locale, "emptyTitle")}
          <br />
          {t(locale, "emptyHint")}
        </div>
      ) : (
        <div className="monitor-list">
          {visibleMonitors.map((m) => (
            <MonitorSlider
              key={m.id}
              monitor={m}
              displayName={config.monitors[m.id]?.custom_name || m.name}
              inputSources={inputSources}
              customVcpCodes={
                config.safe_mode
                  ? []
                  : config.custom_vcp_codes.filter(
                      (cv) => cv.monitor_id === null || cv.monitor_id === m.id
                    )
              }
              scrollStep={config.scroll_step}
              locale={locale}
              cancelSignal={cancelSignal}
              onBrightnessChange={handleBrightness}
              onVcpChange={handleVcp}
              onCustomVcpChange={handleCustomVcp}
            />
          ))}
        </div>
      )}

      <div className="flyout-footer">
        <div className="flyout-footer-left">
          <button
            className="icon-btn"
            onClick={handleRefresh}
            disabled={refreshing}
          >
            <RefreshIcon
              size={13}
              className={refreshing ? "spin-icon" : undefined}
            />
            {refreshing ? t(locale, "scanning") : t(locale, "refresh")}
          </button>
          {ddcMonitors.length > 0 && (
            <button
              className={`icon-btn ${powerArmed ? "danger-armed" : ""}`}
              onClick={handlePowerOffAllClick}
              title={t(locale, "powerOffAllTitle")}
            >
              <PowerIcon size={13} />
              {powerArmed ? t(locale, "confirmOff") : t(locale, "powerOffAll")}
            </button>
          )}
        </div>
        <button
          className="icon-btn"
          onClick={() => api.openSettingsWindow().catch(() => {})}
        >
          <SettingsIcon size={13} />
          {t(locale, "settings")}
        </button>
      </div>
    </div>
  );
};
