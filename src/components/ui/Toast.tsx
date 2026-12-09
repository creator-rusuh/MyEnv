import { useCallback, useEffect, useRef, useState } from 'react';
import { AlertCircle, CheckCircle2, RotateCcw, X } from 'lucide-react';
import { Button } from '@/components/ui/Button';
import { MonoChip } from '@/components/ui/MonoChip';
import { isEditableElement, matchesModKey } from '@/lib/shortcuts';
import { useI18n } from '@/lib/useI18n';
import { useAppStore, type ToastTone } from '@/stores/useAppStore';

export const MIN_UNDO_TOAST_DURATION_MS = 8000;

export interface ToastProps {
  tone?: ToastTone;
  title?: string;
  description?: string;
  /** WCAG 2.2 SC 2.2.1: Undo toast defaults to >= 8000ms */
  durationMs?: number;
  /** WCAG 2.2 SC 2.2.1: Pause countdown while hovered or focused */
  pauseOnHover?: boolean;
  onUndo?: () => void;
  onDismiss?: () => void;
  undoLabel?: string;
  dismissLabel?: string;
  bindCtrlZ?: boolean;
  className?: string;
}

const TONE_BORDER: Record<ToastTone, string> = {
  success: 'border-running-border',
  undo: 'border-brand-border',
  error: 'border-error-border',
};

export function Toast({
  tone = 'success',
  title,
  description,
  durationMs,
  pauseOnHover = true,
  onUndo,
  onDismiss,
  undoLabel,
  dismissLabel,
  bindCtrlZ = true,
  className = '',
}: ToastProps) {
  const { t } = useI18n();

  const resolvedDurationMs =
    tone === 'undo'
      ? durationMs === 0
        ? 0
        : Math.max(durationMs ?? MIN_UNDO_TOAST_DURATION_MS, MIN_UNDO_TOAST_DURATION_MS)
      : tone === 'error'
        ? (durationMs ?? 0)
        : (durationMs ?? 5000);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const remainingRef = useRef<number>(resolvedDurationMs);
  const startedAtRef = useRef<number>(Date.now());
  const hoveredRef = useRef<boolean>(false);
  const focusedRef = useRef<boolean>(false);
  const onDismissRef = useRef(onDismiss);
  onDismissRef.current = onDismiss;

  const [isPaused, setIsPaused] = useState(false);

  const clearTimer = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  const startTimer = useCallback(() => {
    clearTimer();
    if (resolvedDurationMs <= 0) return;
    if (hoveredRef.current || focusedRef.current) return;

    const delay = Math.max(0, remainingRef.current);
    startedAtRef.current = Date.now();
    timerRef.current = setTimeout(() => {
      timerRef.current = null;
      remainingRef.current = 0;
      onDismissRef.current?.();
    }, delay);
  }, [clearTimer, resolvedDurationMs]);

  const pauseTimer = useCallback(() => {
    if (timerRef.current !== null) {
      const elapsed = Date.now() - startedAtRef.current;
      remainingRef.current = Math.max(0, remainingRef.current - elapsed);
      clearTimer();
    }
    setIsPaused(true);
  }, [clearTimer]);

  const resumeIfUnpaused = useCallback(() => {
    if (!hoveredRef.current && !focusedRef.current) {
      setIsPaused(false);
      startTimer();
    }
  }, [startTimer]);

  useEffect(() => {
    remainingRef.current = resolvedDurationMs;
    startTimer();
    return () => {
      clearTimer();
    };
  }, [resolvedDurationMs, startTimer, clearTimer]);

  useEffect(() => {
    if (tone !== 'undo' || !onUndo || !bindCtrlZ) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (
        matchesModKey(event) &&
        !event.shiftKey &&
        !event.altKey &&
        event.key.toLowerCase() === 'z'
      ) {
        if (isEditableElement(event.target)) return;
        event.preventDefault();
        onUndo();
        onDismissRef.current?.();
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [tone, onUndo, bindCtrlZ]);

  const Icon = tone === 'error' ? AlertCircle : tone === 'undo' ? RotateCcw : CheckCircle2;
  const iconColor =
    tone === 'error'
      ? 'text-error-text'
      : tone === 'undo'
        ? 'text-brand-text'
        : 'text-running-text';

  const defaultTitle =
    tone === 'error'
      ? 'Action failed'
      : tone === 'undo'
        ? 'Action completed'
        : 'Saved successfully';

  return (
    <div
      ref={containerRef}
      role={tone === 'error' ? 'alert' : 'status'}
      aria-live={tone === 'error' ? 'assertive' : 'polite'}
      data-tone={tone}
      data-duration-ms={resolvedDurationMs}
      data-paused={isPaused ? 'true' : 'false'}
      onMouseEnter={() => {
        if (!pauseOnHover) return;
        hoveredRef.current = true;
        pauseTimer();
      }}
      onMouseLeave={() => {
        if (!pauseOnHover) return;
        hoveredRef.current = false;
        resumeIfUnpaused();
      }}
      onFocus={() => {
        focusedRef.current = true;
        pauseTimer();
      }}
      onBlur={(event) => {
        const nextTarget = event.relatedTarget as Node | null;
        if (nextTarget && containerRef.current?.contains(nextTarget)) {
          return;
        }
        focusedRef.current = false;
        resumeIfUnpaused();
      }}
      className={[
        'pointer-events-auto flex w-full max-w-[380px] items-start gap-3 rounded-[var(--radius-card)] border bg-elevated p-3 text-primary shadow-[var(--shadow-overlay)]',
        TONE_BORDER[tone],
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      <Icon
        className={['mt-0.5 h-4 w-4 shrink-0', iconColor].join(' ')}
        strokeWidth={1.5}
        aria-hidden="true"
      />

      <div className="min-w-0 flex-1 space-y-1">
        <p className="text-[13px] leading-5 font-semibold text-primary">
          {title ?? defaultTitle}
        </p>
        {description ? (
          <p className="text-xs leading-4 text-muted">{description}</p>
        ) : null}

        {tone === 'undo' && onUndo ? (
          <div className="flex items-center gap-2 pt-1">
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                onUndo();
                onDismiss?.();
              }}
            >
              {undoLabel ?? t('toast.undo')}
            </Button>
            <MonoChip asKbd>Ctrl+Z</MonoChip>
          </div>
        ) : null}
      </div>

      <button
        type="button"
        onClick={() => onDismiss?.()}
        aria-label={dismissLabel ?? t('toast.dismiss')}
        className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--radius-chip)] text-muted hover:bg-hover hover:text-primary cursor-pointer"
      >
        <X className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
      </button>
    </div>
  );
}

export function ToastRegion() {
  const toasts = useAppStore((state) => state.toasts);
  const dismissToast = useAppStore((state) => state.dismissToast);

  if (toasts.length === 0) {
    return null;
  }

  return (
    <div
      aria-label="Notifications"
      className="pointer-events-none fixed end-4 bottom-4 z-45 flex w-full max-w-[380px] flex-col gap-2"
    >
      {toasts.map((item) => (
        <Toast
          key={item.id}
          tone={item.tone}
          title={item.title}
          description={item.description}
          durationMs={item.durationMs}
          pauseOnHover
          bindCtrlZ={false}
          onUndo={item.onUndo}
          onDismiss={() => dismissToast(item.id)}
        />
      ))}
    </div>
  );
}
