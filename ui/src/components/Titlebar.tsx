import React, { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface Props {
  title: string;
}

export const Titlebar: React.FC<Props> = ({ title }) => {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = getCurrentWindow();
    let mounted = true;
    win
      .isMaximized()
      .then((m) => {
        if (mounted) setMaximized(m);
      })
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    win
      .onResized(() => {
        win
          .isMaximized()
          .then((m) => {
            if (mounted) setMaximized(m);
          })
          .catch(() => {});
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, []);

  const handleMinimize = () => {
    getCurrentWindow().minimize().catch(() => {});
  };

  const handleToggleMaximize = () => {
    getCurrentWindow().toggleMaximize().catch(() => {});
  };

  const handleClose = () => {
    getCurrentWindow().close().catch(() => {});
  };

  return (
    <div className="window-titlebar">
      <div
        className="titlebar-drag-region"
        data-tauri-drag-region
        onDoubleClick={handleToggleMaximize}
      />
      <div className="window-title" data-tauri-drag-region>
        <div className="appIcon" style={{ display: "none" }} />
        <div>{title}</div>
      </div>
      <div className="window-controls-container">
        <button
          type="button"
          className="window-icon-bg"
          aria-label="Minimize"
          onClick={handleMinimize}
        >
          <div className="window-icon window-minimize" />
        </button>
        <button
          type="button"
          className="window-icon-bg"
          aria-label={maximized ? "Restore" : "Maximize"}
          onClick={handleToggleMaximize}
        >
          <div
            className={
              "window-icon window-max-restore " +
              (maximized ? "window-unmaximize" : "window-maximize")
            }
          />
        </button>
        <button
          type="button"
          className="window-icon-bg window-close-bg"
          aria-label="Close"
          onClick={handleClose}
        >
          <div className="window-icon window-close" />
        </button>
      </div>
    </div>
  );
};
