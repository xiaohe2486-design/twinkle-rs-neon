import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { OsdPayload } from "../types";

export const OsdOverlay: React.FC = () => {
  const [payload, setPayload] = useState<OsdPayload | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<OsdPayload>("osd-update", (e) => {
      setPayload(e.payload);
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
    <div className="osd-container">
      {payload.items.length === 0 && payload.notice && (
        <div className="osd-notice">
          <span className="osd-sun" aria-hidden="true">☀</span>
          <span>{payload.notice}</span>
        </div>
      )}

      {payload.items.map((item) => (
        <div className="osd-row" key={item.id}>
          <div className="osd-row-header">
            <span className="osd-sun" aria-hidden="true">☀</span>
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
