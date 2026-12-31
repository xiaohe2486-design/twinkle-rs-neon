import React, { useState } from "react";
import { api } from "../api";
import type {
  AppConfig,
  HotkeyAction,
  HotkeyBinding,
  MonitorInfo,
  MonitorPreference,
  ThemeMode,
  TimeAdjustmentRule,
} from "../types";

type Tab = "general" | "monitors" | "schedule" | "hotkeys";

interface Props {
  monitors: MonitorInfo[];
  config: AppConfig;
  onConfigChange: (next: AppConfig) => void;
}

export const SettingsPanel: React.FC<Props> = ({
  monitors,
  config,
  onConfigChange,
}) => {
  const [tab, setTab] = useState<Tab>("general");
  const [status, setStatus] = useState<string>("");

  const persist = async (next: AppConfig) => {
    onConfigChange(next);
    try {
      await api.saveConfig(next);
      setStatus("Saved");
      setTimeout(() => setStatus(""), 1500);
    } catch (e) {
      setStatus(`Error: ${String(e)}`);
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
    persist({
      ...config,
      monitors: {
        ...config.monitors,
        [id]: { ...existing, ...patch },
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
          General
        </button>
        <button
          className={`nav-item ${tab === "monitors" ? "active" : ""}`}
          onClick={() => setTab("monitors")}
        >
          Monitors
        </button>
        <button
          className={`nav-item ${tab === "schedule" ? "active" : ""}`}
          onClick={() => setTab("schedule")}
        >
          Time Adjustments
        </button>
        <button
          className={`nav-item ${tab === "hotkeys" ? "active" : ""}`}
          onClick={() => setTab("hotkeys")}
        >
          Hotkeys
        </button>
        {status && (
          <div style={{ marginTop: "auto", fontSize: 11, color: "var(--accent)", padding: 8 }}>
            {status}
          </div>
        )}
      </aside>

      <main className="settings-content">
        {tab === "general" && (
          <>
            <h2>General & Automation</h2>
            <div className="setting-group">
              <div className="setting-row">
                <div>
                  Theme
                  <small>Follow Windows 11 theme or force dark/light mode</small>
                </div>
                <select
                  value={config.theme}
                  onChange={(e) =>
                    persist({ ...config, theme: e.target.value as ThemeMode })
                  }
                >
                  <option value="system">System Default</option>
                  <option value="dark">Dark</option>
                  <option value="light">Light</option>
                </select>
              </div>

              <div className="setting-row">
                <div>
                  Start with Windows
                  <small>Register in HKCU\...\Run for automatic startup</small>
                </div>
                <input
                  type="checkbox"
                  checked={config.autostart}
                  onChange={(e) => persist({ ...config, autostart: e.target.checked })}
                />
              </div>

              <div className="setting-row">
                <div>
                  Taskbar Scroll Wheel Dimming
                  <small>Scroll mouse wheel over the taskbar to adjust brightness</small>
                </div>
                <input
                  type="checkbox"
                  checked={config.taskbar_wheel_enabled}
                  onChange={(e) =>
                    persist({ ...config, taskbar_wheel_enabled: e.target.checked })
                  }
                />
              </div>

              <div className="setting-row">
                <div>
                  Scroll / Step Size (%)
                  <small>Brightness delta per taskbar scroll tick</small>
                </div>
                <input
                  type="number"
                  min={1}
                  max={25}
                  value={config.scroll_step}
                  onChange={(e) =>
                    persist({ ...config, scroll_step: Number(e.target.value) || 5 })
                  }
                  style={{ width: 72 }}
                />
              </div>
            </div>

            <div className="setting-group">
              <div className="setting-row">
                <div>
                  Idle Detection Dimming
                  <small>Automatically lower brightness when AFK and restore on input</small>
                </div>
                <input
                  type="checkbox"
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
                <span>Idle timeout (minutes)</span>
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
                        idle_minutes: Number(e.target.value) || 10,
                      },
                    })
                  }
                  style={{ width: 72 }}
                />
              </div>
              <div className="setting-row">
                <span>Dimmed brightness (%)</span>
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
                        dim_level: Number(e.target.value) || 0,
                      },
                    })
                  }
                  style={{ width: 72 }}
                />
              </div>
            </div>
          </>
        )}

        {tab === "monitors" && (
          <>
            <h2>Monitors</h2>
            {monitors.map((m, idx) => {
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
                    <label style={{ fontSize: 12 }}>
                      <input
                        type="checkbox"
                        checked={pref.hidden}
                        onChange={(e) =>
                          updateMonitorPref(m.id, { hidden: e.target.checked })
                        }
                      />{" "}
                      Hide
                    </label>
                  </div>
                  <div className="setting-row">
                    <span>Custom Name</span>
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
                    <span>Order / Min-Max Remap</span>
                    <div style={{ display: "flex", gap: 6 }}>
                      <input
                        type="number"
                        value={pref.order}
                        title="Sort order"
                        onChange={(e) =>
                          updateMonitorPref(m.id, { order: Number(e.target.value) || 0 })
                        }
                        style={{ width: 58 }}
                      />
                      <input
                        type="number"
                        min={0}
                        max={100}
                        value={pref.min_remap}
                        title="Min brightness %"
                        onChange={(e) =>
                          updateMonitorPref(m.id, { min_remap: Number(e.target.value) || 0 })
                        }
                        style={{ width: 58 }}
                      />
                      <input
                        type="number"
                        min={0}
                        max={100}
                        value={pref.max_remap}
                        title="Max brightness %"
                        onChange={(e) =>
                          updateMonitorPref(m.id, {
                            max_remap: Number(e.target.value) || 100,
                          })
                        }
                        style={{ width: 58 }}
                      />
                    </div>
                  </div>
                </div>
              );
            })}
          </>
        )}

        {tab === "schedule" && (
          <>
            <div className="setting-row" style={{ marginBottom: 12 }}>
              <h2 style={{ margin: 0 }}>Time Adjustments</h2>
              <button className="btn-primary" onClick={addTimeRule}>
                + Add Rule
              </button>
            </div>
            {config.time_adjustments.map((rule, idx) => (
              <div className="setting-group" key={rule.id}>
                <div className="setting-row">
                  <input
                    type="checkbox"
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
                      next[idx] = { ...rule, brightness: Number(e.target.value) || 0 };
                      persist({ ...config, time_adjustments: next });
                    }}
                    style={{ width: 64 }}
                  />
                  <select
                    value={rule.monitor_id ?? ""}
                    onChange={(e) => {
                      const next = [...config.time_adjustments];
                      next[idx] = { ...rule, monitor_id: e.target.value || null };
                      persist({ ...config, time_adjustments: next });
                    }}
                  >
                    <option value="">All Displays</option>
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
                    Delete
                  </button>
                </div>
              </div>
            ))}
          </>
        )}

        {tab === "hotkeys" && (
          <>
            <div className="setting-row" style={{ marginBottom: 12 }}>
              <h2 style={{ margin: 0 }}>Global Hotkeys</h2>
              <button className="btn-primary" onClick={addHotkey}>
                + Add Hotkey
              </button>
            </div>
            {config.hotkeys.map((hk, idx) => (
              <div className="setting-group" key={hk.id}>
                <div className="setting-row">
                  <input
                    type="text"
                    value={hk.accelerator}
                    placeholder="Ctrl+Alt+Up"
                    onChange={(e) => {
                      const next = [...config.hotkeys];
                      next[idx] = { ...hk, accelerator: e.target.value };
                      persist({ ...config, hotkeys: next });
                    }}
                    style={{ width: 130 }}
                  />
                  <select
                    value={hk.action}
                    onChange={(e) => {
                      const next = [...config.hotkeys];
                      next[idx] = { ...hk, action: e.target.value as HotkeyAction };
                      persist({ ...config, hotkeys: next });
                    }}
                  >
                    <option value="increase_brightness">Increase %</option>
                    <option value="decrease_brightness">Decrease %</option>
                    <option value="set_brightness">Set %</option>
                    <option value="switch_input_source">Input VCP</option>
                  </select>
                  <input
                    type="number"
                    value={hk.value}
                    onChange={(e) => {
                      const next = [...config.hotkeys];
                      next[idx] = { ...hk, value: Number(e.target.value) || 0 };
                      persist({ ...config, hotkeys: next });
                    }}
                    style={{ width: 58 }}
                  />
                  <button
                    className="btn-danger"
                    onClick={() =>
                      persist({
                        ...config,
                        hotkeys: config.hotkeys.filter((h) => h.id !== hk.id),
                      })
                    }
                  >
                    Delete
                  </button>
                </div>
              </div>
            ))}
          </>
        )}
      </main>
    </div>
  );
};
