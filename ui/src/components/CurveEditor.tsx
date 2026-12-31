import React, { useEffect, useRef, useState } from "react";
import { type Locale, t } from "../i18n";
import type { CurvePoint } from "../types";

interface Props {
  minRemap: number;
  maxRemap: number;
  curve: CurvePoint[];
  locale: Locale;
  onCommit: (minRemap: number, maxRemap: number, curve: CurvePoint[]) => void;
}

const MAX_POINTS = 7;
const SVG_W = 280;
const SVG_H = 156;
const PAD = 22;

const clamp = (n: number, min: number, max: number) =>
  Math.max(min, Math.min(max, Math.round(n)));

function normalizeCurve(
  minRemap: number,
  maxRemap: number,
  raw: CurvePoint[]
): CurvePoint[] {
  const lo = clamp(minRemap, 0, 100);
  const hi = clamp(Math.max(lo, maxRemap), 0, 100);
  if (raw.length === 0) {
    return [
      { logical: 0, hardware: lo },
      { logical: 100, hardware: hi },
    ];
  }
  const sorted = raw
    .map((p) => ({
      logical: clamp(p.logical, 0, 100),
      hardware: clamp(p.hardware, 0, 100),
    }))
    .sort((a, b) => a.logical - b.logical);
  const dedup: CurvePoint[] = [];
  for (const pt of sorted) {
    const last = dedup[dedup.length - 1];
    if (last && last.logical === pt.logical) {
      last.hardware = pt.hardware;
    } else {
      dedup.push({ ...pt });
    }
  }
  if (dedup[0].logical !== 0) {
    dedup.unshift({ logical: 0, hardware: lo });
  }
  if (dedup[dedup.length - 1].logical !== 100) {
    dedup.push({ logical: 100, hardware: hi });
  }
  let prevHw = 0;
  for (const pt of dedup) {
    pt.hardware = Math.max(prevHw, pt.hardware);
    prevHw = pt.hardware;
  }
  return dedup;
}

