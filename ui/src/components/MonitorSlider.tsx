import React, { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { type Locale, t } from "../i18n";
import type {
  CustomVcpCode,
  MonitorBackend,
  MonitorInfo,
  PanelVcpFeatures,
  VcpCode,
} from "../types";

export interface OfficialSliderProps {
  name?: string;
  label: string;
  level: number;
  min?: number;
  max?: number;
  monitorType?: MonitorBackend;
  icon?: boolean;
  height?: "short";
  scrollStep?: number;
  className?: string;
  afterName?: React.ReactNode;
  onChange: (value: number) => void;
}

const clampVal = (v: number, min: number, max: number) =>
  Math.max(min, Math.min(max, Math.round(v)));

export const OfficialSlider: React.FC<OfficialSliderProps> = ({
  name,
  label,
  level,
  min = 0,
  max = 100,
  monitorType = "ddc_ci",
  icon = true,
  height,
  scrollStep = 5,
  className,
  afterName,
  onChange,
}) => {
  const safeLevel = clampVal(level, min, max);
  const [draft, setDraft] = useState(String(safeLevel));
  const [editing, setEditing] = useState(false);

  useEffect(() => {
    if (!editing) {
      setDraft(String(safeLevel));
    }
  }, [safeLevel, editing]);

  const span = Math.max(1, max - min);
  const pct = Math.max(0, Math.min(100, ((safeLevel - min) / span) * 100));

  const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const dir = e.deltaY < 0 ? 1 : -1;
    const step = e.shiftKey ? 1 : Math.max(1, scrollStep);
    const next = clampVal(safeLevel + dir * step, min, max);
    if (next !== safeLevel) {
      onChange(next);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "PageUp" || e.key === "PageDown") {
      e.preventDefault();
      const dir = e.key === "PageUp" ? 1 : -1;
      onChange(clampVal(safeLevel + dir * Math.max(10, scrollStep), min, max));
    } else if (
      e.shiftKey &&
      (e.key === "ArrowUp" ||
        e.key === "ArrowRight" ||
        e.key === "ArrowDown" ||
        e.key === "ArrowLeft")
    ) {
      e.preventDefault();
      const dir = e.key === "ArrowUp" || e.key === "ArrowRight" ? 1 : -1;
      onChange(clampVal(safeLevel + dir * Math.max(1, scrollStep), min, max));
    }
  };

  const commitDraft = () => {
    setEditing(false);
    const parsed = Number(draft);
    if (draft.trim() !== "" && Number.isFinite(parsed)) {
      const next = clampVal(parsed, min, max);
      setDraft(String(next));
      if (next !== safeLevel) onChange(next);
    } else {
      setDraft(String(safeLevel));
    }
  };

  return (
    <div className="monitor-item" onWheel={handleWheel}>
      {name && (
        <div className="name-row">
          {icon && (
            <div className="icon">
              {monitorType === "wmi" ? (
                <span>&#xE770;</span>
              ) : (
                <span>&#xE7F4;</span>
              )}
            </div>
          )}
          <div className="title" title={name}>
            {name}
          </div>
          {afterName}
        </div>
      )}
      <div className="input--range" data-height={height}>
        <div className="rangeGroup">
          <input
            type="range"
            aria-label={label}
            min={min}
            max={max}
            value={safeLevel}
            data-percent={`${safeLevel}%`}
            className={className ? `range ${className}` : "range"}
            onKeyDown={handleKeyDown}
            onChange={(e) => onChange(clampVal(Number(e.target.value), min, max))}
          />
          <div className="progress" style={{ width: `${pct}%` }} />
        </div>
        <input
          type="number"
          aria-label={label}
          min={min}
          max={max}
          value={editing ? draft : safeLevel}
          className="val"
          onFocus={() => {
            setEditing(true);
            setDraft(String(safeLevel));
          }}
          onChange={(e) => {
            const raw = e.target.value;
            setDraft(raw);
            const parsed = Number(raw);
            if (raw.trim() !== "" && Number.isFinite(parsed)) {
              const clamped = clampVal(parsed, min, max);
              if (clamped >= min && clamped <= max && String(clamped) === raw.trim()) {
                onChange(clamped);
              }
            }
          }}
          onBlur={commitDraft}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              commitDraft();
              (e.target as HTMLInputElement).blur();
            } else if (e.key === "Escape") {
              setEditing(false);
              setDraft(String(safeLevel));
              (e.target as HTMLInputElement).blur();
            }
          }}
        />
      </div>
    </div>
  );
};

