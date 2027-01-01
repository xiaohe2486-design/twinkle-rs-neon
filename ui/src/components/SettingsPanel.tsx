import React, { useEffect, useMemo, useRef, useState } from "react";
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
  PanelVcpFeatures,
  ScheduleTrigger,
  SolarPreview,
  ThemeMode,
  TimeAdjustmentRule,
  TrayIconStyle,
  UiStyle,
} from "../types";
import { CurveEditor } from "./CurveEditor";
import { HotkeyRecorder } from "./HotkeyRecorder";
import { TrayIconPreview } from "./Icons";
import { OfficialToggle, SettingsChild, SettingsOption } from "./SettingsOption";
import { Titlebar } from "./Titlebar";

type Tab =
  | "general"
  | "monitors"
  | "ddc"
  | "schedule"
  | "apps"
  | "hotkeys"
  | "diagnostics";

interface Props {
  monitors: MonitorInfo[];
  config: AppConfig;
  locale: Locale;
  effectiveTheme: "dark" | "light";
  onConfigChange: (next: AppConfig) => void;
}

const SIDEBAR_ITEMS: {
  id: Tab;
  labelKey: I18nKey;
  icon: string;
  type?: "debug";
}[] = [
  { id: "general", labelKey: "navGeneral", icon: "\uE713" },
  { id: "monitors", labelKey: "navMonitors", icon: "\uE7F4" },
  { id: "ddc", labelKey: "navDdc", icon: "\uE9E9" },
  { id: "schedule", labelKey: "navSchedule", icon: "\uE823" },
  { id: "apps", labelKey: "navApps", icon: "\uE737" },
  { id: "hotkeys", labelKey: "navHotkeys", icon: "\uF210" },
  { id: "diagnostics", labelKey: "navDiagnostics", icon: "\uEBE8", type: "debug" },
];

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

interface BufferedNumberInputProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  fallback: number;
  style?: React.CSSProperties;
  onCommit: (next: number) => void;
}

const BufferedNumberInput: React.FC<BufferedNumberInputProps> = ({
  value,
  min,
  max,
  step,
  fallback,
  style,
  onCommit,
}) => {
  const [focused, setFocused] = useState(false);
  const [draft, setDraft] = useState(String(value));

  useEffect(() => {
    if (!focused) {
      setDraft(String(value));
    }
  }, [value, focused]);

  const commit = () => {
    setFocused(false);
    const trimmed = draft.trim();
    const parsed = Number(trimmed);
    const next =
      trimmed !== "" && Number.isFinite(parsed)
        ? clamp(parsed, min, max)
        : clamp(fallback, min, max);
    setDraft(String(next));
    if (next !== value) {
      onCommit(next);
    }
  };

  return (
    <input
      type="number"
      min={min}
      max={max}
      step={step}
      value={focused ? draft : value}
      style={style}
      onFocus={() => {
        setFocused(true);
        setDraft(String(value));
      }}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          commit();
          (e.target as HTMLInputElement).blur();
        } else if (e.key === "Escape") {
          setFocused(false);
          setDraft(String(value));
          (e.target as HTMLInputElement).blur();
        }
      }}
    />
  );
};

