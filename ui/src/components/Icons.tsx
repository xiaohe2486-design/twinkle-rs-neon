import React from "react";
import type { TrayIconStyle } from "../types";

interface IconProps {
  size?: number;
  className?: string;
}

export const SunIcon: React.FC<IconProps> = ({ size = 16, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    className={className}
    aria-hidden="true"
  >
    <circle cx="10" cy="10" r="3.6" fill="currentColor" />
    <path
      d="M10 2.2v1.9M10 15.9v1.9M2.2 10h1.9M15.9 10h1.9M4.48 4.48l1.35 1.35M14.17 14.17l1.35 1.35M15.52 4.48l-1.35 1.35M5.83 14.17l-1.35 1.35"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
    />
  </svg>
);

export const LinkIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    className={className}
    aria-hidden="true"
  >
    <path
      d="M8.5 11.5a3.5 3.5 0 0 0 5 0l2.2-2.2a3.5 3.5 0 0 0-5-5L9.4 5.6M11.5 8.5a3.5 3.5 0 0 0-5 0L4.3 10.7a3.5 3.5 0 0 0 5 5l1.3-1.3"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);

export const RefreshIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    className={className}
    aria-hidden="true"
  >
    <path
      d="M16.2 10a6.2 6.2 0 1 1-1.8-4.4M16.2 3.8v3.4h-3.4"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);

export const SettingsIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    className={className}
    aria-hidden="true"
  >
    <circle cx="10" cy="10" r="2.7" stroke="currentColor" strokeWidth="1.6" />
    <path
      d="M10 2.5l1.2 1.9 2.2-.2.6 2.1 2 1-.6 2.1 1.2 1.9-1.8 1.3.1 2.2-2.1.7-1.1 1.9L10 16.5l-1.7.9-1.1-1.9-2.1-.7.1-2.2-1.8-1.3 1.2-1.9-.6-2.1 2-1 .6-2.1 2.2.2L10 2.5z"
      stroke="currentColor"
      strokeWidth="1.25"
      strokeLinejoin="round"
    />
  </svg>
);

export const PowerIcon: React.FC<IconProps> = ({ size = 14, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    className={className}
    aria-hidden="true"
  >
    <path
      d="M10 2.8v6.2M6.1 4.9a6.4 6.4 0 1 0 7.8 0"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
    />
  </svg>
);

export const SlidersIcon: React.FC<IconProps> = ({ size = 13, className }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 20 20"
    fill="none"
    className={className}
    aria-hidden="true"
  >
    <path
      d="M3 6h8M15 6h2M3 14h2M9 14h8"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
    />
    <circle cx="13" cy="6" r="2" stroke="currentColor" strokeWidth="1.5" />
    <circle cx="7" cy="14" r="2" stroke="currentColor" strokeWidth="1.5" />
  </svg>
);

export const TrayIconPreview: React.FC<{ style: TrayIconStyle; size?: number }> = ({
  style,
  size = 20,
}) => {
  if (style === "default" || style === "adaptive_sun") {
    return (
      <span style={{ color: style === "default" ? "#ffecb3" : "currentColor", display: "inline-flex" }}>
        <SunIcon size={size} />
      </span>
    );
  }
  if (style === "contrast") {
    return (
      <svg width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden="true">
        <circle cx="10" cy="10" r="7" stroke="currentColor" strokeWidth="1.6" />
        <path d="M10 3a7 7 0 0 1 0 14V3z" fill="currentColor" />
      </svg>
    );
  }
  if (style === "moon") {
    return (
      <svg width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden="true">
        <path
          d="M15.8 12.6A6.5 6.5 0 0 1 7.4 4.2a6.6 6.6 0 1 0 8.4 8.4z"
          fill="currentColor"
        />
      </svg>
    );
  }
  return (
    <svg width={size} height={size} viewBox="0 0 20 20" fill="none" aria-hidden="true">
      <circle cx="10" cy="10" r="4.1" stroke="currentColor" strokeWidth="1.5" />
      <path
        d="M10 2.2v1.6M10 16.2v1.6M2.2 10h1.6M16.2 10h1.6M4.5 4.5l1.1 1.1M14.4 14.4l1.1 1.1M15.5 4.5l-1.1 1.1M5.6 14.4l-1.1 1.1"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
    </svg>
  );
};
