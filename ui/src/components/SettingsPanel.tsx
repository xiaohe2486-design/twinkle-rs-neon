import React, { useState } from "react";
import { api } from "../api";
import { type I18nKey, type Locale, t } from "../i18n";
import type {
  AppConfig,
  HotkeyAction,
  HotkeyBinding,
  LanguageMode,
  MonitorInfo,
  MonitorPreference,
  OsdPosition,
  ThemeMode,
  TimeAdjustmentRule,
  TrayIconStyle,
} from "../types";
import { TrayIconPreview } from "./Icons";

type Tab = "general" | "monitors" | "schedule" | "hotkeys";

interface Props {
  monitors: MonitorInfo[];
  config: AppConfig;
  locale: Locale;
  onConfigChange: (next: AppConfig) => void;
}

const TRAY_STYLES: { value: TrayIconStyle; labelKey: I18nKey }[] = [
  { value: "default", labelKey: "trayDefault" },
  { value: "adaptive_sun", labelKey: "trayAdaptiveSun" },
  { value: "contrast", labelKey: "trayContrast" },
  { value: "moon", labelKey: "trayMoon" },
  { value: "ring", labelKey: "trayRing" },
];

const OSD_POSITIONS: { value: OsdPosition; labelKey: I18nKey }[] = [
  { value: "top_left", labelKey: "osdPosTopLeft" },
  { value: "top_center", labelKey: "osdPosTopCenter" },
  { value: "top_right", labelKey: "osdPosTopRight" },
  { value: "bottom_left", labelKey: "osdPosBottomLeft" },
  { value: "bottom_center", labelKey: "osdPosBottomCenter" },
  { value: "bottom_right", labelKey: "osdPosBottomRight" },
];

const clamp = (n: number, min: number, max: number) =>
  Math.max(min, Math.min(max, Math.round(n)));

