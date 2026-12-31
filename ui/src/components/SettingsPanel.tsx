import React, { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import { type I18nKey, type Locale, t } from "../i18n";
import type {
  AppConfig,
  AppProfileRule,
  CurvePoint,
  CustomVcpCode,
  DiagnosticsInfo,
  HotkeyAction,
  HotkeyBinding,
  LanguageMode,
  MonitorInfo,
  MonitorPreference,
  OsdPosition,
  ScheduleTrigger,
  SolarPreview,
  ThemeMode,
  TimeAdjustmentRule,
  TrayIconStyle,
} from "../types";
import { CurveEditor } from "./CurveEditor";
import { HotkeyRecorder } from "./HotkeyRecorder";
import { TrayIconPreview } from "./Icons";

type Tab = "general" | "monitors" | "ddc" | "schedule" | "apps" | "hotkeys" | "diagnostics";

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

const CITY_PRESETS: { label: string; lat: number; lon: number }[] = [
  { label: "Tokyo", lat: 35.6762, lon: 139.6503 },
  { label: "Beijing", lat: 39.9042, lon: 116.4074 },
  { label: "Shanghai", lat: 31.2304, lon: 121.4737 },
  { label: "London", lat: 51.5074, lon: -0.1278 },
  { label: "New York", lat: 40.7128, lon: -74.006 },
];

const clamp = (n: number, min: number, max: number) =>
  Math.max(min, Math.min(max, Math.round(n)));

const defaultPref = (order = 0): MonitorPreference => ({
  custom_name: null,
  hidden: false,
  order,
  min_remap: 0,
  max_remap: 100,
  calibration_curve: [],
  sdr_replaces_primary: null,
  gamma_fallback: null,
});

const parseByte = (raw: string): number => {
  const s = raw.trim().toLowerCase();
  if (s.startsWith("0x")) {
    const n = parseInt(s.slice(2), 16);
    return Number.isFinite(n) ? clamp(n, 0, 255) : 0x10;
  }
  const n = parseInt(s, 16);
  return Number.isFinite(n) ? clamp(n, 0, 255) : 0x10;
};

const formatHex = (code: number) =>
  `0x${clamp(code, 0, 255).toString(16).toUpperCase().padStart(2, "0")}`;

const triStateValue = (v: boolean | null): string =>
  v === null ? "inherit" : v ? "on" : "off";

const parseTriState = (s: string): boolean | null =>
  s === "on" ? true : s === "off" ? false : null;

export const SettingsPanel: React.FC<Props> = ({
  monitors,
  config,
  locale,
  onConfigChange,
}) => {
  const [tab, setTab] = useState<Tab>("general");
  const [status, setStatus] = useState<string>("");

  // Local draft state for monitor custom names so spaces are never stripped while typing.
  const [nameDrafts, setNameDrafts] = useState<Record<string, string>>({});
  const [openCurves, setOpenCurves] = useState<Record<string, boolean>>({});

  // DDC live tester state
  const [testMonitorId, setTestMonitorId] = useState<string>("");
  const [testVcpHex, setTestVcpHex] = useState<string>("0x10");
  const [testVcpVal, setTestVcpVal] = useState<string>("50");
  const [testResult, setTestResult] = useState<string>("");

  // Solar preview state
  const [solarPreview, setSolarPreview] = useState<SolarPreview | null>(null);

  // App profiles state
  const [runningApps, setRunningApps] = useState<string[]>([]);
  const [procDrafts, setProcDrafts] = useState<Record<string, string>>({});

  // Diagnostics & logs state
  const [diag, setDiag] = useState<DiagnosticsInfo | null>(null);
  const [logText, setLogText] = useState<string>("");
  const [copiedLog, setCopiedLog] = useState(false);
  const [capsMap, setCapsMap] = useState<Record<string, string>>({});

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

  const sortedMonitors = useMemo(() => {
    return [...monitors].sort((a, b) => {
      const oa = config.monitors[a.id]?.order ?? 0;
      const ob = config.monitors[b.id]?.order ?? 0;
      return oa - ob;
    });
  }, [monitors, config.monitors]);

  useEffect(() => {
    if (!testMonitorId && sortedMonitors.length > 0) {
      const ddc = sortedMonitors.find((m) => m.backend === "ddc_ci");
      setTestMonitorId((ddc ?? sortedMonitors[0]).id);
    }
  }, [sortedMonitors, testMonitorId]);

  useEffect(() => {
    if (tab !== "schedule") return;
    api
      .getSolarPreview(
        config.solar_location.latitude,
        config.solar_location.longitude
      )
      .then(setSolarPreview)
      .catch(() => setSolarPreview(null));
  }, [tab, config.solar_location.latitude, config.solar_location.longitude]);

  const refreshDiagnostics = () => {
    api.getDiagnostics().then(setDiag).catch(() => {});
    api.readLogTail(200).then(setLogText).catch(() => {});
  };

  useEffect(() => {
    if (tab === "diagnostics") {
      refreshDiagnostics();
    }
  }, [tab]);

  const updateMonitorPref = (id: string, patch: Partial<MonitorPreference>) => {
    const existing = config.monitors[id] ?? defaultPref(0);
    const merged: MonitorPreference = { ...existing, ...patch };
    const lo = clamp(merged.min_remap, 0, 100);
    const hi = clamp(Math.max(lo, merged.max_remap), 0, 100);
    let nextCurve = merged.calibration_curve;
    if (
      (patch.min_remap !== undefined || patch.max_remap !== undefined) &&
      patch.calibration_curve === undefined &&
      nextCurve.length > 0
    ) {
      let prevHw = lo;
      nextCurve = nextCurve.map((pt, idx) => {
        if (idx === 0 || pt.logical === 0) {
          prevHw = lo;
          return { ...pt, hardware: lo };
        }
        if (idx === nextCurve.length - 1 || pt.logical === 100) {
          prevHw = hi;
          return { ...pt, hardware: hi };
        }
        const hw = clamp(pt.hardware, prevHw, hi);
        prevHw = hw;
        return { ...pt, hardware: hw };
      });
    }
    persist({
      ...config,
      monitors: {
        ...config.monitors,
        [id]: { ...merged, min_remap: lo, max_remap: hi, calibration_curve: nextCurve },
      },
    });
  };

  const commitMonitorName = (id: string) => {
    if (!(id in nameDrafts)) return;
    const raw = nameDrafts[id];
    const trimmed = raw.trim() || null;
    const current = config.monitors[id]?.custom_name ?? null;
    setNameDrafts((prev) => {
      const next = { ...prev };
      delete next[id];
      return next;
    });
    if (trimmed !== current) {
      updateMonitorPref(id, { custom_name: trimmed });
    }
  };

  const moveMonitor = (index: number, dir: -1 | 1) => {
    const target = index + dir;
    if (target < 0 || target >= sortedMonitors.length) return;
    const reordered = [...sortedMonitors];
    const [item] = reordered.splice(index, 1);
    reordered.splice(target, 0, item);
    const nextMonitors = { ...config.monitors };
    reordered.forEach((m, i) => {
      const existing = nextMonitors[m.id] ?? defaultPref(i);
      nextMonitors[m.id] = { ...existing, order: i };
    });
    persist({ ...config, monitors: nextMonitors });
  };

  const addCustomVcp = () => {
    const next: CustomVcpCode = {
      id: `vcp-${Date.now()}`,
      name: "Sharpness",
      code: 0x87,
      min_value: 0,
      max_value: 100,
      monitor_id: null,
    };
    persist({
      ...config,
      custom_vcp_codes: [...config.custom_vcp_codes, next],
    });
  };

  const addTimeRule = () => {
    const nextRule: TimeAdjustmentRule = {
      id: `rule-${Date.now()}`,
      enabled: true,
      trigger: "fixed_time",
      time_hhmm: "22:00",
      solar_offset_minutes: 0,
      brightness: 25,
      transition_secs: 60,
      monitor_id: null,
    };
    persist({
      ...config,
      time_adjustments: [...config.time_adjustments, nextRule],
    });
  };

  const refreshRunningApps = () => {
    api.listRunningApps().then(setRunningApps).catch(() => setRunningApps([]));
  };

  useEffect(() => {
    if (tab === "apps") {
      refreshRunningApps();
    }
  }, [tab]);

  const addAppProfile = (presetName = "") => {
    const nextRule: AppProfileRule = {
      id: `app-${Date.now()}`,
      enabled: true,
      process_name: presetName,
      brightness: 50,
      monitor_id: null,
    };
    persist({
      ...config,
      app_profiles: [...config.app_profiles, nextRule],
    });
  };

  const commitAppProcess = (idx: number, rule: AppProfileRule) => {
    if (!(rule.id in procDrafts)) return;
    const raw = procDrafts[rule.id];
    const nextName = raw.trim();
    setProcDrafts((prev) => {
      const copy = { ...prev };
      delete copy[rule.id];
      return copy;
    });
    if (nextName !== rule.process_name) {
      const next = [...config.app_profiles];
      next[idx] = { ...rule, process_name: nextName };
      persist({ ...config, app_profiles: next });
    }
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

  const handleCopyLog = async () => {
    try {
      await navigator.clipboard.writeText(logText);
      setCopiedLog(true);
      window.setTimeout(() => setCopiedLog(false), 1400);
    } catch {
      // Clipboard may be restricted in headless contexts.
    }
  };

  const handleClearLog = async () => {
    try {
      await api.clearLog();
      setLogText("");
    } catch (e) {
      setStatus(`${t(locale, "statusErrorPrefix")}: ${String(e)}`);
    }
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
          className={`nav-item ${tab === "ddc" ? "active" : ""}`}
          onClick={() => setTab("ddc")}
        >
          {t(locale, "navDdc")}
        </button>
        <button
          className={`nav-item ${tab === "schedule" ? "active" : ""}`}
          onClick={() => setTab("schedule")}
        >
          {t(locale, "navSchedule")}
        </button>
        <button
          className={`nav-item ${tab === "apps" ? "active" : ""}`}
          onClick={() => setTab("apps")}
        >
          {t(locale, "navApps")}
        </button>
        <button
          className={`nav-item ${tab === "hotkeys" ? "active" : ""}`}
          onClick={() => setTab("hotkeys")}
        >
          {t(locale, "navHotkeys")}
        </button>
        <button
          className={`nav-item ${tab === "diagnostics" ? "active" : ""}`}
          onClick={() => setTab("diagnostics")}
        >
          {t(locale, "navDiagnostics")}
        </button>
        {status && <div className="settings-status">{status}</div>}
      </aside>

      <main className="settings-content">
        {config.safe_mode && (
          <div className="warning-banner">{t(locale, "safeModeBanner")}</div>
        )}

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
            <div className="setting-group">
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

            {sortedMonitors.length === 0 ? (
              <div className="empty-state">{t(locale, "monitorsEmpty")}</div>
            ) : (
              sortedMonitors.map((m, idx) => {
                const pref = config.monitors[m.id] ?? defaultPref(idx);
                const draftVal =
                  m.id in nameDrafts ? nameDrafts[m.id] : pref.custom_name ?? "";
                const curveOpen = Boolean(openCurves[m.id]);
                return (
                  <div className="setting-group" key={m.id}>
                    <div className="setting-row">
                      <div>
                        <strong>{pref.custom_name || m.name}</strong>
                        <small>
                          {m.id} · {m.backend}
                        </small>
                      </div>
                      <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                        <button
                          type="button"
                          className="btn-chip"
                          disabled={idx === 0}
                          title={t(locale, "moveUp")}
                          onClick={() => moveMonitor(idx, -1)}
                        >
                          ↑
                        </button>
                        <button
                          type="button"
                          className="btn-chip"
                          disabled={idx === sortedMonitors.length - 1}
                          title={t(locale, "moveDown")}
                          onClick={() => moveMonitor(idx, 1)}
                        >
                          ↓
                        </button>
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
                    </div>

                    <div className="setting-row">
                      <span>{t(locale, "customName")}</span>
                      <input
                        type="text"
                        placeholder={m.name}
                        value={draftVal}
                        onChange={(e) =>
                          setNameDrafts((prev) => ({
                            ...prev,
                            [m.id]: e.target.value,
                          }))
                        }
                        onBlur={() => commitMonitorName(m.id)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            commitMonitorName(m.id);
                          }
                        }}
                        style={{ width: 220 }}
                      />
                    </div>

                    <div className="setting-row setting-row-wrap">
                      <label className="setting-inline-label">
                        <span>{t(locale, "sdrOverrideLabel")}</span>
                        <select
                          value={triStateValue(pref.sdr_replaces_primary)}
                          onChange={(e) =>
                            updateMonitorPref(m.id, {
                              sdr_replaces_primary: parseTriState(e.target.value),
                            })
                          }
                        >
                          <option value="inherit">{t(locale, "inheritGlobal")}</option>
                          <option value="on">{t(locale, "overrideOn")}</option>
                          <option value="off">{t(locale, "overrideOff")}</option>
                        </select>
                      </label>
                      <label className="setting-inline-label">
                        <span>{t(locale, "gammaOverrideLabel")}</span>
                        <select
                          value={triStateValue(pref.gamma_fallback)}
                          onChange={(e) =>
                            updateMonitorPref(m.id, {
                              gamma_fallback: parseTriState(e.target.value),
                            })
                          }
                        >
                          <option value="inherit">{t(locale, "inheritGlobal")}</option>
                          <option value="on">{t(locale, "overrideOn")}</option>
                          <option value="off">{t(locale, "overrideOff")}</option>
                        </select>
                      </label>
                    </div>

                    <div className="setting-row">
                      <div>
                        <span>
                          {t(locale, "orderLabel")} / {t(locale, "minRemapLabel")} /{" "}
                          {t(locale, "maxRemapLabel")}
                        </span>
                        <small>{t(locale, "remapHint")}</small>
                      </div>
                      <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                        <input
                          type="number"
                          value={pref.order}
                          title={t(locale, "orderLabel")}
                          onChange={(e) =>
                            updateMonitorPref(m.id, {
                              order: Number(e.target.value) || 0,
                            })
                          }
                          style={{ width: 54 }}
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
                          style={{ width: 54 }}
                        />
                        <input
                          type="number"
                          min={0}
                          max={100}
                          value={pref.max_remap}
                          title={t(locale, "maxRemapLabel")}
                          onChange={(e) => {
                            const raw = Number(e.target.value);
                            const nextMax = clamp(
                              e.target.value === "" || !Number.isFinite(raw) ? 100 : raw,
                              0,
                              100
                            );
                            updateMonitorPref(m.id, {
                              min_remap: Math.min(pref.min_remap, nextMax),
                              max_remap: nextMax,
                            });
                          }}
                          style={{ width: 54 }}
                        />
                        <button
                          type="button"
                          className="btn-chip"
                          onClick={() =>
                            setOpenCurves((prev) => ({
                              ...prev,
                              [m.id]: !prev[m.id],
                            }))
                          }
                        >
                          {t(locale, "curveToggle")}
                        </button>
                      </div>
                    </div>

                    {curveOpen && (
                      <CurveEditor
                        minRemap={pref.min_remap}
                        maxRemap={pref.max_remap}
                        curve={pref.calibration_curve}
                        locale={locale}
                        onCommit={(lo, hi, nextCurve: CurvePoint[]) =>
                          updateMonitorPref(m.id, {
                            min_remap: lo,
                            max_remap: hi,
                            calibration_curve: nextCurve,
                          })
                        }
                      />
                    )}
                  </div>
                );
              })
            )}
          </>
        )}

        {tab === "ddc" && (
          <>
            <h2>{t(locale, "headingDdc")}</h2>
            <div className="setting-group">
              <div className="setting-row">
                <div>
                  {t(locale, "safeModeLabel")}
                  <small>{t(locale, "safeModeDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.safe_mode}
                  onChange={(e) =>
                    persist({ ...config, safe_mode: e.target.checked })
                  }
                />
              </div>
              <div className="setting-row">
                <div>
                  {t(locale, "debounceLabel")}
                  <small>{t(locale, "debounceDesc")}</small>
                </div>
                <input
                  type="number"
                  min={25}
                  max={250}
                  value={config.debounce_ms}
                  onChange={(e) =>
                    persist({
                      ...config,
                      debounce_ms: clamp(Number(e.target.value) || 60, 25, 250),
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>
              <div className="setting-row">
                <div>
                  {t(locale, "ddcRetriesLabel")}
                  <small>{t(locale, "ddcRetriesDesc")}</small>
                </div>
                <input
                  type="number"
                  min={1}
                  max={6}
                  value={config.ddc_retries}
                  onChange={(e) =>
                    persist({
                      ...config,
                      ddc_retries: clamp(Number(e.target.value) || 3, 1, 6),
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>
              <div className="setting-row">
                <div>
                  {t(locale, "ddcRetryDelayLabel")}
                  <small>{t(locale, "ddcRetryDelayDesc")}</small>
                </div>
                <input
                  type="number"
                  min={15}
                  max={200}
                  value={config.ddc_retry_delay_ms}
                  onChange={(e) =>
                    persist({
                      ...config,
                      ddc_retry_delay_ms: clamp(
                        Number(e.target.value) || 45,
                        15,
                        200
                      ),
                    })
                  }
                  style={{ width: 76 }}
                />
              </div>
            </div>

            <div className="setting-row" style={{ marginTop: 14, marginBottom: 8 }}>
              <h3 style={{ margin: 0 }}>{t(locale, "headingCustomVcp")}</h3>
              <button className="btn-primary" onClick={addCustomVcp}>
                {t(locale, "addCustomVcp")}
              </button>
            </div>
            {config.custom_vcp_codes.map((cv, idx) => (
              <div className="setting-group" key={cv.id}>
                <div className="setting-row setting-row-wrap">
                  <input
                    type="text"
                    value={cv.name}
                    placeholder={t(locale, "vcpNamePlaceholder")}
                    onChange={(e) => {
                      const next = [...config.custom_vcp_codes];
                      next[idx] = { ...cv, name: e.target.value };
                      persist({ ...config, custom_vcp_codes: next });
                    }}
                    style={{ width: 120 }}
                  />
                  <input
                    type="text"
                    defaultValue={formatHex(cv.code)}
                    title={t(locale, "vcpCodeLabel")}
                    onBlur={(e) => {
                      const next = [...config.custom_vcp_codes];
                      next[idx] = { ...cv, code: parseByte(e.target.value) };
                      persist({ ...config, custom_vcp_codes: next });
                    }}
                    style={{ width: 64 }}
                  />
                  <input
                    type="number"
                    value={cv.min_value}
                    title={t(locale, "vcpMinLabel")}
                    onChange={(e) => {
                      const next = [...config.custom_vcp_codes];
                      next[idx] = {
                        ...cv,
                        min_value: Math.max(0, Number(e.target.value) || 0),
                      };
                      persist({ ...config, custom_vcp_codes: next });
                    }}
                    style={{ width: 58 }}
                  />
                  <input
                    type="number"
                    value={cv.max_value}
                    title={t(locale, "vcpMaxLabel")}
                    onChange={(e) => {
                      const next = [...config.custom_vcp_codes];
                      next[idx] = {
                        ...cv,
                        max_value: Math.max(1, Number(e.target.value) || 100),
                      };
                      persist({ ...config, custom_vcp_codes: next });
                    }}
                    style={{ width: 62 }}
                  />
                  <select
                    value={cv.monitor_id ?? ""}
                    onChange={(e) => {
                      const next = [...config.custom_vcp_codes];
                      next[idx] = {
                        ...cv,
                        monitor_id: e.target.value || null,
                      };
                      persist({ ...config, custom_vcp_codes: next });
                    }}
                  >
                    <option value="">{t(locale, "allDisplays")}</option>
                    {sortedMonitors.map((m) => (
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
                        custom_vcp_codes: config.custom_vcp_codes.filter(
                          (item) => item.id !== cv.id
                        ),
                      })
                    }
                  >
                    {t(locale, "delete")}
                  </button>
                </div>
              </div>
            ))}

            <h3>{t(locale, "headingVcpTester")}</h3>
            <div className="setting-group">
              <div className="setting-row setting-row-wrap">
                <select
                  value={testMonitorId}
                  onChange={(e) => setTestMonitorId(e.target.value)}
                >
                  {sortedMonitors.map((m) => (
                    <option key={m.id} value={m.id}>
                      {config.monitors[m.id]?.custom_name || m.name}
                    </option>
                  ))}
                </select>
                <input
                  type="text"
                  value={testVcpHex}
                  onChange={(e) => setTestVcpHex(e.target.value)}
                  style={{ width: 66 }}
                  title={t(locale, "vcpCodeLabel")}
                />
                <input
                  type="number"
                  value={testVcpVal}
                  onChange={(e) => setTestVcpVal(e.target.value)}
                  placeholder={t(locale, "vcpValuePlaceholder")}
                  style={{ width: 66 }}
                />
                <button
                  className="btn-chip"
                  disabled={!testMonitorId}
                  onClick={async () => {
                    try {
                      const res = await api.readVcpRaw(
                        testMonitorId,
                        parseByte(testVcpHex)
                      );
                      setTestResult(
                        `${formatHex(parseByte(testVcpHex))}: current=${res.current}, max=${res.max}`
                      );
                      setTestVcpVal(String(res.current));
                    } catch (e) {
                      setTestResult(String(e));
                    }
                  }}
                >
                  {t(locale, "vcpRead")}
                </button>
                <button
                  className="btn-primary"
                  disabled={!testMonitorId}
                  onClick={async () => {
                    try {
                      const code = parseByte(testVcpHex);
                      const val = Math.max(0, Number(testVcpVal) || 0);
                      await api.setVcpRaw(testMonitorId, code, val);
                      setTestResult(`OK: ${formatHex(code)} = ${val}`);
                    } catch (e) {
                      setTestResult(String(e));
                    }
                  }}
                >
                  {t(locale, "vcpWrite")}
                </button>
              </div>
              {testResult && <div className="diag-path">{testResult}</div>}
            </div>
          </>
        )}

        {tab === "schedule" && (
          <>
            <h2>{t(locale, "headingSolar")}</h2>
            <div className="setting-group">
              <div className="setting-row setting-row-wrap">
                <label className="setting-inline-label">
                  <span>{t(locale, "latitudeLabel")}</span>
                  <input
                    type="number"
                    step="0.01"
                    value={config.solar_location.latitude}
                    onChange={(e) =>
                      persist({
                        ...config,
                        solar_location: {
                          ...config.solar_location,
                          latitude: Number(e.target.value) || 0,
                        },
                      })
                    }
                    style={{ width: 92 }}
                  />
                </label>
                <label className="setting-inline-label">
                  <span>{t(locale, "longitudeLabel")}</span>
                  <input
                    type="number"
                    step="0.01"
                    value={config.solar_location.longitude}
                    onChange={(e) =>
                      persist({
                        ...config,
                        solar_location: {
                          ...config.solar_location,
                          longitude: Number(e.target.value) || 0,
                        },
                      })
                    }
                    style={{ width: 92 }}
                  />
                </label>
                <span className="solar-preview-pill">
                  {t(locale, "solarTodayLabel")}:{" "}
                  {solarPreview
                    ? `☀ ${solarPreview.sunrise_hhmm} / ☾ ${solarPreview.sunset_hhmm}`
                    : t(locale, "solarUnavailable")}
                </span>
              </div>
              <div className="curve-presets">
                {CITY_PRESETS.map((city) => (
                  <button
                    key={city.label}
                    type="button"
                    className="btn-chip"
                    onClick={() =>
                      persist({
                        ...config,
                        solar_location: {
                          latitude: city.lat,
                          longitude: city.lon,
                        },
                      })
                    }
                  >
                    {city.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="setting-row" style={{ marginTop: 14, marginBottom: 10 }}>
              <h2 style={{ margin: 0 }}>{t(locale, "headingSchedule")}</h2>
              <button className="btn-primary" onClick={addTimeRule}>
                {t(locale, "addRule")}
              </button>
            </div>
            {config.time_adjustments.map((rule, idx) => (
              <div className="setting-group" key={rule.id}>
                <div className="setting-row setting-row-wrap">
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
                  <select
                    value={rule.trigger}
                    onChange={(e) => {
                      const next = [...config.time_adjustments];
                      next[idx] = {
                        ...rule,
                        trigger: e.target.value as ScheduleTrigger,
                      };
                      persist({ ...config, time_adjustments: next });
                    }}
                  >
                    <option value="fixed_time">{t(locale, "triggerFixed")}</option>
                    <option value="sunrise">{t(locale, "triggerSunrise")}</option>
                    <option value="sunset">{t(locale, "triggerSunset")}</option>
                  </select>
                  {rule.trigger === "fixed_time" ? (
                    <input
                      type="time"
                      value={rule.time_hhmm}
                      onChange={(e) => {
                        const next = [...config.time_adjustments];
                        next[idx] = { ...rule, time_hhmm: e.target.value };
                        persist({ ...config, time_adjustments: next });
                      }}
                    />
                  ) : (
                    <label className="setting-inline-label">
                      <span>{t(locale, "offsetMinLabel")}</span>
                      <input
                        type="number"
                        min={-180}
                        max={180}
                        value={rule.solar_offset_minutes}
                        onChange={(e) => {
                          const next = [...config.time_adjustments];
                          next[idx] = {
                            ...rule,
                            solar_offset_minutes: clamp(
                              Number(e.target.value) || 0,
                              -180,
                              180
                            ),
                          };
                          persist({ ...config, time_adjustments: next });
                        }}
                        style={{ width: 64 }}
                      />
                    </label>
                  )}
                  <label className="setting-inline-label">
                    <span>%</span>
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
                      style={{ width: 58 }}
                    />
                  </label>
                  <label className="setting-inline-label">
                    <span>{t(locale, "fadeSecLabel")}</span>
                    <input
                      type="number"
                      min={0}
                      max={600}
                      value={rule.transition_secs}
                      onChange={(e) => {
                        const next = [...config.time_adjustments];
                        next[idx] = {
                          ...rule,
                          transition_secs: clamp(
                            Number(e.target.value) || 0,
                            0,
                            600
                          ),
                        };
                        persist({ ...config, time_adjustments: next });
                      }}
                      style={{ width: 62 }}
                    />
                  </label>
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
                    {sortedMonitors.map((m) => (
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

        {tab === "apps" && (
          <>
            <div className="setting-row" style={{ marginBottom: 12 }}>
              <div>
                <h2 style={{ margin: 0 }}>{t(locale, "headingApps")}</h2>
                <small>{t(locale, "appsHookNote")}</small>
              </div>
              <button className="btn-primary" onClick={() => addAppProfile("")}>
                {t(locale, "addAppProfile")}
              </button>
            </div>

            <div className="setting-group">
              <div className="setting-row">
                <div>
                  {t(locale, "appsRestoreLabel")}
                  <small>{t(locale, "appsRestoreDesc")}</small>
                </div>
                <input
                  type="checkbox"
                  className="fluent-toggle"
                  checked={config.app_profiles_restore_previous}
                  onChange={(e) =>
                    persist({
                      ...config,
                      app_profiles_restore_previous: e.target.checked,
                    })
                  }
                />
              </div>
              <div className="setting-row setting-row-wrap">
                <select
                  defaultValue=""
                  onChange={(e) => {
                    const picked = e.target.value;
                    if (picked) {
                      addAppProfile(picked);
                      e.target.value = "";
                    }
                  }}
                >
                  <option value="">{t(locale, "appsPickRunning")}</option>
                  {runningApps.map((appName) => (
                    <option key={appName} value={appName}>
                      {appName}
                    </option>
                  ))}
                </select>
                <button className="btn-chip" onClick={refreshRunningApps}>
                  {t(locale, "appsRefreshRunning")}
                </button>
              </div>
            </div>

            {config.app_profiles.length === 0 ? (
              <div className="empty-state">{t(locale, "appsEmpty")}</div>
            ) : (
              config.app_profiles.map((rule, idx) => {
                const draftVal =
                  rule.id in procDrafts ? procDrafts[rule.id] : rule.process_name;
                return (
                  <div className="setting-group" key={rule.id}>
                    <div className="setting-row setting-row-wrap">
                      <input
                        type="checkbox"
                        className="fluent-toggle"
                        checked={rule.enabled}
                        onChange={(e) => {
                          const next = [...config.app_profiles];
                          next[idx] = { ...rule, enabled: e.target.checked };
                          persist({ ...config, app_profiles: next });
                        }}
                      />
                      <input
                        type="text"
                        value={draftVal}
                        placeholder={t(locale, "appsProcessPlaceholder")}
                        onChange={(e) =>
                          setProcDrafts((prev) => ({
                            ...prev,
                            [rule.id]: e.target.value,
                          }))
                        }
                        onBlur={() => commitAppProcess(idx, rule)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            commitAppProcess(idx, rule);
                          }
                        }}
                        style={{ width: 168 }}
                      />
                      <label className="setting-inline-label">
                        <span>%</span>
                        <input
                          type="number"
                          min={0}
                          max={100}
                          value={rule.brightness}
                          onChange={(e) => {
                            const next = [...config.app_profiles];
                            next[idx] = {
                              ...rule,
                              brightness: clamp(Number(e.target.value) || 0, 0, 100),
                            };
                            persist({ ...config, app_profiles: next });
                          }}
                          style={{ width: 58 }}
                        />
                      </label>
                      <select
                        value={rule.monitor_id ?? ""}
                        onChange={(e) => {
                          const next = [...config.app_profiles];
                          next[idx] = {
                            ...rule,
                            monitor_id: e.target.value || null,
                          };
                          persist({ ...config, app_profiles: next });
                        }}
                      >
                        <option value="">{t(locale, "allDisplays")}</option>
                        {sortedMonitors.map((m) => (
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
                            app_profiles: config.app_profiles.filter(
                              (r) => r.id !== rule.id
                            ),
                          })
                        }
                      >
                        {t(locale, "delete")}
                      </button>
                    </div>
                  </div>
                );
              })
            )}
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
                    <HotkeyRecorder
                      value={hk.accelerator}
                      locale={locale}
                      onCommit={(accelerator) => {
                        const next = [...config.hotkeys];
                        next[idx] = { ...hk, accelerator };
                        persist({ ...config, hotkeys: next });
                      }}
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
                      {sortedMonitors.map((m) => (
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

            <div className="setting-row" style={{ marginTop: 16, marginBottom: 8 }}>
              <h3 style={{ margin: 0 }}>{t(locale, "headingOsd")}</h3>
              <button
                className="btn-chip"
                onClick={() => api.testOsd().catch(() => {})}
              >
                {t(locale, "testOsd")}
              </button>
            </div>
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
          </>
        )}

        {tab === "diagnostics" && (
          <>
            <div className="setting-row" style={{ marginBottom: 12 }}>
              <h2 style={{ margin: 0 }}>{t(locale, "headingDiagnostics")}</h2>
              <button
                className="btn-chip"
                onClick={() => api.openDataFolder().catch(() => {})}
              >
                {t(locale, "openDataFolder")}
              </button>
            </div>
            <div className="setting-group">
              <div className="diag-kv">
                <span>{t(locale, "diagVersion")}</span>
                <strong>v{diag?.version ?? "—"}</strong>
              </div>
              <div className="diag-kv">
                <span>{t(locale, "diagMode")}</span>
                <span className="badge">
                  {diag?.portable_mode
                    ? t(locale, "diagModePortable")
                    : t(locale, "diagModeStandard")}
                </span>
              </div>
              <div className="diag-kv">
                <span>{t(locale, "diagConfigPath")}</span>
                <span className="diag-path">{diag?.config_path ?? "—"}</span>
              </div>
              <div className="diag-kv">
                <span>{t(locale, "diagLogPath")}</span>
                <span className="diag-path">{diag?.log_path ?? "—"}</span>
              </div>
              <small style={{ color: "var(--text-secondary)", fontSize: 11 }}>
                {t(locale, "portableHint")}
              </small>
            </div>

            <h3>{t(locale, "headingMonitorsDiag")}</h3>
            <div className="setting-group">
              {sortedMonitors.length === 0 ? (
                <div className="empty-state">{t(locale, "monitorsEmpty")}</div>
              ) : (
                sortedMonitors.map((m) => (
                  <div key={m.id}>
                    <div className="setting-row">
                      <div>
                        <strong>{config.monitors[m.id]?.custom_name || m.name}</strong>
                        <small>
                          {m.backend} · {m.brightness}% · HDR={String(m.hdr_enabled)} ·{" "}
                          {m.id}
                        </small>
                      </div>
                      {m.backend === "ddc_ci" && (
                        <button
                          className="btn-chip"
                          onClick={async () => {
                            try {
                              const caps = await api.getMonitorCapabilities(m.id);
                              setCapsMap((prev) => ({ ...prev, [m.id]: caps }));
                            } catch (e) {
                              setCapsMap((prev) => ({
                                ...prev,
                                [m.id]: String(e),
                              }));
                            }
                          }}
                        >
                          {t(locale, "readCapabilities")}
                        </button>
                      )}
                    </div>
                    {capsMap[m.id] && <div className="caps-box">{capsMap[m.id]}</div>}
                  </div>
                ))
              )}
            </div>

            <div className="setting-row" style={{ marginTop: 14, marginBottom: 8 }}>
              <h3 style={{ margin: 0 }}>{t(locale, "headingLogs")}</h3>
              <div style={{ display: "flex", gap: 6 }}>
                <button className="btn-chip" onClick={refreshDiagnostics}>
                  {t(locale, "logRefresh")}
                </button>
                <button className="btn-chip" onClick={handleCopyLog}>
                  {copiedLog ? t(locale, "logCopied") : t(locale, "logCopy")}
                </button>
                <button className="btn-danger" onClick={handleClearLog}>
                  {t(locale, "logClear")}
                </button>
              </div>
            </div>
            <pre className="log-viewer">
              {logText || t(locale, "logEmpty")}
            </pre>
          </>
        )}
      </main>
    </div>
  );
};
