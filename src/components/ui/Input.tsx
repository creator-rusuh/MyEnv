import { useId, type InputHTMLAttributes } from 'react';
import { AlertCircle } from 'lucide-react';

export interface InputProps extends InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  invalid?: boolean;
  errorMessage?: string;
  helperText?: string;
  wrapperClassName?: string;
}

export function Input({
  id,
  label,
  invalid = false,
  errorMessage,
  helperText,
  disabled,
  className = '',
  wrapperClassName = '',
  'aria-describedby': ariaDescribedBy,
  ...rest
}: InputProps) {
  const generatedId = useId();
  const inputId = id ?? generatedId;
  const messageId = `${inputId}-message`;
  const hasMessage = Boolean((invalid && errorMessage) || helperText);

  const describedBy = [ariaDescribedBy, hasMessage ? messageId : undefined]
    .filter(Boolean)
    .join(' ');

  return (
    <div className={['flex flex-col', wrapperClassName].filter(Boolean).join(' ')}>
      {label ? (
        <label
          htmlFor={inputId}
          className="mb-2 text-xs leading-4 font-medium text-primary"
        >
          {label}
        </label>
      ) : null}

      <input
        id={inputId}
        disabled={disabled}
        aria-invalid={invalid ? 'true' : undefined}
        aria-describedby={describedBy || undefined}
        data-state={disabled ? 'disabled' : invalid ? 'error' : 'default'}
        className={[
          'h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
          'transition-colors duration-150 ease-[var(--ease-standard)]',
          'placeholder:text-muted',
          disabled
            ? 'bg-disabled text-disabled-text border-border-subtle cursor-not-allowed'
            : invalid
              ? 'bg-surface text-primary border-error-text'
              : 'bg-surface text-primary border-border-strong focus:border-brand-accent',
          className,
        ]
          .filter(Boolean)
          .join(' ')}
        {...rest}
      />

      {invalid && errorMessage ? (
        <p
          id={messageId}
          role="alert"
          className="mt-1.5 inline-flex items-center gap-1.5 text-xs leading-4 font-medium text-error-text"
        >
          <AlertCircle className="h-3.5 w-3.5 shrink-0" strokeWidth={1.5} aria-hidden="true" />
          <span>{errorMessage}</span>
        </p>
      ) : helperText ? (
        <p id={messageId} className="mt-1.5 text-xs leading-4 text-muted">
          {helperText}
        </p>
      ) : null}
    </div>
  );
}
