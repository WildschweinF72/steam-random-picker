import { useEffect, useState, type ReactNode } from "react";
import type { Multiplayer } from "../types";
import type { Tone } from "../labels";
import logoUrl from "../assets/logo.png";

export function cx(...values: (string | false | null | undefined)[]): string {
  return values.filter(Boolean).join(" ");
}

export function Logo({ size = 16 }: { size?: number }) {
  return (
    <img
      src={logoUrl}
      width={size}
      height={size}
      alt=""
      className="logo"
      draggable={false}
    />
  );
}

export function Spinner({ size = 13 }: { size?: number }) {
  return <span className="spinner" style={{ width: size, height: size }} aria-hidden="true" />;
}

export function Avatar({
  src,
  name,
  size = 24,
}: {
  src?: string | null;
  name: string;
  size?: number;
}) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  const initials = name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");

  return (
    <span className="avatar" style={{ width: size, height: size }}>
      {src && !failed ? (
        <img src={src} alt="" onError={() => setFailed(true)} />
      ) : (
        <span className="avatar__initials" style={{ fontSize: Math.max(9, Math.round(size * 0.34)) }}>
          {initials || "?"}
        </span>
      )}
    </span>
  );
}

export function SteamImage({
  src,
  alt,
  className,
  children,
}: {
  src?: string | null;
  alt: string;
  className?: string;
  children?: ReactNode;
}) {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  if (!src || failed) {
    return (
      <span className={cx(className, "img-fallback")} role="img" aria-label={alt}>
        {children}
      </span>
    );
  }

  return (
    <img
      src={src}
      alt={alt}
      className={className}
      loading="lazy"
      onError={() => setFailed(true)}
    />
  );
}

export function Tag({
  tone = "neutral",
  title,
  children,
}: {
  tone?: Tone;
  title?: string;
  children: ReactNode;
}) {
  return (
    <span className={cx("tag", `tag--${tone}`)} title={title}>
      {children}
    </span>
  );
}

export function Checkbox({
  checked,
  onChange,
  label,
  title,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
  title?: string;
}) {
  return (
    <label className="check" title={title}>
      <input type="checkbox" checked={checked} onChange={(event) => onChange(event.target.checked)} />
      <span className="check__box" aria-hidden="true">
        <svg viewBox="0 0 10 10">
          <path d="M1.6 5.2 3.9 7.4 8.4 2.6" fill="none" stroke="currentColor" strokeWidth="1.7" />
        </svg>
      </span>
      <span className="check__label">{label}</span>
    </label>
  );
}

export function ErrorBox({
  message,
  hint,
  onRetry,
  retryLabel = "Retry",
}: {
  message: string;
  hint?: string | null;
  onRetry?: () => void;
  retryLabel?: string;
}) {
  return (
    <div className="error" role="alert">
      <div className="error__text">
        <p className="error__message">{message}</p>
        {hint && <p className="error__hint">{hint}</p>}
      </div>
      {onRetry && (
        <button type="button" className="btn btn--sm" onClick={onRetry}>
          {retryLabel}
        </button>
      )}
    </div>
  );
}

export function Skeleton({ height = 12, width = "100%" }: { height?: number; width?: string | number }) {
  return <span className="skeleton" style={{ height, width }} />;
}

export function Dot({ on }: { on?: boolean }) {
  return <span className={cx("dot", on && "dot--on")} aria-hidden="true" />;
}

export function ModeTags({
  multiplayer,
  max = 3,
}: {
  multiplayer: Multiplayer;
  max?: number;
}) {
  const labels = multiplayer.labels.slice(0, max);
  return (
    <>
      {labels.map((label) => (
        <Tag key={label} tone="accent">
          {label}
        </Tag>
      ))}
      {multiplayer.shared === false && <Tag>Single-player</Tag>}
      {multiplayer.shared === null && <Tag>Modes unknown</Tag>}
    </>
  );
}

export function formatCount(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

export function formatDate(seconds: number | null | undefined): string {
  if (!seconds) return "—";
  return new Date(seconds * 1000).toLocaleDateString("en-US", {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function formatDateTime(seconds: number | null | undefined): string {
  if (!seconds) return "—";
  return new Date(seconds * 1000).toLocaleString("en-US", {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  });
}
