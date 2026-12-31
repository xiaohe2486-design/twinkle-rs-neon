import React, { useEffect, useRef, useState } from "react";
import { type Locale, t } from "../i18n";
import type { CustomVcpCode, MonitorInfo, VcpCode } from "../types";
import { PowerIcon, SlidersIcon } from "./Icons";

interface Props {
  monitor: MonitorInfo;
  displayName: string;
  inputSources: [number, string][];
  customVcpCodes: CustomVcpCode[];
  scrollStep: number;
  locale: Locale;
  cancelSignal: number;
  onBrightnessChange: (monitorId: string, value: number) => void;
  onVcpChange: (monitorId: string, feature: VcpCode, value: number) => void;
  onCustomVcpChange: (monitorId: string, code: number, value: number) => void;
}

export const MonitorSlider: React.FC<Props> = ({
  monitor,
  displayName,
  inputSources,
  customVcpCodes,
  scrollStep,
  locale,
  cancelSignal,
  onBrightnessChange,
  onVcpChange,
  onCustomVcpChange,
}) => {
  const [expanded, setExpanded] = useState(false);
  const [powerArmed, setPowerArmed] = useState(false);
  const [customValues, setCustomValues] = useState<Record<number, number>>({});
  const armedTimerRef = useRef<number | null>(null);

  const clearArm = () => {
    setPowerArmed(false);
    if (armedTimerRef.current !== null) {
      window.clearTimeout(armedTimerRef.current);
      armedTimerRef.current = null;
    }
  };

  useEffect(() => {
    clearArm();
  }, [cancelSignal, expanded]);

  useEffect(() => () => clearArm(), []);

  const badgeLabel =
    monitor.backend === "wmi"
      ? t(locale, "badgeInternal")
      : monitor.backend === "sdr_white_level"
        ? t(locale, "badgeHdrSdr")
        : monitor.backend === "gamma"
          ? t(locale, "badgeGamma")
          : monitor.hdr_enabled
            ? t(locale, "badgeDdcHdr")
            : t(locale, "badgeDdc");

  const handleCardWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement;
    if (target.closest(".vcp-drawer")) {
      return;
    }
    e.preventDefault();
    const dir = e.deltaY < 0 ? 1 : -1;
    const step = e.shiftKey ? 1 : Math.max(1, scrollStep);
    const next = Math.max(0, Math.min(100, monitor.brightness + dir * step));
    if (next !== monitor.brightness) {
      onBrightnessChange(monitor.id, next);
    }
  };

  const handleVcpWheel = (
    e: React.WheelEvent<HTMLDivElement>,
    feature: VcpCode,
    current: number
  ) => {
    e.preventDefault();
    e.stopPropagation();
    const dir = e.deltaY < 0 ? 1 : -1;
    const step = e.shiftKey ? 1 : Math.max(1, scrollStep);
    const next = Math.max(0, Math.min(100, current + dir * step));
    if (next !== current) {
      onVcpChange(monitor.id, feature, next);
    }
  };

  const handleSliderKeyDown = (
    e: React.KeyboardEvent<HTMLInputElement>,
    current: number,
    apply: (next: number) => void
  ) => {
    if (e.key === "PageUp" || e.key === "PageDown") {
      e.preventDefault();
      const step = Math.max(10, scrollStep);
      const dir = e.key === "PageUp" ? 1 : -1;
      apply(Math.max(0, Math.min(100, current + dir * step)));
    } else if (
      e.shiftKey &&
      (e.key === "ArrowUp" ||
        e.key === "ArrowRight" ||
        e.key === "ArrowDown" ||
        e.key === "ArrowLeft")
    ) {
      e.preventDefault();
      const dir = e.key === "ArrowUp" || e.key === "ArrowRight" ? 1 : -1;
      apply(Math.max(0, Math.min(100, current + dir * Math.max(1, scrollStep))));
    }
  };

  const handlePowerOffClick = () => {
    if (!powerArmed) {
      setPowerArmed(true);
      if (armedTimerRef.current !== null) {
        window.clearTimeout(armedTimerRef.current);
      }
      armedTimerRef.current = window.setTimeout(() => {
        setPowerArmed(false);
        armedTimerRef.current = null;
      }, 3500);
      return;
    }
    clearArm();
    onVcpChange(monitor.id, "power_mode", 0x04);
  };

  return (
    <div
      className="monitor-card"
      onWheel={handleCardWheel}
      title={t(locale, "wheelHint")}
    >
      <div className="monitor-row-top">
        <span className="monitor-name" title={monitor.id}>
          {displayName}
        </span>
        <div className="monitor-meta">
          <span className="badge">{badgeLabel}</span>
          {monitor.backend === "ddc_ci" && (
            <button
              className={`icon-btn vcp-toggle ${expanded ? "active" : ""}`}
              onClick={() => setExpanded((v) => !v)}
              title={t(locale, "vcpButtonTitle")}
            >
              <SlidersIcon size={12} />
              {t(locale, "vcpButton")}
            </button>
          )}
        </div>
      </div>

      <div className="slider-row">
        <input
          type="range"
          min={0}
          max={100}
          value={monitor.brightness}
          aria-label={displayName}
          className="fluent-slider brightness-slider"
          style={{ "--pct": `${monitor.brightness}%` } as React.CSSProperties}
          onKeyDown={(e) =>
            handleSliderKeyDown(e, monitor.brightness, (v) =>
              onBrightnessChange(monitor.id, v)
            )
          }
          onChange={(e) => onBrightnessChange(monitor.id, Number(e.target.value))}
        />
        <span className="slider-value">{monitor.brightness}</span>
      </div>

      {expanded && monitor.backend === "ddc_ci" && (
        <div className="vcp-drawer">
          {monitor.contrast !== null && (
            <div
              className="vcp-row"
              onWheel={(e) =>
                handleVcpWheel(e, "contrast", monitor.contrast ?? 0)
              }
            >
              <label>{t(locale, "contrast")}</label>
              <input
                type="range"
                min={0}
                max={100}
                value={monitor.contrast}
                aria-label={`${displayName} ${t(locale, "contrast")}`}
                className="fluent-slider"
                style={{ "--pct": `${monitor.contrast}%` } as React.CSSProperties}
                onKeyDown={(e) =>
                  handleSliderKeyDown(e, monitor.contrast ?? 0, (v) =>
                    onVcpChange(monitor.id, "contrast", v)
                  )
                }
                onChange={(e) =>
                  onVcpChange(monitor.id, "contrast", Number(e.target.value))
                }
              />
              <span className="vcp-value">{monitor.contrast}</span>
            </div>
          )}

          {monitor.volume !== null && (
            <div
              className="vcp-row"
              onWheel={(e) => handleVcpWheel(e, "volume", monitor.volume ?? 0)}
            >
              <label>{t(locale, "volume")}</label>
              <input
                type="range"
                min={0}
                max={100}
                value={monitor.volume}
                aria-label={`${displayName} ${t(locale, "volume")}`}
                className="fluent-slider"
                style={{ "--pct": `${monitor.volume}%` } as React.CSSProperties}
                onKeyDown={(e) =>
                  handleSliderKeyDown(e, monitor.volume ?? 0, (v) =>
                    onVcpChange(monitor.id, "volume", v)
                  )
                }
                onChange={(e) =>
                  onVcpChange(monitor.id, "volume", Number(e.target.value))
                }
              />
              <span className="vcp-value">{monitor.volume}</span>
            </div>
          )}

          {customVcpCodes.map((cv) => {
            const min = Math.max(0, cv.min_value);
            const max = Math.max(min + 1, cv.max_value);
            const val = customValues[cv.code] ?? min;
            const pct = Math.max(0, Math.min(100, ((val - min) / (max - min)) * 100));
            return (
              <div className="vcp-row" key={cv.id}>
                <label
                  title={`VCP 0x${cv.code.toString(16).toUpperCase().padStart(2, "0")}`}
                >
                  {cv.name || `0x${cv.code.toString(16).toUpperCase().padStart(2, "0")}`}
                </label>
                <input
                  type="range"
                  min={min}
                  max={max}
                  value={val}
                  aria-label={`${displayName} ${cv.name}`}
                  className="fluent-slider"
                  style={{ "--pct": `${pct}%` } as React.CSSProperties}
                  onChange={(e) => {
                    const next = Number(e.target.value);
                    setCustomValues((prev) => ({ ...prev, [cv.code]: next }));
                    onCustomVcpChange(monitor.id, cv.code, next);
                  }}
                />
                <span className="vcp-value">{val}</span>
              </div>
            );
          })}

          <div className="vcp-row">
            <label>{t(locale, "input")}</label>
            <select
              value={monitor.input_source ?? ""}
              onChange={(e) => {
                const code = Number(e.target.value);
                if (!Number.isNaN(code)) {
                  onVcpChange(monitor.id, "input_source", code);
                }
              }}
              style={{ flex: 1 }}
            >
              <option value="">{t(locale, "switchInputPlaceholder")}</option>
              {inputSources.map(([code, label]) => (
                <option key={code} value={code}>
                  {label} (0x{code.toString(16).toUpperCase().padStart(2, "0")})
                </option>
              ))}
            </select>
            <button
              className={`btn-danger ${powerArmed ? "armed" : ""}`}
              title={t(locale, "powerOffTitle")}
              onClick={handlePowerOffClick}
            >
              <PowerIcon size={12} />
              {powerArmed ? t(locale, "powerOffConfirm") : t(locale, "powerOff")}
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