export const SettingsPanel: React.FC<Props> = ({
  monitors,
  config,
  locale,
  effectiveTheme,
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
  const [hotkeyWarnings, setHotkeyWarnings] = useState<string[]>([]);
  const statusTimerRef = useRef<number | null>(null);

  useEffect(() => {
    let mounted = true;
    api
      .getHotkeyWarnings()
      .then((list) => {
        if (mounted) setHotkeyWarnings(list);
      })
      .catch(() => {});
    let unlisten: (() => void) | undefined;
    api
      .onHotkeyWarningsUpdated((list) => {
        if (mounted) setHotkeyWarnings(list);
      })
      .then((fn) => {
        if (mounted) {
          unlisten = fn;
        } else {
          fn();
        }
      });
    return () => {
      mounted = false;
      unlisten?.();
      if (statusTimerRef.current !== null) {
        window.clearTimeout(statusTimerRef.current);
      }
    };
  }, []);

  const persist = async (next: AppConfig) => {
    onConfigChange(next);
    if (statusTimerRef.current !== null) {
      window.clearTimeout(statusTimerRef.current);
      statusTimerRef.current = null;
    }
    try {
      await api.saveConfig(next);
      setStatus(t(locale, "statusSaved"));
      statusTimerRef.current = window.setTimeout(() => {
        setStatus("");
        statusTimerRef.current = null;
      }, 1500);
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

  const updatePanelFeature = (key: keyof PanelVcpFeatures, value: boolean) => {
    persist({
      ...config,
      panel_vcp_features: {
        ...config.panel_vcp_features,
        [key]: value,
      },
    });
  };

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
        [id]: {
          ...merged,
          min_remap: lo,
          max_remap: hi,
          calibration_curve: nextCurve,
        },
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
    <div id="settings">
      <div className="window-base" data-theme={effectiveTheme}>
        <Titlebar title={t(locale, "settingsWindowTitle")} />
        <div className="window-base-inner">
          <nav id="sidebar" aria-label={t(locale, "settingsWindowTitle")}>
            {SIDEBAR_ITEMS.map((item) => (
              <button
                type="button"
                key={item.id}
                aria-current={tab === item.id ? "page" : undefined}
                className="item"
                data-active={tab === item.id ? "true" : "false"}
                data-type={item.type || "none"}
                onClick={() => setTab(item.id)}
              >
                <span className="icon" aria-hidden="true">
                  {item.icon}
                </span>
                <span className="label">{t(locale, item.labelKey)}</span>
              </button>
            ))}
            {status && <div className="sidebar-status">{status}</div>}
          </nav>

          <main id="page">
            {config.safe_mode && (
              <div className="warning-banner">
                {t(locale, "safeModeBanner")}
              </div>
            )}

            {tab === "general" && (
              <div className="settings-page" key="general">
                <div className="pageSection">
                  <div className="sectionTitle">
                    {t(locale, "headingGeneral")}
                  </div>

                  <SettingsOption
                    title={t(locale, "autostartLabel")}
                    description={t(locale, "autostartDesc")}
                    input={
                      <OfficialToggle
                        checked={config.autostart}
                        locale={locale}
                        onChange={(v) => persist({ ...config, autostart: v })}
                      />
                    }
                  />

                  <SettingsOption
                    title={t(locale, "languageLabel")}
                    description={t(locale, "languageDesc")}
                    input={
                      <select
                        value={config.language}
                        onChange={(e) =>
                          persist({
                            ...config,
                            language: e.target.value as LanguageMode,
                          })
                        }
                      >
                        <option value="system">
                          {t(locale, "langSystem")}
                        </option>
                        <option value="en-US">{t(locale, "langEnUs")}</option>
                        <option value="zh-CN">{t(locale, "langZhCn")}</option>
                      </select>
                    }
                  />

                  <SettingsOption
                    title={t(locale, "themeLabel")}
                    description={t(locale, "themeDesc")}
                    input={
                      <select
                        value={config.theme}
                        onChange={(e) =>
                          persist({
                            ...config,
                            theme: e.target.value as ThemeMode,
                          })
                        }
                      >
                        <option value="system">
                          {t(locale, "themeSystem")}
                        </option>
                        <option value="dark">{t(locale, "themeDark")}</option>
                        <option value="light">{t(locale, "themeLight")}</option>
                      </select>
                    }
                  />

                  <SettingsOption
                    title={t(locale, "uiStyleLabel")}
                    description={t(locale, "uiStyleDesc")}
                    input={
                      <select
                        value={config.ui_style}
                        onChange={(e) =>
                          persist({
                            ...config,
                            ui_style: e.target.value as UiStyle,
                          })
                        }
                      >
                        <option value="system">
                          {t(locale, "uiStyleSystem")}
                        </option>
                        <option value="win10">
                          {t(locale, "uiStyleWin10")}
                        </option>
                        <option value="win11">
                          {t(locale, "uiStyleWin11")}
                        </option>
                      </select>
                    }
                  />

                  <div className="win10only">
                    <SettingsOption
                      title={t(locale, "acrylicLabel")}
                      description={t(locale, "acrylicDesc")}
                      input={
                        <OfficialToggle
                          checked={config.use_acrylic}
                          locale={locale}
                          onChange={(v) =>
                            persist({ ...config, use_acrylic: v })
                          }
                        />
                      }
                    />
                  </div>

                  <div className="win11only">
                    <SettingsOption
                      title={t(locale, "micaLabel")}
                      description={t(locale, "micaDesc")}
                      input={
                        <OfficialToggle
                          checked={config.use_acrylic}
                          locale={locale}
                          onChange={(v) =>
                            persist({ ...config, use_acrylic: v })
                          }
                        />
                      }
                    />
                  </div>

                  <SettingsOption
                    title={t(locale, "trayIconLabel")}
                    description={t(locale, "trayIconDesc")}
                    input={
                      <div className="icons-row">
                        {TRAY_STYLES.map((item) => (
                          <button
                            key={item.value}
                            type="button"
                            className="icon-option"
                            data-active={
                              config.tray_icon === item.value ? "true" : "false"
                            }
                            title={t(locale, item.labelKey)}
                            onClick={() =>
                              persist({ ...config, tray_icon: item.value })
                            }
                          >
                            <span className="icon-option-box">
                              <TrayIconPreview style={item.value} size={22} />
                            </span>
                          </button>
                        ))}
                      </div>
                    }
                  />
                </div>

                <div className="pageSection">
                  <div className="sectionTitle">
                    {t(locale, "headingBehavior")}
                  </div>

                  <SettingsOption
                    title={t(locale, "taskbarWheelLabel")}
                    description={t(locale, "taskbarWheelDesc")}
                    input={
                      <OfficialToggle
                        checked={config.taskbar_wheel_enabled}
                        locale={locale}
                        onChange={(v) =>
                          persist({ ...config, taskbar_wheel_enabled: v })
                        }
                      />
                    }
                  />

                  <SettingsOption
                    title={t(locale, "scrollStepLabel")}
                    description={t(locale, "scrollStepDesc")}
                    input={
                      <BufferedNumberInput
                        min={1}
                        max={25}
                        fallback={5}
                        value={config.scroll_step}
                        onCommit={(v) =>
                          persist({ ...config, scroll_step: v })
                        }
                        style={{ width: 78 }}
                      />
                    }
                  />
                </div>

                <div className="pageSection">
                  <div className="sectionTitle">
                    {t(locale, "headingIdle")}
                  </div>

                  <SettingsOption
                    title={t(locale, "idleEnabledLabel")}
                    description={t(locale, "idleEnabledDesc")}
                    input={
                      <OfficialToggle
                        checked={config.idle_dimming.enabled}
                        locale={locale}
                        onChange={(v) =>
                          persist({
                            ...config,
                            idle_dimming: {
                              ...config.idle_dimming,
                              enabled: v,
                            },
                          })
                        }
                      />
                    }
                    expandable
                    forceExpandable={false}
                    startExpanded
                  >
                    <SettingsChild
                      title={t(locale, "idleMinutesLabel")}
                      input={
                        <BufferedNumberInput
                          min={1}
                          max={180}
                          fallback={10}
                          value={config.idle_dimming.idle_minutes}
                          onCommit={(v) =>
                            persist({
                              ...config,
                              idle_dimming: {
                                ...config.idle_dimming,
                                idle_minutes: v,
                              },
                            })
                          }
                          style={{ width: 78 }}
                        />
                      }
                    />
                    <SettingsChild
                      title={t(locale, "idleDimLevelLabel")}
                      input={
                        <BufferedNumberInput
                          min={0}
                          max={100}
                          fallback={10}
                          value={config.idle_dimming.dim_level}
                          onCommit={(v) =>
                            persist({
                              ...config,
                              idle_dimming: {
                                ...config.idle_dimming,
                                dim_level: v,
                              },
                            })
                          }
                          style={{ width: 78 }}
                        />
                      }
                    />
                  </SettingsOption>
                </div>
              </div>
            )}

            {tab === "monitors" && (
              <div className="settings-page" key="monitors">
                <div className="pageSection">
                  <div className="sectionTitle">
                    {t(locale, "headingMonitors")}
                  </div>

                  <SettingsOption
                    title={t(locale, "sdrPrimaryLabel")}
                    description={t(locale, "sdrPrimaryDesc")}
                    input={
                      <OfficialToggle
                        checked={config.sdr_replaces_primary}
                        locale={locale}
                        onChange={(v) =>
                          persist({ ...config, sdr_replaces_primary: v })
                        }
                      />
                    }
                  />

                  <SettingsOption
                    title={t(locale, "gammaFallbackLabel")}
                    description={t(locale, "gammaFallbackDesc")}
                    input={
                      <OfficialToggle
                        checked={config.gamma_fallback_enabled}
                        locale={locale}
                        onChange={(v) =>
                          persist({ ...config, gamma_fallback_enabled: v })
                        }
                      />
                    }
                  />

                  {sortedMonitors.length === 0 ? (
                    <div className="no-displays-message">
                      {t(locale, "monitorsEmpty")}
                    </div>
                  ) : (
                    sortedMonitors.map((m, idx) => {
                      const pref = config.monitors[m.id] ?? defaultPref(idx);
                      const draftVal =
                        m.id in nameDrafts
                          ? nameDrafts[m.id]
                          : pref.custom_name ?? "";
                      const curveOpen = Boolean(openCurves[m.id]);
                      return (
                        <div
                          className="settings-option-elem win10-has-background monitor-feature-item"
                          key={m.id}
                        >
                          <div className="parent-panel">
                            <div className="option-icon icon">
                              {m.backend === "wmi" ? "\uE770" : "\uE7F4"}
                            </div>
                            <div className="content-area">
                              <div className="option-title">
                                {pref.custom_name || m.name}
                              </div>
                              <div className="option-description">
                                {m.id} · {m.backend}
                              </div>
                            </div>
                            <div className="input-area inline-actions">
                              <button
                                type="button"
                                className="button button-compact"
                                disabled={idx === 0}
                                title={t(locale, "moveUp")}
                                onClick={() => moveMonitor(idx, -1)}
                              >
                                ↑
                              </button>
                              <button
                                type="button"
                                className="button button-compact"
                                disabled={idx === sortedMonitors.length - 1}
                                title={t(locale, "moveDown")}
                                onClick={() => moveMonitor(idx, 1)}
                              >
                                ↓
                              </button>
                              <OfficialToggle
                                checked={pref.hidden}
                                locale={locale}
                                label={t(locale, "hideMonitor")}
                                onChange={(v) =>
                                  updateMonitorPref(m.id, { hidden: v })
                                }
                              />
                              <span className="inline-label">
                                {t(locale, "hideMonitor")}
                              </span>
                            </div>
                          </div>

                          <SettingsChild
                            title={t(locale, "customName")}
                            input={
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
                            }
                          />

                          <SettingsChild
                            title={`${t(locale, "sdrOverrideLabel")} / ${t(
                              locale,
                              "gammaOverrideLabel"
                            )}`}
                            input={
                              <div className="inline-actions">
                                <select
                                  aria-label={t(locale, "sdrOverrideLabel")}
                                  value={triStateValue(
                                    pref.sdr_replaces_primary
                                  )}
                                  onChange={(e) =>
                                    updateMonitorPref(m.id, {
                                      sdr_replaces_primary: parseTriState(
                                        e.target.value
                                      ),
                                    })
                                  }
                                >
                                  <option value="inherit">
                                    {t(locale, "inheritGlobal")}
                                  </option>
                                  <option value="on">
                                    {t(locale, "overrideOn")}
                                  </option>
                                  <option value="off">
                                    {t(locale, "overrideOff")}
                                  </option>
                                </select>
                                <select
                                  aria-label={t(locale, "gammaOverrideLabel")}
                                  value={triStateValue(pref.gamma_fallback)}
                                  onChange={(e) =>
                                    updateMonitorPref(m.id, {
                                      gamma_fallback: parseTriState(
                                        e.target.value
                                      ),
                                    })
                                  }
                                >
                                  <option value="inherit">
                                    {t(locale, "inheritGlobal")}
                                  </option>
                                  <option value="on">
                                    {t(locale, "overrideOn")}
                                  </option>
                                  <option value="off">
                                    {t(locale, "overrideOff")}
                                  </option>
                                </select>
                              </div>
                            }
                          />

                          <SettingsChild
                            title={`${t(locale, "orderLabel")} / ${t(
                              locale,
                              "minRemapLabel"
                            )} / ${t(locale, "maxRemapLabel")}`}
                            description={t(locale, "remapHint")}
                            input={
                              <div className="inline-actions">
                                <input
                                  type="number"
                                  value={pref.order}
                                  title={t(locale, "orderLabel")}
                                  onChange={(e) =>
                                    updateMonitorPref(m.id, {
                                      order: Number(e.target.value) || 0,
                                    })
                                  }
                                  style={{ width: 60 }}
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
                                      max_remap: Math.max(
                                        nextMin,
                                        pref.max_remap
                                      ),
                                    });
                                  }}
                                  style={{ width: 60 }}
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
                                      e.target.value === "" ||
                                        !Number.isFinite(raw)
                                        ? 100
                                        : raw,
                                      0,
                                      100
                                    );
                                    updateMonitorPref(m.id, {
                                      min_remap: Math.min(
                                        pref.min_remap,
                                        nextMax
                                      ),
                                      max_remap: nextMax,
                                    });
                                  }}
                                  style={{ width: 60 }}
                                />
                                <button
                                  type="button"
                                  className="button button-compact"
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
                            }
                          />

                          {curveOpen && (
                            <SettingsChild>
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
                            </SettingsChild>
                          )}
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            )}

            {tab === "ddc" && (
              <div className="settings-page" key="ddc">
                <div className="pageSection">
                  <div className="sectionTitle">
                    {t(locale, "headingPanelFeatures")}
                  </div>
                  <p>{t(locale, "panelFeaturesDesc")}</p>

                  <SettingsOption
                    icon={"\uE793"}
                    title={t(locale, "contrast")}
                    description={t(locale, "featureContrastDesc")}
                    input={
                      <OfficialToggle
                        checked={config.panel_vcp_features.contrast}
                        locale={locale}
                        onChange={(v) => updatePanelFeature("contrast", v)}
                      />
                    }
                  />
                  <SettingsOption
                    icon={"\uE767"}
                    title={t(locale, "volume")}
                    description={t(locale, "featureVolumeDesc")}
                    input={
                      <OfficialToggle
                        checked={config.panel_vcp_features.volume}
                        locale={locale}
                        onChange={(v) => updatePanelFeature("volume", v)}
                      />
                    }
                  />
                  <SettingsOption
                    icon={"\uE839"}
                    title={t(locale, "input")}
                    description={t(locale, "featureInputDesc")}
                    input={
                      <OfficialToggle
                        checked={config.panel_vcp_features.input_source}
                        locale={locale}
                        onChange={(v) => updatePanelFeature("input_source", v)}
                      />
                    }
                  />
                  <SettingsOption
                    icon={"\uE7E8"}
                    title={t(locale, "turnOff")}
                    description={t(locale, "featurePowerDesc")}
                    input={
                      <OfficialToggle
                        checked={config.panel_vcp_features.power_state}
                        locale={locale}
                        onChange={(v) => updatePanelFeature("power_state", v)}
                      />
                    }
                  />
                </div>

                <div className="pageSection">
                  <div className="sectionTitle">{t(locale, "headingDdc")}</div>

                  <SettingsOption
                    title={t(locale, "safeModeLabel")}
                    description={t(locale, "safeModeDesc")}
                    input={
                      <OfficialToggle
                        checked={config.safe_mode}
                        locale={locale}
                        onChange={(v) => persist({ ...config, safe_mode: v })}
                      />
                    }
                  />
                  <SettingsOption
                    title={t(locale, "debounceLabel")}
                    description={t(locale, "debounceDesc")}
                    input={
                      <BufferedNumberInput
                        min={25}
                        max={250}
                        fallback={60}
                        value={config.debounce_ms}
                        onCommit={(v) =>
                          persist({ ...config, debounce_ms: v })
                        }
                        style={{ width: 78 }}
                      />
                    }
                  />
                  <SettingsOption
                    title={t(locale, "ddcRetriesLabel")}
                    description={t(locale, "ddcRetriesDesc")}
                    input={
                      <BufferedNumberInput
                        min={1}
                        max={6}
                        fallback={3}
                        value={config.ddc_retries}
                        onCommit={(v) =>
                          persist({ ...config, ddc_retries: v })
                        }
                        style={{ width: 78 }}
                      />
                    }
                  />
                  <SettingsOption
                    title={t(locale, "ddcRetryDelayLabel")}
                    description={t(locale, "ddcRetryDelayDesc")}
                    input={
                      <BufferedNumberInput
                        min={15}
                        max={200}
                        fallback={45}
                        value={config.ddc_retry_delay_ms}
                        onCommit={(v) =>
                          persist({ ...config, ddc_retry_delay_ms: v })
                        }
                        style={{ width: 78 }}
                      />
                    }
                  />
                </div>

                <div className="pageSection">
                  <div className="section-header-row">
                    <div className="sectionTitle">
                      {t(locale, "headingCustomVcp")}
                    </div>
                    <button
                      type="button"
                      className="button button-primary"
                      onClick={addCustomVcp}
                    >
                      {t(locale, "addCustomVcp")}
                    </button>
                  </div>
                  {config.custom_vcp_codes.map((cv, idx) => (
                    <div
                      className="settings-option-elem win10-has-background"
                      key={cv.id}
                    >
                      <div className="settings-child-elem">
                        <div className="child-panel inline-wrap">
                          <input
                            type="text"
                            value={cv.name}
                            placeholder={t(locale, "vcpNamePlaceholder")}
                            onChange={(e) => {
                              const next = [...config.custom_vcp_codes];
                              next[idx] = { ...cv, name: e.target.value };
                              persist({ ...config, custom_vcp_codes: next });
                            }}
                            style={{ minWidth: 130, width: 130 }}
                          />
                          <input
                            type="text"
                            defaultValue={formatHex(cv.code)}
                            title={t(locale, "vcpCodeLabel")}
                            onBlur={(e) => {
                              const next = [...config.custom_vcp_codes];
                              next[idx] = {
                                ...cv,
                                code: parseByte(e.target.value),
                              };
                              persist({ ...config, custom_vcp_codes: next });
                            }}
                            style={{ minWidth: 68, width: 68 }}
                          />
                          <input
                            type="number"
                            value={cv.min_value}
                            title={t(locale, "vcpMinLabel")}
                            onChange={(e) => {
                              const next = [...config.custom_vcp_codes];
                              next[idx] = {
                                ...cv,
                                min_value: Math.max(
                                  0,
                                  Number(e.target.value) || 0
                                ),
                              };
                              persist({ ...config, custom_vcp_codes: next });
                            }}
                            style={{ width: 62 }}
                          />
                          <input
                            type="number"
                            value={cv.max_value}
                            title={t(locale, "vcpMaxLabel")}
                            onChange={(e) => {
                              const next = [...config.custom_vcp_codes];
                              next[idx] = {
                                ...cv,
                                max_value: Math.max(
                                  1,
                                  Number(e.target.value) || 100
                                ),
                              };
                              persist({ ...config, custom_vcp_codes: next });
                            }}
                            style={{ width: 66 }}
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
                            type="button"
                            className="button btn-danger"
                            onClick={() =>
                              persist({
                                ...config,
                                custom_vcp_codes:
                                  config.custom_vcp_codes.filter(
                                    (item) => item.id !== cv.id
                                  ),
                              })
                            }
                          >
                            {t(locale, "delete")}
                          </button>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>

                <div className="pageSection">
                  <div className="sectionSubtitle">
                    {t(locale, "headingVcpTester")}
                  </div>
                  <div className="settings-option-elem win10-has-background">
                    <div className="settings-child-elem">
                      <div className="child-panel inline-wrap">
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
                          style={{ minWidth: 70, width: 70 }}
                          title={t(locale, "vcpCodeLabel")}
                        />
                        <input
                          type="number"
                          value={testVcpVal}
                          onChange={(e) => setTestVcpVal(e.target.value)}
                          placeholder={t(locale, "vcpValuePlaceholder")}
                          style={{ width: 72 }}
                        />
                        <button
                          type="button"
                          className="button button-compact"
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
                          type="button"
                          className="button button-primary button-compact"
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
                    </div>
                    {testResult && (
                      <div className="settings-child-elem">
                        <div className="child-panel">
                          <div className="diag-path">{testResult}</div>
                        </div>
                      </div>
                    )}
                  </div>
                </div>
              </div>
            )}

            {tab === "schedule" && (
              <div className="settings-page" key="schedule">
                <div className="pageSection">
                  <div className="sectionTitle">
                    {t(locale, "headingSolar")}
                  </div>
                  <div className="settings-option-elem win10-has-background">
                    <SettingsChild>
                      <div className="inline-wrap">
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
                      <div className="curve-presets" style={{ marginTop: 10 }}>
                        {CITY_PRESETS.map((city) => (
                          <button
                            key={city.label}
                            type="button"
                            className="button button-compact"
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
                    </SettingsChild>
                  </div>
                </div>

                <div className="pageSection">
                  <div className="section-header-row">
                    <div className="sectionTitle">
                      {t(locale, "headingSchedule")}
                    </div>
                    <button
                      type="button"
                      className="button button-primary"
                      onClick={addTimeRule}
                    >
                      {t(locale, "addRule")}
                    </button>
                  </div>
                  <div className="adjustmentTimes">
                    {config.time_adjustments.map((rule, idx) => (
                      <div className="item" key={rule.id}>
                        <div className="inline-wrap">
                          <OfficialToggle
                            checked={rule.enabled}
                            locale={locale}
                            onChange={(v) => {
                              const next = [...config.time_adjustments];
                              next[idx] = { ...rule, enabled: v };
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
                            <option value="fixed_time">
                              {t(locale, "triggerFixed")}
                            </option>
                            <option value="sunrise">
                              {t(locale, "triggerSunrise")}
                            </option>
                            <option value="sunset">
                              {t(locale, "triggerSunset")}
                            </option>
                          </select>
                          {rule.trigger === "fixed_time" ? (
                            <input
                              type="time"
                              value={rule.time_hhmm}
                              onChange={(e) => {
                                const next = [...config.time_adjustments];
                                next[idx] = {
                                  ...rule,
                                  time_hhmm: e.target.value,
                                };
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
                                  persist({
                                    ...config,
                                    time_adjustments: next,
                                  });
                                }}
                                style={{ width: 66 }}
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
                                  brightness: clamp(
                                    Number(e.target.value) || 0,
                                    0,
                                    100
                                  ),
                                };
                                persist({ ...config, time_adjustments: next });
                              }}
                              style={{ width: 62 }}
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
                              style={{ width: 64 }}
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
                            type="button"
                            className="button btn-danger button-compact"
                            onClick={() =>
                              persist({
                                ...config,
                                time_adjustments:
                                  config.time_adjustments.filter(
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
                  </div>
                </div>
              </div>
            )}

            {tab === "apps" && (
              <div className="settings-page" key="apps">
                <div className="pageSection">
                  <div className="section-header-row">
                    <div>
                      <div className="sectionTitle">
                        {t(locale, "headingApps")}
                      </div>
                      <p>{t(locale, "appsHookNote")}</p>
                    </div>
                    <button
                      type="button"
                      className="button button-primary"
                      onClick={() => addAppProfile("")}
                    >
                      {t(locale, "addAppProfile")}
                    </button>
                  </div>

                  <SettingsOption
                    title={t(locale, "appsRestoreLabel")}
                    description={t(locale, "appsRestoreDesc")}
                    input={
                      <OfficialToggle
                        checked={config.app_profiles_restore_previous}
                        locale={locale}
                        onChange={(v) =>
                          persist({
                            ...config,
                            app_profiles_restore_previous: v,
                          })
                        }
                      />
                    }
                  />

                  <SettingsOption
                    title={t(locale, "appsPickRunning")}
                    input={
                      <div className="inline-actions">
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
                          <option value="">
                            {t(locale, "appsPickRunning")}
                          </option>
                          {runningApps.map((appName) => (
                            <option key={appName} value={appName}>
                              {appName}
                            </option>
                          ))}
                        </select>
                        <button
                          type="button"
                          className="button button-compact"
                          onClick={refreshRunningApps}
                        >
                          {t(locale, "appsRefreshRunning")}
                        </button>
                      </div>
                    }
                  />

                  {config.app_profiles.length === 0 ? (
                    <div className="no-displays-message">
                      {t(locale, "appsEmpty")}
                    </div>
                  ) : (
                    config.app_profiles.map((rule, idx) => {
                      const draftVal =
                        rule.id in procDrafts
                          ? procDrafts[rule.id]
                          : rule.process_name;
                      return (
                        <div
                          className="settings-option-elem win10-has-background"
                          key={rule.id}
                        >
                          <div className="settings-child-elem">
                            <div className="child-panel inline-wrap">
                              <OfficialToggle
                                checked={rule.enabled}
                                locale={locale}
                                onChange={(v) => {
                                  const next = [...config.app_profiles];
                                  next[idx] = { ...rule, enabled: v };
                                  persist({ ...config, app_profiles: next });
                                }}
                              />
                              <input
                                type="text"
                                value={draftVal}
                                placeholder={t(
                                  locale,
                                  "appsProcessPlaceholder"
                                )}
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
                                style={{ minWidth: 168, width: 168 }}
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
                                      brightness: clamp(
                                        Number(e.target.value) || 0,
                                        0,
                                        100
                                      ),
                                    };
                                    persist({ ...config, app_profiles: next });
                                  }}
                                  style={{ width: 62 }}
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
                                <option value="">
                                  {t(locale, "allDisplays")}
                                </option>
                                {sortedMonitors.map((m) => (
                                  <option key={m.id} value={m.id}>
                                    {config.monitors[m.id]?.custom_name ||
                                      m.name}
                                  </option>
                                ))}
                              </select>
                              <button
                                type="button"
                                className="button btn-danger button-compact"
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
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            )}

            {tab === "hotkeys" && (
              <div className="settings-page" key="hotkeys">
                <div className="pageSection">
                  <div className="section-header-row">
                    <div className="sectionTitle">
                      {t(locale, "headingHotkeys")}
                    </div>
                    <button
                      type="button"
                      className="button button-primary"
                      onClick={addHotkey}
                    >
                      {t(locale, "addHotkey")}
                    </button>
                  </div>
                  {hotkeyWarnings.length > 0 && (
                    <div className="warning-banner" role="alert">
                      <div>{t(locale, "hotkeyConflictTitle")}</div>
                      <ul style={{ margin: "6px 0 0 18px", padding: 0 }}>
                        {hotkeyWarnings.map((msg, i) => (
                          <li key={i}>{msg}</li>
                        ))}
                      </ul>
                    </div>
                  )}
                  <div className="hotkey-monitors">
                    {config.hotkeys.map((hk, idx) => {
                      const needsValue =
                        hk.action !== "toggle_link_all" &&
                        hk.action !== "power_off";
                      return (
                        <div className="hotkey-item" key={hk.id}>
                          <div className="inline-wrap">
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
                              <option value="">
                                {t(locale, "allDisplays")}
                              </option>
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
                                style={{ width: 64 }}
                              />
                            )}
                            <button
                              type="button"
                              className="button btn-danger button-compact"
                              onClick={() =>
                                persist({
                                  ...config,
                                  hotkeys: config.hotkeys.filter(
                                    (h) => h.id !== hk.id
                                  ),
                                })
                              }
                            >
                              {t(locale, "delete")}
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>

                <div className="pageSection">
                  <div className="section-header-row">
                    <div className="sectionSubtitle">
                      {t(locale, "headingOsd")}
                    </div>
                    <button
                      type="button"
                      className="button button-compact"
                      onClick={() => api.testOsd().catch(() => {})}
                    >
                      {t(locale, "testOsd")}
                    </button>
                  </div>

                  <SettingsOption
                    title={t(locale, "osdEnabledLabel")}
                    description={t(locale, "osdEnabledDesc")}
                    input={
                      <OfficialToggle
                        checked={config.osd.enabled}
                        locale={locale}
                        onChange={(v) =>
                          persist({
                            ...config,
                            osd: { ...config.osd, enabled: v },
                          })
                        }
                      />
                    }
                  />
                  <SettingsOption
                    title={t(locale, "osdHideFullscreenLabel")}
                    description={t(locale, "osdHideFullscreenDesc")}
                    input={
                      <OfficialToggle
                        checked={config.osd.hide_in_fullscreen}
                        locale={locale}
                        onChange={(v) =>
                          persist({
                            ...config,
                            osd: { ...config.osd, hide_in_fullscreen: v },
                          })
                        }
                      />
                    }
                  />
                  <SettingsOption
                    title={t(locale, "osdDurationLabel")}
                    input={
                      <BufferedNumberInput
                        min={400}
                        max={6000}
                        step={100}
                        fallback={1800}
                        value={config.osd.duration_ms}
                        onCommit={(v) =>
                          persist({
                            ...config,
                            osd: { ...config.osd, duration_ms: v },
                          })
                        }
                        style={{ width: 88 }}
                      />
                    }
                  />
                  <SettingsOption
                    title={t(locale, "osdPositionLabel")}
                    input={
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
                    }
                  />
                </div>
              </div>
            )}

            {tab === "diagnostics" && (
              <div className="settings-page" key="diagnostics">
                <div className="pageSection debug">
                  <div className="section-header-row">
                    <div className="sectionTitle">
                      {t(locale, "headingDiagnostics")}
                    </div>
                    <button
                      type="button"
                      className="button button-compact"
                      onClick={() => api.openDataFolder().catch(() => {})}
                    >
                      {t(locale, "openDataFolder")}
                    </button>
                  </div>

                  <div className="settings-option-elem win10-has-background">
                    <SettingsChild
                      title={t(locale, "diagVersion")}
                      input={<strong>v{diag?.version ?? "—"}</strong>}
                    />
                    <SettingsChild
                      title={t(locale, "diagMode")}
                      input={
                        <span className="diag-path">
                          {diag?.portable_mode
                            ? t(locale, "diagModePortable")
                            : t(locale, "diagModeStandard")}
                        </span>
                      }
                    />
                    <SettingsChild
                      title={t(locale, "diagConfigPath")}
                      description={diag?.config_path ?? "—"}
                    />
                    <SettingsChild
                      title={t(locale, "diagLogPath")}
                      description={diag?.log_path ?? "—"}
                    />
                    <SettingsChild>
                      <small>{t(locale, "portableHint")}</small>
                    </SettingsChild>
                  </div>
                </div>

                <div className="pageSection debug">
                  <div className="sectionSubtitle">
                    {t(locale, "headingMonitorsDiag")}
                  </div>
                  <div className="settings-option-elem win10-has-background">
                    {sortedMonitors.length === 0 ? (
                      <SettingsChild>
                        <div className="no-displays-message">
                          {t(locale, "monitorsEmpty")}
                        </div>
                      </SettingsChild>
                    ) : (
                      sortedMonitors.map((m) => (
                        <SettingsChild
                          key={m.id}
                          title={config.monitors[m.id]?.custom_name || m.name}
                          description={`${m.backend} · ${m.brightness}% · HDR=${String(
                            m.hdr_enabled
                          )} · ${m.id}`}
                          input={
                            m.backend === "ddc_ci" ? (
                              <button
                                type="button"
                                className="button button-compact"
                                onClick={async () => {
                                  try {
                                    const caps =
                                      await api.getMonitorCapabilities(m.id);
                                    setCapsMap((prev) => ({
                                      ...prev,
                                      [m.id]: caps,
                                    }));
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
                            ) : undefined
                          }
                        >
                          {capsMap[m.id] && (
                            <div className="caps-box">{capsMap[m.id]}</div>
                          )}
                        </SettingsChild>
                      ))
                    )}
                  </div>
                </div>

                <div className="pageSection debug">
                  <div className="section-header-row">
                    <div className="sectionSubtitle">
                      {t(locale, "headingLogs")}
                    </div>
                    <div className="inline-actions">
                      <button
                        type="button"
                        className="button button-compact"
                        onClick={refreshDiagnostics}
                      >
                        {t(locale, "logRefresh")}
                      </button>
                      <button
                        type="button"
                        className="button button-compact"
                        onClick={handleCopyLog}
                      >
                        {copiedLog ? t(locale, "logCopied") : t(locale, "logCopy")}
                      </button>
                      <button
                        type="button"
                        className="button btn-danger button-compact"
                        onClick={handleClearLog}
                      >
                        {t(locale, "logClear")}
                      </button>
                    </div>
                  </div>
                  <pre className="log-viewer">
                    {logText || t(locale, "logEmpty")}
                  </pre>
                </div>
              </div>
            )}
          </main>
        </div>
      </div>
    </div>
  );
};
