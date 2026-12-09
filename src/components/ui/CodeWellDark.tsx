import type { HTMLAttributes, ReactNode } from 'react';

export interface CodeWellDarkProps extends HTMLAttributes<HTMLDivElement> {
  title?: string;
  headerRight?: ReactNode;
  children?: ReactNode;
}

export function CodeWellDark({
  title,
  headerRight,
  className = '',
  children,
  ...rest
}: CodeWellDarkProps) {
  return (
    <div
      data-well-theme="dark"
      className={[
        'overflow-hidden rounded-[var(--radius-card)] border border-border-subtle bg-code-well text-primary',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      {...rest}
    >
      {title || headerRight ? (
        <div className="flex items-center justify-between gap-3 border-b border-border-subtle bg-sidebar px-3 py-2">
          {title ? (
            <span className="text-xs leading-4 font-semibold text-primary">{title}</span>
          ) : (
            <span />
          )}
          {headerRight ? <div className="flex items-center gap-2">{headerRight}</div> : null}
        </div>
      ) : null}
      <div className="font-mono-ops overflow-x-auto p-3 text-xs leading-[18px] text-primary">
        {children}
      </div>
    </div>
  );
}
