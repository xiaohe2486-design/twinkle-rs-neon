import React, { useState } from "react";
import type { MonitorInfo, VcpCode } from "../types";

interface Props {
  monitor: MonitorInfo;
  displayName: string;
  inputSources: [number, string][];
  onBrightnessChange: (monitorId: string, value: number) => void;
  onVcpChange: (monitorId: string, feature: VcpCode, value: number) => void;
}

export const MonitorSlider: React.FC<Props> = ({
  monitor,
  displayName,
  inputSources,
  onBrightnessChange,
  onVcpChange,
}) => {
  const [expanded, setExpanded] = useState(false);

  return (
    <div className="monitor-card">
      <div className="monitor-row-top">
        <span className="monitor-name" title={monitor.id}>
          {displayName}
        </span>
        <div className="monitor-meta">
          <span className="badge">
            {monitor.backend === "wmi"
              ? "Internal"
              : monitor.backend === "sdr_white_level"
                ? "HDR/SDR"
                : monitor.backend === "gamma"
                  ? "Gamma"
                  : monitor.hdr_enabled
                    ? "DDC · HDR"
                    : "DDC/CI"}
          </span>
          {monitor.backend === "ddc_ci" && (
            <button
              className={`icon-btn ${expanded ? "active" : ""}`}
              style={{ padding: "2px 6px", fontSize: 11 }}
              onClick={() => setExpanded((v) => !v)}
              title="Contrast, Volume, Input & Power"
            >
              VCP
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
          className="fluent-slider"
          style={{ "--pct": `${monitor.brightness}%` } as React.CSSProperties}
          onChange={(e) => onBrightnessChange(monitor.id, Number(e.target.value))}
        />
        <span className="slider-value">{monitor.brightness}</span>
      </div>

      {expanded && monitor.backend === "ddc_ci" && (
        <div className="vcp-drawer">
          {monitor.contrast !== null && (
            <div className="vcp-row">
              <label>Contrast</label>
              <input
                type="range"
                min={0}
                max={100}
                value={monitor.contrast}
                className="fluent-slider"
                style={{ "--pct": `${monitor.contrast}%` } as React.CSSProperties}
                onChange={(e) =>
                  onVcpChange(monitor.id, "contrast", Number(e.target.value))
                }
              />
              <span style={{ width: 26, textAlign: "right" }}>{monitor.contrast}</span>
            </div>
          )}

          {monitor.volume !== null && (
            <div className="vcp-row">
              <label>Volume</label>
              <input
                type="range"
                min={0}
                max={100}
                value={monitor.volume}
                className="fluent-slider"
                style={{ "--pct": `${monitor.volume}%` } as React.CSSProperties}
                onChange={(e) =>
                  onVcpChange(monitor.id, "volume", Number(e.target.value))
                }
              />
              <span style={{ width: 26, textAlign: "right" }}>{monitor.volume}</span>
            </div>
          )}

          <div className="vcp-row">
            <label>Input</label>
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
              <option value="">Switch input...</option>
              {inputSources.map(([code, label]) => (
                <option key={code} value={code}>
                  {label} (0x{code.toString(16).toUpperCase().padStart(2, "0")})
                </option>
              ))}
            </select>
            <button
              className="btn-danger"
              title="Send DDC/CI Standby (0xD6 = 0x04)"
              onClick={() => onVcpChange(monitor.id, "power_mode", 0x04)}
            >
              Off
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
