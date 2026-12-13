import type { ButtonHTMLAttributes } from 'react';

export type SwitchVisualState = 'on' | 'off' | 'disabled';

export interface SwitchProps extends Omit<
  ButtonHTMLAttributes<HTMLButtonElement>,
  'onChange' | 'role'
> {
  checked?: boolean;
  onCheckedChange?: (checked: boolean) => void;
  /** FigCraft Code Connect state shortcut */
  state?: SwitchVisualState;
  accent?: 'status' | 'brand';
  label?: string;
}

export function Switch({
  checked,
  onCheckedChange,
  state,
  accent = 'status',
  disabled,
  label,
  className = '',
  onClick,
  ...rest
}: SwitchProps) {
  const isDisabled = Boolean(disabled || state === 'disabled');
  const isChecked = state ? state === 'on' : Boolean(checked);

  const trackClass = isDisabled
    ? 'bg-disabled-bg border-border-subtle cursor-not-allowed'
    : isChecked
      ? accent === 'brand'
        ? 'bg-brand-accent border-transparent cursor-pointer'
        : 'bg-running-dot border-transparent cursor-pointer'
      : 'bg-track-off border-track-off-border cursor-pointer';

  const knobClass = isDisabled
    ? 'bg-disabled-text'
    : isChecked
      ? 'bg-knob-on translate-x-4 rtl:-translate-x-4'
      : 'bg-knob-off translate-x-0';

  return (
    <button
      type="button"
      role="switch"
      aria-checked={isChecked}
      aria-label={rest['aria-label'] ?? label}
      disabled={isDisabled}
      data-state={isDisabled ? 'disabled' : isChecked ? 'on' : 'off'}
      onClick={(event) => {
        onClick?.(event);
        if (!event.defaultPrevented && !isDisabled) {
          onCheckedChange?.(!isChecked);
        }
      }}
      className={[
        'relative inline-flex h-5 w-9 shrink-0 items-center rounded-[var(--radius-pill)] border p-0.5',
        'transition-colors duration-150 ease-[var(--ease-standard)]',
        trackClass,
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      {...rest}
    >
      <span
        aria-hidden="true"
        className={[
          'pointer-events-none block h-3.5 w-3.5 rounded-full transition-transform duration-150 ease-[var(--ease-standard)]',
          knobClass,
        ].join(' ')}
      />
    </button>
  );
}