export const SettingsPanel: React.FC<Props> = ({
  monitors,
  config,
  locale,
  onConfigChange,
}) => {
  const [tab, setTab] = useState<Tab>("general");
  const [status, setStatus] = useState<string>("");

  const persist = async (next: AppConfig) => {
    onConfigChange(next);
    try {
      await api.saveConfig(next);
      setStatus(t(locale, "statusSaved"));
      window.setTimeout(() => setStatus(""), 1500);
    } catch (e) {
      setStatus(`${t(locale, "statusErrorPrefix")}: ${String(e)}`);
    }
  };

  const updateMonitorPref = (id: string, patch: Partial<MonitorPreference>) => {
    const existing: MonitorPreference = config.monitors[id] ?? {
      custom_name: null,
      hidden: false,
      order: 0,
      min_remap: 0,
      max_remap: 100,
    };
    const merged: MonitorPreference = { ...existing, ...patch };
    const lo = clamp(merged.min_remap, 0, 100);
    const hi = clamp(Math.max(lo, merged.max_remap), 0, 100);
    persist({
      ...config,
      monitors: {
        ...config.monitors,
        [id]: { ...merged, min_remap: lo, max_remap: hi },
      },
    });
  };

  const addTimeRule = () => {
    const nextRule: TimeAdjustmentRule = {
      id: `rule-${Date.now()}`,
      enabled: true,
      time_hhmm: "22:00",
      brightness: 25,
      monitor_id: null,
    };
    persist({
      ...config,
      time_adjustments: [...config.time_adjustments, nextRule],
    });
  };

  const addHotkey = () => {
    const nextKey: HotkeyBinding = {
      id: `hk-${Date.now()}`,
      accelerator: "Ctrl+Alt+Right",
      action: "set_brightness",
      monitor_id: null,
      value: 50,
    };
    persist({
      ...config,
      hotkeys: [...config.hotkeys, nextKey],
    });
  };

  return (
    <div className="settings-shell">
      <aside className="settings-nav">
        <h1>Twinkle RS</h1>
        <button
          className={`nav-item ${tab === "general" ? "active" : ""}`}
          onClick={() => setTab("general")}
        >
          {t(locale, "navGeneral")}
        </button>
        <button
          className={`nav-item ${tab === "monitors" ? "active" : ""}`}
          onClick={() => setTab("monitors")}
        >
          {t(locale, "navMonitors")}
        </button>
        <button
          className={`nav-item ${tab === "schedule" ? "active" : ""}`}
          onClick={() => setTab("schedule")}
        >
          {t(locale, "navSchedule")}
        </button>
        <button
          className={`nav-item ${tab === "hotkeys" ? "active" : ""}`}
          onClick={() => setTab("hotkeys")}
        >
          {t(locale, "navHotkeys")}
        </button>
        {status && <div className="settings-status">{status}</div>}
      </aside>

      <main className="settings-content">
        {tab === "general" && (
          <>
            <h2>{t(locale, "headingGeneral")}</h2>
            <div className="setting-group">
              <div className="setting-row">
                <div>
                  {t(locale, "languageLabel")}
                  <small>{t(locale, "languageDesc")}</small>
                </div>
                <select
                  value={config.language}
                  onChange={(e) =>
                    persist({
                      ...config,
                      language: e.target.value as LanguageMode,
                    })
                  }
                >
                  <option value="system">{t(locale, "langSystem")}</option>
                  <option value="en-US">{t(locale, "langEnUs")}</option>
                  <option value="zh-CN">{t(locale, "langZhCn")}</option>
                </select>
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "themeLabel")}
                  <small>{t(locale, "themeDesc")}</small>
                </div>
                <select
                  value={config.theme}
                  onChange={(e) =>
                    persist({ ...config, theme: e.target.value as ThemeMode })
                  }
                >
                  <option value="system">{t(locale, "themeSystem")}</option>
                  <option value="dark">{t(locale, "themeDark")}</option>
                  <option value="light">{t(locale, "themeLight")}</option>
                </select>
              </div>

              <div className="setting-row setting-row-col">
                <div>
                  {t(locale, "trayIconLabel")}
                  <small>{t(locale, "trayIconDesc")}</small>
                </div>
                <div className="tray-picker">
                  {TRAY_STYLES.map((item) => (
                    <button
                      key={item.value}
                      type="button"
                      className={`tray-option ${
                        config.tray_icon === item.value ? "active" : ""
                      }`}
                      onClick={() =>
                        persist({ ...config, tray_icon: item.value })
                      }
                    >
                      <TrayIconPreview style={item.value} size={20} />
                      <span>{t(locale, item.labelKey)}</span>
                    </button>
                  ))}
                </div>
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "autostartLabel")}
                  <small>{t(locale, "autostartDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.autostart}
                  onChange={(e) =>
                    persist({ ...config, autostart: e.target.checked })
                  }
                />
              </div>
            </div>

            <h3>{t(locale, "headingBehavior")}</h3>
            <div className="setting-group">
              <div className="setting-row">
                <div>
                  {t(locale, "taskbarWheelLabel")}
                  <small>{t(locale, "taskbarWheelDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.taskbar_wheel_enabled}
                  onChange={(e) =>
                    persist({
                      ...config,
                      taskbar_wheel_enabled: e.target.checked,
                    })
                  }
                />
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "scrollStepLabel")}
                  <small>{t(locale, "scrollStepDesc")}</small>
                </div>
                <input
                  type="number"
                  min={1}
                  max={25}
                  value={config.scroll_step}
                  onChange={(e) =>
                    persist({
                      ...config,
                      scroll_step: clamp(Number(e.target.value) || 5, 1, 25),
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "debounceLabel")}
                  <small>{t(locale, "debounceDesc")}</small>
                </div>
                <input
                  type="number"
                  min={10}
                  max={500}
                  value={config.debounce_ms}
                  onChange={(e) =>
                    persist({
                      ...config,
                      debounce_ms: clamp(Number(e.target.value) || 60, 10, 500),
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "sdrPrimaryLabel")}
                  <small>{t(locale, "sdrPrimaryDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.sdr_replaces_primary}
                  onChange={(e) =>
                    persist({
                      ...config,
                      sdr_replaces_primary: e.target.checked,
                    })
                  }
                />
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "gammaFallbackLabel")}
                  <small>{t(locale, "gammaFallbackDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.gamma_fallback_enabled}
                  onChange={(e) =>
                    persist({
                      ...config,
                      gamma_fallback_enabled: e.target.checked,
                    })
                  }
                />
              </div>
            </div>

            <h3>{t(locale, "headingOsd")}</h3>
            <div className="setting-group">
              <div className="setting-row">
                <div>
                  {t(locale, "osdEnabledLabel")}
                  <small>{t(locale, "osdEnabledDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.osd.enabled}
                  onChange={(e) =>
                    persist({
                      ...config,
                      osd: { ...config.osd, enabled: e.target.checked },
                    })
                  }
                />
              </div>

              <div className="setting-row">
                <div>
                  {t(locale, "osdHideFullscreenLabel")}
                  <small>{t(locale, "osdHideFullscreenDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.osd.hide_in_fullscreen}
                  onChange={(e) =>
                    persist({
                      ...config,
                      osd: {
                        ...config.osd,
                        hide_in_fullscreen: e.target.checked,
                      },
                    })
                  }
                />
              </div>

              <div className="setting-row">
                <span>{t(locale, "osdDurationLabel")}</span>
                <input
                  type="number"
                  min={400}
                  max={6000}
                  step={100}
                  value={config.osd.duration_ms}
                  onChange={(e) =>
                    persist({
                      ...config,
                      osd: {
                        ...config.osd,
                        duration_ms: clamp(
                          Number(e.target.value) || 1800,
                          400,
                          6000
                        ),
                      },
                    })
                  }
                  style={{ width: 84 }}
                />
              </div>

              <div className="setting-row">
                <span>{t(locale, "osdPositionLabel")}</span>
                <select
                  value={config.osd.position}
                  onChange={(e) =>
                    persist({
                      ...config,
                      osd: {
                        ...config.osd,
                        position: e.target.value as OsdPosition,
                      },
                    })
                  }
                >
                  {OSD_POSITIONS.map((pos) => (
                    <option key={pos.value} value={pos.value}>
                      {t(locale, pos.labelKey)}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <h3>{t(locale, "headingIdle")}</h3>
            <div className="setting-group">
              <div className="setting-row">
                <div>
                  {t(locale, "idleEnabledLabel")}
                  <small>{t(locale, "idleEnabledDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.idle_dimming.enabled}
                  onChange={(e) =>
                    persist({
                      ...config,
                      idle_dimming: {
                        ...config.idle_dimming,
                        enabled: e.target.checked,
                      },
                    })
                  }
                />
              </div>
              <div className="setting-row">
                <span>{t(locale, "idleMinutesLabel")}</span>
                <input
                  type="number"
                  min={1}
                  max={180}
                  value={config.idle_dimming.idle_minutes}
                  onChange={(e) =>
                    persist({
                      ...config,
                      idle_dimming: {
                        ...config.idle_dimming,
                        idle_minutes: clamp(
                          Number(e.target.value) || 10,
                          1,
                          180
                        ),
                      },
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>
              <div className="setting-row">
                <span>{t(locale, "idleDimLevelLabel")}</span>
                <input
                  type="number"
                  min={0}
                  max={100}
                  value={config.idle_dimming.dim_level}
                  onChange={(e) =>
                    persist({
                      ...config,
                      idle_dimming: {
                        ...config.idle_dimming,
                        dim_level: clamp(Number(e.target.value) || 0, 0, 100),
                      },
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>
            </div>
          </>
        )}

        {tab === "monitors" && (
          <>
            <h2>{t(locale, "headingMonitors")}</h2>
            {monitors.length === 0 ? (
              <div className="empty-state">{t(locale, "monitorsEmpty")}</div>
            ) : (
              monitors.map((m, idx) => {
                const pref = config.monitors[m.id] ?? {
                  custom_name: null,
                  hidden: false,
                  order: idx,
                  min_remap: 0,
                  max_remap: 100,
                };
                return (
                  <div className="setting-group" key={m.id}>
                    <div className="setting-row">
                      <div>
                        <strong>{m.name}</strong>
                        <small>{m.id}</small>
                      </div>
                      <label className="setting-inline-label">
                        <input
                          type="checkbox"
                          className="fluent-toggle"
                          checked={pref.hidden}
                          onChange={(e) =>
                            updateMonitorPref(m.id, { hidden: e.target.checked })
                          }
                        />
                        {t(locale, "hideMonitor")}
                      </label>
                    </div>
                    <div className="setting-row">
                      <span>{t(locale, "customName")}</span>
                      <input
                        type="text"
                        placeholder={m.name}
                        value={pref.custom_name ?? ""}
                        onChange={(e) =>
                          updateMonitorPref(m.id, {
                            custom_name: e.target.value.trim() || null,
                          })
                        }
                        style={{ width: 220 }}
                      />
                    </div>
                    <div className="setting-row">
                      <div>
                        <span>
                          {t(locale, "orderLabel")} / {t(locale, "minRemapLabel")} /{" "}
                          {t(locale, "maxRemapLabel")}
                        </span>
                        <small>{t(locale, "remapHint")}</small>
                      </div>
                      <div style={{ display: "flex", gap: 6 }}>
                        <input
                          type="number"
                          value={pref.order}
                          title={t(locale, "orderLabel")}
                          onChange={(e) =>
                            updateMonitorPref(m.id, {
                              order: Number(e.target.value) || 0,
                            })
                          }
                          style={{ width: 58 }}
                        />
                        <input
                          type="number"
                          min={0}
                          max={100}
                          value={pref.min_remap}
                          title={t(locale, "minRemapLabel")}
                          onChange={(e) => {
                            const nextMin = clamp(
                              Number(e.target.value) || 0,
                              0,
                              100
                            );
                            updateMonitorPref(m.id, {
                              min_remap: nextMin,
                              max_remap: Math.max(nextMin, pref.max_remap),
                            });
                          }}
                          style={{ width: 58 }}
                        />
                        <input
                          type="number"
                          min={0}
                          max={100}
                          value={pref.max_remap}
                          title={t(locale, "maxRemapLabel")}
                          onChange={(e) => {
                            const nextMax = clamp(
                              Number(e.target.value) || 100,
                              0,
                              100
                            );
                            updateMonitorPref(m.id, {
                              min_remap: Math.min(pref.min_remap, nextMax),
                              max_remap: nextMax,
                            });
                          }}
                          style={{ width: 58 }}
                        />
                      </div>
                    </div>
                  </div>
                );
              })
            )}
          </>
        )}

        {tab === "schedule" && (
          <>
            <div className="setting-row" style={{ marginBottom: 12 }}>
              <h2 style={{ margin: 0 }}>{t(locale, "headingSchedule")}</h2>
              <button className="btn-primary" onClick={addTimeRule}>
                {t(locale, "addRule")}
              </button>
            </div>
            {config.time_adjustments.map((rule, idx) => (
              <div className="setting-group" key={rule.id}>
                <div className="setting-row">
                  <input
                    type="checkbox"
                    className="fluent-toggle"
                    checked={rule.enabled}
                    onChange={(e) => {
                      const next = [...config.time_adjustments];
                      next[idx] = { ...rule, enabled: e.target.checked };
                      persist({ ...config, time_adjustments: next });
                    }}
                  />
                  <input
                    type="time"
                    value={rule.time_hhmm}
                    onChange={(e) => {
                      const next = [...config.time_adjustments];
                      next[idx] = { ...rule, time_hhmm: e.target.value };
                      persist({ ...config, time_adjustments: next });
                    }}
                  />
                  <input
                    type="number"
                    min={0}
                    max={100}
                    value={rule.brightness}
                    onChange={(e) => {
                      const next = [...config.time_adjustments];
                      next[idx] = {
                        ...rule,
                        brightness: clamp(Number(e.target.value) || 0, 0, 100),
                      };
                      persist({ ...config, time_adjustments: next });
                    }}
                    style={{ width: 64 }}
                  />
                  <select
                    value={rule.monitor_id ?? ""}
                    onChange={(e) => {
                      const next = [...config.time_adjustments];
                      next[idx] = {
                        ...rule,
                        monitor_id: e.target.value || null,
                      };
                      persist({ ...config, time_adjustments: next });
                    }}
                  >
                    <option value="">{t(locale, "allDisplays")}</option>
                    {monitors.map((m) => (
                      <option key={m.id} value={m.id}>
                        {config.monitors[m.id]?.custom_name || m.name}
                      </option>
                    ))}
                  </select>
                  <button
                    className="btn-danger"
                    onClick={() =>
                      persist({
                        ...config,
                        time_adjustments: config.time_adjustments.filter(
                          (r) => r.id !== rule.id
                        ),
                      })
                    }
                  >
                    {t(locale, "delete")}
                  </button>
                </div>
              </div>
            ))}
          </>
        )}

        {tab === "hotkeys" && (
          <>
            <div className="setting-row" style={{ marginBottom: 12 }}>
              <h2 style={{ margin: 0 }}>{t(locale, "headingHotkeys")}</h2>
              <button className="btn-primary" onClick={addHotkey}>
                {t(locale, "addHotkey")}
              </button>
            </div>
            {config.hotkeys.map((hk, idx) => {
              const needsValue =
                hk.action !== "toggle_link_all" && hk.action !== "power_off";
              return (
                <div className="setting-group" key={hk.id}>
                  <div className="setting-row setting-row-wrap">
                    <input
                      type="text"
                      value={hk.accelerator}
                      placeholder={t(locale, "hotkeyPlaceholder")}
                      onChange={(e) => {
                        const next = [...config.hotkeys];
                        next[idx] = { ...hk, accelerator: e.target.value };
                        persist({ ...config, hotkeys: next });
                      }}
                      style={{ width: 132 }}
                    />
                    <select
                      value={hk.action}
                      onChange={(e) => {
                        const next = [...config.hotkeys];
                        next[idx] = {
                          ...hk,
                          action: e.target.value as HotkeyAction,
                        };
                        persist({ ...config, hotkeys: next });
                      }}
                    >
                      <option value="increase_brightness">
                        {t(locale, "actionIncrease")}
                      </option>
                      <option value="decrease_brightness">
                        {t(locale, "actionDecrease")}
                      </option>
                      <option value="set_brightness">
                        {t(locale, "actionSet")}
                      </option>
                      <option value="switch_input_source">
                        {t(locale, "actionInput")}
                      </option>
                      <option value="toggle_link_all">
                        {t(locale, "actionToggleLink")}
                      </option>
                      <option value="power_off">
                        {t(locale, "actionPowerOff")}
                      </option>
                    </select>
                    <select
                      value={hk.monitor_id ?? ""}
                      title={t(locale, "targetLabel")}
                      onChange={(e) => {
                        const next = [...config.hotkeys];
                        next[idx] = {
                          ...hk,
                          monitor_id: e.target.value || null,
                        };
                        persist({ ...config, hotkeys: next });
                      }}
                    >
                      <option value="">{t(locale, "allDisplays")}</option>
                      {monitors.map((m) => (
                        <option key={m.id} value={m.id}>
                          {config.monitors[m.id]?.custom_name || m.name}
                        </option>
                      ))}
                    </select>
                    {needsValue && (
                      <input
                        type="number"
                        value={hk.value}
                        title={t(locale, "valueLabel")}
                        onChange={(e) => {
                          const next = [...config.hotkeys];
                          next[idx] = {
                            ...hk,
                            value: Number(e.target.value) || 0,
                          };
                          persist({ ...config, hotkeys: next });
                        }}
                        style={{ width: 60 }}
                      />
                    )}
                    <button
                      className="btn-danger"
                      onClick={() =>
                        persist({
                          ...config,
                          hotkeys: config.hotkeys.filter((h) => h.id !== hk.id),
                        })
                      }
                    >
                      {t(locale, "delete")}
                    </button>
                  </div>
                </div>
              );
            })}
          </>
        )}
      </main>
    </div>
  );
};
