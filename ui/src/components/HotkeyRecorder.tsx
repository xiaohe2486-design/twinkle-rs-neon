import React, { useEffect, useState } from "react";
import { type Locale, t } from "../i18n";

interface Props {
  value: string;
  locale: Locale;
  onCommit: (accelerator: string) => void;
}

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta"]);

function normalizeKeyToken(e: KeyboardEvent): string | null {
  const code = e.code;
  if (code.startsWith("Key") && code.length === 4) {
    return code.slice(3).toUpperCase();
  }
  if (code.startsWith("Digit") && code.length === 6) {
    return code.slice(5);
  }
  if (/^F([1-9]|1\d|2[0-4])$/.test(code)) {
    return code;
  }
  const map: Record<string, string> = {
    ArrowUp: "Up",
    ArrowDown: "Down",
    ArrowLeft: "Left",
    ArrowRight: "Right",
    Space: "Space",
    Enter: "Enter",
    Tab: "Tab",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
    Insert: "Insert",
    Delete: "Delete",
    Minus: "-",
    Equal: "=",
    BracketLeft: "[",
    BracketRight: "]",
    Backslash: "\\",
    Semicolon: ";",
    Quote: "'",
    Comma: ",",
    Period: ".",
    Slash: "/",
    Backquote: "`",
  };
  if (map[code]) return map[code];
  if (e.key.length === 1 && e.key !== " ") {
    return e.key.toUpperCase();
  }
  return null;
}

export const HotkeyRecorder: React.FC<Props> = ({ value, locale, onCommit }) => {
  const [recording, setRecording] = useState(false);
  const [manual, setManual] = useState(false);
  const [draft, setDraft] = useState(value);

  useEffect(() => {
    setDraft(value);
  }, [value]);

  useEffect(() => {
    if (!recording) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();

      if (e.key === "Escape") {
        setRecording(false);
        return;
      }
      if (e.key === "Backspace" && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
        setRecording(false);
        setDraft("");
        onCommit("");
        return;
      }
      if (MODIFIER_KEYS.has(e.key)) {
        return;
      }

      const token = normalizeKeyToken(e);
      if (!token) return;
      const parts: string[] = [];
      if (e.ctrlKey) parts.push("Ctrl");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");
      if (e.metaKey) parts.push("Super");
      parts.push(token);
      const accel = parts.join("+");
      setRecording(false);
      setDraft(accel);
      onCommit(accel);
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recording, onCommit]);

  const commitManual = () => {
    const clean = draft.trim();
    setManual(false);
    if (clean !== value) {
      onCommit(clean);
    }
  };

  if (manual) {
    return (
      <div className="hotkey-manual">
        <input
          type="text"
          value={draft}
          autoFocus
          placeholder={t(locale, "hotkeyPlaceholder")}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commitManual}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              commitManual();
            } else if (e.key === "Escape") {
              setDraft(value);
              setManual(false);
            }
          }}
          style={{ width: 132 }}
        />
      </div>
    );
  }

  return (
    <div className="hotkey-recorder-wrap">
      <button
        type="button"
        className={`hotkey-recorder ${recording ? "recording" : ""}`}
        onClick={() => setRecording((r) => !r)}
        title={t(locale, "hotkeyRecordHint")}
      >
        {recording
          ? t(locale, "hotkeyPress")
          : value || t(locale, "hotkeyUnset")}
      </button>
      <button
        type="button"
        className="btn-chip"
        onClick={() => {
          setRecording(false);
          setDraft(value);
          setManual(true);
        }}
        title={t(locale, "hotkeyEditManual")}
      >
        ✎
      </button>
    </div>
  );
};
