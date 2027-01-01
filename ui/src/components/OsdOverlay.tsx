import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { OsdPayload } from "../types";

export const OsdOverlay: React.FC = () => {
  const [payload, setPayload] = useState<OsdPayload | null>(null);
  const [seq, setSeq] = useState(0);

  useEffect(() => {
    let mounted = true;
    let unlisten: (() => void) | undefined;
    listen<OsdPayload>("osd-update", (e) => {
      if (!mounted) return;
      setPayload(e.payload);
      setSeq((s) => s + 1);
    }).then((fn) => {
      if (mounted) {
        unlisten = fn;
      } else {
        fn();
      }
    });

    api
      .getOsdPayload()
      .then((initial) => {
        if (mounted && initial) {
          setPayload(initial);
          setSeq((s) => s + 1);
        }
      })
      .catch(() => {});

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, []);

  if (!payload) {
    return null;
  }

  return (
    <div className="osd-container" key={seq}>
      {payload.items.length === 0 && payload.notice && (
        <div className="osd-notice">
          <span className="icon osd-sun">&#xE706;</span>
          <span>{payload.notice}</span>
        </div>
      )}

      {payload.items.map((item) => (
        <div className="osd-row" key={item.id}>
          <div className="osd-row-header">
            <span className="icon osd-sun">&#xE706;</span>
            <span className="osd-name">{item.name}</span>
            {item.hdr_enabled && <span className="osd-badge">HDR</span>}
            <span className="osd-pct">{item.brightness}</span>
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
