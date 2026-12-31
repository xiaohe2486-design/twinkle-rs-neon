import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { OsdPayload } from "../types";
import { SunIcon } from "./Icons";

export const OsdOverlay: React.FC = () => {
  const [payload, setPayload] = useState<OsdPayload | null>(null);
  const [seq, setSeq] = useState(0);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<OsdPayload>("osd-update", (e) => {
      setPayload(e.payload);
      setSeq((s) => s + 1);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
    };
  }, []);

  if (!payload) {
    return null;
  }

  return (
    <div className="osd-container osd-enter" key={seq}>
      {payload.items.length === 0 && payload.notice && (
        <div className="osd-notice">
          <SunIcon size={15} className="osd-sun" />
          <span>{payload.notice}</span>
        </div>
      )}

      {payload.items.map((item) => (
        <div className="osd-row" key={item.id}>
          <div className="osd-row-header">
            <SunIcon size={14} className="osd-sun" />
            <span className="osd-name">{item.name}</span>
            {item.hdr_enabled && <span className="osd-badge">HDR/SDR</span>}
            <span className="osd-pct">{item.brightness}%</span>
          </div>
          <div className="osd-track">
            <div
              className="osd-fill"
              style={{ width: `${Math.max(0, Math.min(100, item.brightness))}%` }}
            />
          </div>
        </div>
      ))}
    </div>
  );
};
