import React, { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import { type Locale, t } from "../i18n";
import type { AppConfig, MonitorInfo, VcpCode } from "../types";
import { MonitorSlider, OfficialSlider } from "./MonitorSlider";

interface Props {
  monitors: MonitorInfo[];
  config: AppConfig;
  locale: Locale;
  effectiveTheme: "dark" | "light";
  onMonitorsChange: (next: MonitorInfo[]) => void;
  onConfigChange: (next: AppConfig) => void;
}

export const FlyoutPanel: React.FC<Props> = ({
  monitors,
  config,
  locale,
  effectiveTheme,
  onMonitorsChange,
  onConfigChange,
}) => {
  const [inputSources, setInputSources] = useState<[number, string][]>([]);
  const [refreshing, setRefreshing] = useState(false);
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

  const hasSeparateSdrFor = (m: MonitorInfo) => {
    const override = config.monitors[m.id]?.sdr_replaces_primary;
    const sdrPrimary = override ?? config.sdr_replaces_primary;
    return (
      m.hdr_enabled &&
      !sdrPrimary &&
      m.backend !== "sdr_white_level" &&
      m.sdr_brightness !== null
    );
  };

  const useExtendedLayout = useMemo(() => {
    const pf = config.panel_vcp_features;
    const hasCustom = !config.safe_mode && config.custom_vcp_codes.length > 0;
    return visibleMonitors.some((m) => {
      if (hasSeparateSdrFor(m)) return true;
      if (m.backend !== "ddc_ci") return false;
      if (pf.contrast && m.contrast !== null) return true;
      if (pf.volume && m.volume !== null) return true;
      if (pf.input_source) return true;
      if (
        hasCustom &&
        config.custom_vcp_codes.some(
          (cv) => cv.monitor_id === null || cv.monitor_id === m.id
        )
      ) {
        return true;
      }
      return false;
    });
  }, [visibleMonitors, config]);

  // Focus first slider on flyout open and clear any armed power-off confirm.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    api
      .onFlyoutShown(() => {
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

  // Measure natural #panel offsetHeight so window shrinks & grows cleanly like official Twinkle Tray.
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const sendSize = () => {
      const h = Math.ceil(el.offsetHeight);
      if (h > 0) {
        api.setFlyoutHeight(h).catch(() => {});
      }
    };
    sendSize();
    const obs = new ResizeObserver(sendSize);
    obs.observe(el);
    return () => obs.disconnect();
  }, [
    visibleMonitors.length,
    config.link_all_displays,
    config.ui_style,
    useExtendedLayout,
  ]);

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

  const handleAllBrightness = (value: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(value)));
    onMonitorsChange(
      monitors.map((m) =>
        config.monitors[m.id]?.hidden ? m : { ...m, brightness: clamped }
      )
    );
    api.setAllBrightness(clamped).catch(() => {});
  };

  const handleSdrBrightness = (monitorId: string, value: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(value)));
    onMonitorsChange(
      monitors.map((m) =>
        m.id === monitorId ? { ...m, sdr_brightness: clamped } : m
      )
    );
    api.setSdrBrightness(monitorId, clamped).catch(() => {});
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

  const renderMonitors = () => {
    if (visibleMonitors.length === 0) {
      return (
        <div className="no-displays-message">
          <div>{t(locale, "emptyTitle")}</div>
          <div style={{ marginTop: 10 }}>
            <button
              type="button"
              className="button"
              disabled={refreshing}
              onClick={handleRefresh}
            >
              {refreshing ? t(locale, "scanning") : t(locale, "refresh")}
            </button>
          </div>
        </div>
      );
    }

    if (config.link_all_displays && visibleMonitors.length > 1) {
      const primary = visibleMonitors[0];
      return (
        <OfficialSlider
          name={t(locale, "allDisplays")}
          label={`${t(locale, "brightnessLabel")}, ${t(locale, "allDisplays")}`}
          level={primary.brightness}
          monitorType={primary.backend}
          scrollStep={config.scroll_step}
          className="brightness-slider"
          onChange={handleAllBrightness}
        />
      );
    }

    return visibleMonitors.map((m) => (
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
        panelFeatures={config.panel_vcp_features}
        useExtendedLayout={useExtendedLayout}
        showSeparateSdr={hasSeparateSdrFor(m)}
        scrollStep={config.scroll_step}
        locale={locale}
        cancelSignal={cancelSignal}
        onBrightnessChange={handleBrightness}
        onSdrBrightnessChange={handleSdrBrightness}
        onVcpChange={handleVcp}
        onCustomVcpChange={handleCustomVcp}
      />
    ));
  };

  return (
    <div
      className="window-base"
      data-theme={effectiveTheme}
      id="panel"
      ref={containerRef}
    >
      <div className="titlebar">
        <div className="title">{t(locale, "flyoutTitle")}</div>
        <div className="icons">
          {visibleMonitors.length > 1 && (
            <button
              type="button"
              title={t(locale, "linkAllTitle")}
              aria-label={t(locale, "linkAllTitle")}
              aria-pressed={config.link_all_displays}
              data-active={config.link_all_displays ? "true" : "false"}
              onClick={toggleLinkAll}
              className="link"
            >
              &#xE71B;
            </button>
          )}
          {ddcMonitors.length > 0 && (
            <button
              type="button"
              title={
                powerArmed
                  ? t(locale, "confirmOff")
                  : t(locale, "powerOffAllTitle")
              }
              aria-label={t(locale, "powerOffAll")}
              data-armed={powerArmed ? "true" : "false"}
              className="off"
              onClick={handlePowerOffAllClick}
            >
              &#xF71D;
            </button>
          )}
          <button
            type="button"
            title={t(locale, "settings")}
            aria-label={t(locale, "settings")}
            className="settings"
            onClick={() => api.openSettingsWindow().catch(() => {})}
          >
            &#xE713;
          </button>
        </div>
      </div>
      {renderMonitors()}
    </div>
  );
};
