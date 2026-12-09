import {
  useEffect,
  useId,
  useRef,
  type ReactNode,
  type RefObject,
} from 'react';
import { X } from 'lucide-react';
import { useI18n } from '@/lib/useI18n';

export type ModalSize = 'sm' | 'md' | 'lg';

export interface ModalBaseProps {
  open?: boolean;
  onClose?: () => void;
  title?: string;
  description?: string;
  size?: ModalSize;
  closeOnEscape?: boolean;
  closeOnBackdrop?: boolean;
  closeLabel?: string;
  initialFocusRef?: RefObject<HTMLElement | null>;
  footer?: ReactNode;
  children?: ReactNode;
  className?: string;
}

const SIZE_CLASSES: Record<ModalSize, string> = {
  sm: 'max-w-[440px]',
  md: 'max-w-[560px]',
  lg: 'max-w-[720px]',
};

const FOCUSABLE_SELECTOR = [
  'button:not([disabled])',
  '[href]',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(', ');

export function ModalBase({
  open = true,
  onClose,
  title = 'Dialog',
  description,
  size = 'md',
  closeOnEscape = true,
  closeOnBackdrop = true,
  closeLabel,
  initialFocusRef,
  footer,
  children,
  className = '',
}: ModalBaseProps) {
  const { t } = useI18n();
  const titleId = useId();
  const descId = useId();
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const scrimRef = useRef<HTMLDivElement | null>(null);
  const pointerDownOnScrimRef = useRef(false);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!open) return;

    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;

    const targetToFocus =
      initialFocusRef?.current ??
      dialogRef.current?.querySelector<HTMLElement>(FOCUSABLE_SELECTOR) ??
      dialogRef.current;

    targetToFocus?.focus();

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && closeOnEscape) {
        event.preventDefault();
        event.stopPropagation();
        onCloseRef.current?.();
        return;
      }

      if (event.key === 'Tab' && dialogRef.current) {
        const focusables = Array.from(
          dialogRef.current.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR),
        );
        if (focusables.length === 0) {
          event.preventDefault();
          return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (!first || !last) return;

        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    document.addEventListener('keydown', handleKeyDown, true);
    return () => {
      document.removeEventListener('keydown', handleKeyDown, true);
      previousFocusRef.current?.focus?.();
    };
  }, [open, closeOnEscape, initialFocusRef]);

  if (!open) {
    return null;
  }

  return (
    <div
      ref={scrimRef}
      data-testid="modal-scrim"
      className="myenv-overlay-scrim myenv-scrim flex items-center justify-center p-4"
      onPointerDown={(event) => {
        pointerDownOnScrimRef.current = event.target === scrimRef.current;
      }}
      onPointerUp={(event) => {
        if (
          closeOnBackdrop &&
          pointerDownOnScrimRef.current &&
          event.target === scrimRef.current
        ) {
          onClose?.();
        }
        pointerDownOnScrimRef.current = false;
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={description ? descId : undefined}
        tabIndex={-1}
        className={[
          'flex max-h-[calc(100dvh-72px)] w-full flex-col overflow-hidden rounded-[var(--radius-card)] border border-border-subtle bg-elevated text-primary shadow-[var(--shadow-overlay)] overscroll-contain',
          SIZE_CLASSES[size],
          className,
        ]
          .filter(Boolean)
          .join(' ')}
      >
        <div className="flex items-start justify-between gap-3 border-b border-border-subtle px-5 py-4">
          <div className="min-w-0 flex-1 space-y-1">
            <h2
              id={titleId}
              className="text-[15px] leading-[22px] font-semibold tracking-[-0.01em] text-primary"
            >
              {title}
            </h2>
            {description ? (
              <p id={descId} className="text-[13px] leading-5 text-muted">
                {description}
              </p>
            ) : null}
          </div>

          <button
            type="button"
            onClick={() => onClose?.()}
            aria-label={closeLabel ?? t('modal.close')}
            className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--radius-control)] text-muted hover:bg-hover hover:text-primary cursor-pointer"
          >
            <X className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
          </button>
        </div>

        <div className="flex-1 overflow-y-auto px-5 py-4 text-[13px] leading-5">
          {children}
        </div>

        {footer ? (
          <div className="flex items-center justify-end gap-2 border-t border-border-subtle bg-sidebar px-5 py-3">
            {footer}
          </div>
        ) : null}
      </div>
    </div>
  );
}
