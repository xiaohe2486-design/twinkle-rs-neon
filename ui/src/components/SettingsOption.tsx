import React, { useId, useState } from "react";
import { type Locale, t } from "../i18n";

export const SettingsOptionLabel = React.createContext<string | undefined>(
  undefined
);

interface SettingsOptionProps {
  title?: string;
  description?: string;
  icon?: string;
  content?: React.ReactNode;
  input?: React.ReactNode;
  expandable?: boolean;
  forceExpandable?: boolean;
  startExpanded?: boolean;
  className?: string;
  children?: React.ReactNode;
}

export const SettingsOption: React.FC<SettingsOptionProps> = ({
  title,
  description,
  icon,
  content,
  input,
  expandable,
  forceExpandable = false,
  startExpanded = false,
  className = "",
  children,
}) => {
  const [expanded, setExpanded] = useState(startExpanded);
  const titleId = useId();

  return (
    <div
      className={`settings-option-elem ${className}`}
      data-expandable={expandable ? "true" : undefined}
      data-force-expandable={forceExpandable ? "true" : "false"}
      data-expanded={expanded ? "true" : "false"}
    >
      <div className="parent-panel">
        {icon && <div className="option-icon icon">{icon}</div>}
        <div className="content-area">
          {title && (
            <div id={titleId} className="option-title">
              {title}
            </div>
          )}
          {description && (
            <div className="option-description">{description}</div>
          )}
          {content && <div className="option-elem">{content}</div>}
        </div>
        {input && (
          <div className="input-area">
            <SettingsOptionLabel.Provider value={title ? titleId : undefined}>
              {input}
            </SettingsOptionLabel.Provider>
          </div>
        )}
        {expandable && (
          <button
            type="button"
            className="expand"
            aria-expanded={expanded}
            onClick={() => setExpanded((v) => !v)}
          >
            <div className="icon">&#xE70D;</div>
          </button>
        )}
      </div>
      {children && (
        <div className="settings-option-children">
          <div className="children-inner">{children}</div>
        </div>
      )}
    </div>
  );
};

interface SettingsChildProps {
  title?: string;
  description?: string;
  icon?: string;
  content?: React.ReactNode;
  input?: React.ReactNode;
  className?: string;
  children?: React.ReactNode;
}

export const SettingsChild: React.FC<SettingsChildProps> = ({
  title,
  description,
  icon,
  content,
  input,
  className = "",
  children,
}) => {
  const titleId = useId();
  return (
    <div className={`settings-child-elem ${className}`}>
      <div className="child-panel">
        {icon && <div className="option-icon icon">{icon}</div>}
        <div className="content-area">
          {title && (
            <div id={titleId} className="child-option-title">
              {title}
            </div>
          )}
          {description && (
            <div className="child-option-description">{description}</div>
          )}
          {content && <div className="option-elem">{content}</div>}
          {children && <div className="option-elem">{children}</div>}
        </div>
        {input && (
          <div className="input-area">
            <SettingsOptionLabel.Provider value={title ? titleId : undefined}>
              {input}
            </SettingsOptionLabel.Provider>
          </div>
        )}
      </div>
    </div>
  );
};

interface OfficialToggleProps {
  checked: boolean;
  locale: Locale;
  textSide?: "left" | "right";
  label?: string;
  onChange: (checked: boolean) => void;
}

export const OfficialToggle: React.FC<OfficialToggleProps> = ({
  checked,
  locale,
  textSide = "right",
  label,
  onChange,
}) => (
  <SettingsOptionLabel.Consumer>
    {(labelId) => (
      <label className="inputToggle-generic" data-textside={textSide}>
        <input
          type="checkbox"
          aria-labelledby={label ? undefined : labelId}
          aria-label={label}
          checked={checked}
          data-checked={checked ? "true" : "false"}
          onChange={(e) => onChange(e.target.checked)}
        />
        <span className="text">
          {checked ? t(locale, "onLabel") : t(locale, "offLabel")}
        </span>
      </label>
    )}
  </SettingsOptionLabel.Consumer>
);