interface Props {
  monitor: MonitorInfo;
  displayName: string;
  inputSources: [number, string][];
  customVcpCodes: CustomVcpCode[];
  panelFeatures: PanelVcpFeatures;
  useExtendedLayout: boolean;
  showSeparateSdr: boolean;
  scrollStep: number;
  locale: Locale;
  cancelSignal: number;
  onBrightnessChange: (monitorId: string, value: number) => void;
  onSdrBrightnessChange: (monitorId: string, value: number) => void;
  onVcpChange: (monitorId: string, feature: VcpCode, value: number) => void;
  onCustomVcpChange: (monitorId: string, code: number, value: number) => void;
}

export const MonitorSlider: React.FC<Props> = ({
  monitor,
  displayName,
  inputSources,
  customVcpCodes,
  panelFeatures,
  useExtendedLayout,
  showSeparateSdr,
  scrollStep,
  locale,
  cancelSignal,
  onBrightnessChange,
  onSdrBrightnessChange,
  onVcpChange,
  onCustomVcpChange,
}) => {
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
  }, [cancelSignal]);

  useEffect(() => () => clearArm(), []);

  useEffect(() => {
    if (monitor.backend !== "ddc_ci" || customVcpCodes.length === 0) {
      return;
    }
    let cancelled = false;
    for (const cv of customVcpCodes) {
      if (cv.code in customValues) continue;
      api
        .readVcpRaw(monitor.id, cv.code)
        .then((res) => {
          if (cancelled) return;
          const min = Math.max(0, cv.min_value);
          const max = Math.max(min + 1, cv.max_value);
          setCustomValues((prev) =>
            cv.code in prev
              ? prev
              : { ...prev, [cv.code]: clampVal(res.current, min, max) }
          );
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [monitor.id, monitor.backend, customVcpCodes]);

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

  const renderPowerButton = () => {
    if (!panelFeatures.power_state || monitor.backend !== "ddc_ci") {
      return null;
    }
    const label = powerArmed
      ? t(locale, "turnOffConfirm")
      : t(locale, "turnOff");
    return (
      <button
        type="button"
        className={`feature-power-icon simple ${powerArmed ? "armed" : ""}`}
        aria-label={`${label}, ${displayName}`}
        title={t(locale, "powerOffAllTitle")}
        onClick={handlePowerOffClick}
      >
        <span className="icon vfix" aria-hidden="true">
          &#xE7E8;
        </span>
        <span>{label}</span>
      </button>
    );
  };

  const brightnessLabel = `${t(locale, "brightnessLabel")}, ${displayName}`;

  if (!useExtendedLayout) {
    return (
      <OfficialSlider
        name={displayName}
        label={brightnessLabel}
        level={monitor.brightness}
        monitorType={monitor.backend}
        scrollStep={scrollStep}
        className="brightness-slider"
        afterName={renderPowerButton()}
        onChange={(v) => onBrightnessChange(monitor.id, v)}
      />
    );
  }

  const labelByCode = new Map(inputSources);
  const inputButtons =
    monitor.supported_inputs.length > 0
      ? monitor.supported_inputs.map((code) => ({
          code,
          label:
            labelByCode.get(code) ??
            `0x${code.toString(16).toUpperCase().padStart(2, "0")}`,
          active: monitor.input_source === code,
        }))
      : inputSources.map(([code, lbl]) => ({
          code,
          label: lbl,
          active: monitor.input_source === code,
        }));

  return (
    <div className="monitor-sliders extended">
      <div
        className="monitor-item"
        style={{ height: "auto", paddingBottom: "18px" }}
      >
        <div className="name-row">
          <div className="icon">
            {monitor.backend === "wmi" ? (
              <span>&#xE770;</span>
            ) : (
              <span>&#xE7F4;</span>
            )}
          </div>
          <div className="title" title={displayName}>
            {displayName}
          </div>
          {renderPowerButton()}
        </div>
      </div>

      <div className="feature-row feature-brightness">
        <div className="feature-icon">
          <span className="icon vfix">&#xE706;</span>
        </div>
        <OfficialSlider
          label={brightnessLabel}
          level={monitor.brightness}
          monitorType={monitor.backend}
          scrollStep={scrollStep}
          className="brightness-slider"
          onChange={(v) => onBrightnessChange(monitor.id, v)}
        />
      </div>

      {monitor.backend === "ddc_ci" &&
        panelFeatures.contrast &&
        monitor.contrast !== null && (
          <div className="feature-row feature-contrast">
            <div className="feature-icon">
              <span className="icon vfix">&#xE793;</span>
            </div>
            <OfficialSlider
              label={`${t(locale, "contrast")}, ${displayName}`}
              level={monitor.contrast}
              monitorType={monitor.backend}
              scrollStep={scrollStep}
              onChange={(v) => onVcpChange(monitor.id, "contrast", v)}
            />
          </div>
        )}

      {monitor.backend === "ddc_ci" &&
        panelFeatures.volume &&
        monitor.volume !== null && (
          <div className="feature-row feature-volume">
            <div className="feature-icon">
              <span className="icon vfix">&#xE767;</span>
            </div>
            <OfficialSlider
              label={`${t(locale, "volume")}, ${displayName}`}
              level={monitor.volume}
              monitorType={monitor.backend}
              scrollStep={scrollStep}
              onChange={(v) => onVcpChange(monitor.id, "volume", v)}
            />
          </div>
        )}

      {monitor.backend === "ddc_ci" &&
        panelFeatures.input_source &&
        inputButtons.length > 0 && (
          <div className="feature-row feature-inputs">
            <div className="feature-icon">
              <span className="icon vfix">&#xE839;</span>
            </div>
            <div className="input-buttons">
              {inputButtons.map(({ code, label, active }) => (
                <button
                  key={code}
                  type="button"
                  className={active ? "button disabled" : "button"}
                  disabled={active}
                  onClick={() => onVcpChange(monitor.id, "input_source", code)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        )}

      {monitor.backend === "ddc_ci" &&
        customVcpCodes.map((cv) => {
          const min = Math.max(0, cv.min_value);
          const max = Math.max(min + 1, cv.max_value);
          const val = customValues[cv.code] ?? min;
          return (
            <div className="feature-row feature-custom" key={cv.id}>
              <div
                className="feature-icon"
                title={
                  cv.name ||
                  `VCP 0x${cv.code.toString(16).toUpperCase().padStart(2, "0")}`
                }
              >
                <span className="icon vfix">&#xE897;</span>
              </div>
              <OfficialSlider
                label={`${cv.name || cv.code}, ${displayName}`}
                level={val}
                min={min}
                max={max}
                monitorType={monitor.backend}
                scrollStep={scrollStep}
                onChange={(next) => {
                  setCustomValues((prev) => ({ ...prev, [cv.code]: next }));
                  onCustomVcpChange(monitor.id, cv.code, next);
                }}
              />
            </div>
          );
        })}

      {showSeparateSdr && monitor.sdr_brightness !== null && (
        <div className="feature-row feature-hdr">
          <div className="feature-icon">
            <span className="icon icon-text vfix">SDR</span>
          </div>
          <OfficialSlider
            label={`SDR ${brightnessLabel}`}
            level={monitor.sdr_brightness}
            monitorType={monitor.backend}
            scrollStep={scrollStep}
            onChange={(v) => onSdrBrightnessChange(monitor.id, v)}
          />
        </div>
      )}
    </div>
  );
};