export const CurveEditor: React.FC<Props> = ({
  minRemap,
  maxRemap,
  curve,
  locale,
  onCommit,
}) => {
  const [draft, setDraft] = useState<CurvePoint[]>(() =>
    normalizeCurve(minRemap, maxRemap, curve)
  );
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);

  useEffect(() => {
    if (dragIdx === null) {
      setDraft(normalizeCurve(minRemap, maxRemap, curve));
    }
  }, [minRemap, maxRemap, curve, dragIdx]);

  const toX = (logical: number) => PAD + (logical / 100) * (SVG_W - PAD * 2);
  const toY = (hw: number) => SVG_H - PAD - (hw / 100) * (SVG_H - PAD * 2);

  const fromClient = (clientX: number, clientY: number) => {
    const rect = svgRef.current?.getBoundingClientRect();
    if (!rect || rect.width === 0 || rect.height === 0) return null;
    const sx = ((clientX - rect.left) / rect.width) * SVG_W;
    const sy = ((clientY - rect.top) / rect.height) * SVG_H;
    const logical = clamp(((sx - PAD) / (SVG_W - PAD * 2)) * 100, 0, 100);
    const hardware = clamp(
      ((SVG_H - PAD - sy) / (SVG_H - PAD * 2)) * 100,
      0,
      100
    );
    return { logical, hardware };
  };

  const commitPoints = (pts: CurvePoint[]) => {
    const clean = normalizeCurve(
      pts[0]?.hardware ?? minRemap,
      pts[pts.length - 1]?.hardware ?? maxRemap,
      pts
    );
    setDraft(clean);
    onCommit(
      clean[0].hardware,
      clean[clean.length - 1].hardware,
      clean.length <= 2 ? [] : clean
    );
  };

  const updatePoint = (
    pts: CurvePoint[],
    idx: number,
    logical: number,
    hardware: number
  ): CurvePoint[] => {
    const next = pts.map((p) => ({ ...p }));
    const minHw = idx > 0 ? next[idx - 1].hardware : 0;
    const maxHw = idx < next.length - 1 ? next[idx + 1].hardware : 100;
    if (idx === 0) {
      next[idx] = { logical: 0, hardware: clamp(hardware, 0, maxHw) };
    } else if (idx === next.length - 1) {
      next[idx] = { logical: 100, hardware: clamp(hardware, minHw, 100) };
    } else {
      const minX = next[idx - 1].logical + 1;
      const maxX = next[idx + 1].logical - 1;
      next[idx] = {
        logical: clamp(logical, minX, maxX),
        hardware: clamp(hardware, minHw, maxHw),
      };
    }
    return next;
  };

  const handlePointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    if (dragIdx === null) return;
    const coord = fromClient(e.clientX, e.clientY);
    if (!coord) return;
    setDraft((prev) => updatePoint(prev, dragIdx, coord.logical, coord.hardware));
  };

  const handlePointerUp = () => {
    if (dragIdx === null) return;
    setDragIdx(null);
    commitPoints(draft);
  };

  const handleAddPoint = (e: React.MouseEvent<SVGSVGElement>) => {
    if (draft.length >= MAX_POINTS) return;
    const coord = fromClient(e.clientX, e.clientY);
    if (!coord || coord.logical <= 1 || coord.logical >= 99) return;
    if (draft.some((p) => Math.abs(p.logical - coord.logical) < 3)) return;
    const merged = [...draft, coord];
    commitPoints(merged);
  };

  const removePoint = (idx: number) => {
    if (idx <= 0 || idx >= draft.length - 1) return;
    const next = draft.filter((_, i) => i !== idx);
    commitPoints(next);
  };

  const applyPreset = (preset: "linear" | "gamma" | "night" | "reset") => {
    if (preset === "reset") {
      commitPoints([
        { logical: 0, hardware: 0 },
        { logical: 100, hardware: 100 },
      ]);
    } else if (preset === "linear") {
      commitPoints([
        { logical: 0, hardware: draft[0].hardware },
        { logical: 100, hardware: draft[draft.length - 1].hardware },
      ]);
    } else if (preset === "gamma") {
      commitPoints([
        { logical: 0, hardware: draft[0].hardware },
        { logical: 25, hardware: clamp(draft[0].hardware + 10, 0, 100) },
        { logical: 50, hardware: clamp(draft[0].hardware + 26, 0, 100) },
        { logical: 75, hardware: clamp(draft[draft.length - 1].hardware - 42, 0, 100) },
        { logical: 100, hardware: draft[draft.length - 1].hardware },
      ]);
    } else {
      commitPoints([
        { logical: 0, hardware: 0 },
        { logical: 40, hardware: 15 },
        { logical: 75, hardware: 45 },
        { logical: 100, hardware: 80 },
      ]);
    }
  };

  const pathD = draft
    .map((p, i) => `${i === 0 ? "M" : "L"} ${toX(p.logical)} ${toY(p.hardware)}`)
    .join(" ");

  return (
    <div className="curve-editor">
      <div className="curve-toolbar">
        <span className="curve-hint">{t(locale, "curveHint")}</span>
        <div className="curve-presets">
          <button
            type="button"
            className="btn-chip"
            onClick={() => applyPreset("linear")}
          >
            {t(locale, "curveLinear")}
          </button>
          <button
            type="button"
            className="btn-chip"
            onClick={() => applyPreset("gamma")}
          >
            {t(locale, "curveGamma")}
          </button>
          <button
            type="button"
            className="btn-chip"
            onClick={() => applyPreset("night")}
          >
            {t(locale, "curveNight")}
          </button>
          <button
            type="button"
            className="btn-chip"
            onClick={() => applyPreset("reset")}
          >
            {t(locale, "curveReset")}
          </button>
        </div>
      </div>

      <div className="curve-layout">
        <svg
          ref={svgRef}
          viewBox={`0 0 ${SVG_W} ${SVG_H}`}
          className="curve-svg"
          onPointerMove={handlePointerMove}
          onPointerUp={handlePointerUp}
          onPointerLeave={handlePointerUp}
          onDoubleClick={handleAddPoint}
        >
          {[0, 25, 50, 75, 100].map((v) => (
            <g key={v}>
              <line
                x1={toX(v)}
                y1={toY(0)}
                x2={toX(v)}
                y2={toY(100)}
                className="curve-grid"
              />
              <line
                x1={toX(0)}
                y1={toY(v)}
                x2={toX(100)}
                y2={toY(v)}
                className="curve-grid"
              />
            </g>
          ))}
          <line
            x1={toX(0)}
            y1={toY(0)}
            x2={toX(100)}
            y2={toY(100)}
            className="curve-diagonal"
          />
          <path d={pathD} className="curve-line" />
          {draft.map((pt, i) => (
            <circle
              key={`${i}-${pt.logical}`}
              cx={toX(pt.logical)}
              cy={toY(pt.hardware)}
              r={dragIdx === i ? 6.5 : 5}
              className="curve-point"
              onPointerDown={(e) => {
                e.stopPropagation();
                e.currentTarget.setPointerCapture?.(e.pointerId);
                setDragIdx(i);
              }}
              onDoubleClick={(e) => {
                e.stopPropagation();
                removePoint(i);
              }}
            >
              <title>{`${pt.logical}% → ${pt.hardware}%`}</title>
            </circle>
          ))}
          <text x={SVG_W / 2} y={SVG_H - 4} textAnchor="middle" className="curve-axis">
            {t(locale, "curveAxisX")}
          </text>
          <text x={8} y={14} className="curve-axis">
            HW%
          </text>
        </svg>

        <div className="curve-points-list">
          {draft.map((pt, i) => (
            <div className="curve-pt-row" key={i}>
              <span className="curve-pt-idx">#{i + 1}</span>
              <input
                type="number"
                min={0}
                max={100}
                value={pt.logical}
                disabled={i === 0 || i === draft.length - 1}
                onChange={(e) => {
                  const val = Number(e.target.value) || 0;
                  commitPoints(updatePoint(draft, i, val, pt.hardware));
                }}
                style={{ width: 52 }}
              />
              <span>→</span>
              <input
                type="number"
                min={0}
                max={100}
                value={pt.hardware}
                onChange={(e) => {
                  const val = Number(e.target.value) || 0;
                  commitPoints(updatePoint(draft, i, pt.logical, val));
                }}
                style={{ width: 52 }}
              />
              {i > 0 && i < draft.length - 1 ? (
                <button
                  type="button"
                  className="btn-chip"
                  onClick={() => removePoint(i)}
                  title={t(locale, "delete")}
                >
                  ×
                </button>
              ) : (
                <span style={{ width: 22 }} />
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
