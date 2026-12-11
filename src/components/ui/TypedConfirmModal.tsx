import { useEffect, useRef, useState, type ReactNode } from 'react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { ModalBase } from '@/components/ui/ModalBase';
import { MonoChip } from '@/components/ui/MonoChip';
import { useI18n } from '@/lib/useI18n';

export interface TypedConfirmModalProps {
  open?: boolean;
  onClose?: () => void;
  onConfirm?: (typedValue: string) => void;
  title?: string;
  description?: string;
  expectedToken?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  warningNote?: string;
  children?: ReactNode;
}

export function TypedConfirmModal({
  open = true,
  onClose,
  onConfirm,
  title = 'Confirm destructive action',
  description = 'This action cannot be undone automatically.',
  expectedToken = 'RESET MYENV',
  confirmLabel,
  cancelLabel,
  warningNote,
  children,
}: TypedConfirmModalProps) {
  const { t } = useI18n();
  const [typedValue, setTypedValue] = useState('');
  const cancelBtnRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!open) {
      setTypedValue('');
    }
  }, [open, expectedToken]);

  const isExactMatch = typedValue === expectedToken;

  const handleSubmit = () => {
    if (!isExactMatch) return;
    onConfirm?.(typedValue);
    onClose?.();
  };

  return (
    <ModalBase
      open={open}
      onClose={onClose}
      title={title}
      description={description}
      size="sm"
      initialFocusRef={cancelBtnRef}
      footer={
        <>
          <Button ref={cancelBtnRef} variant="outline" onClick={onClose}>
            {cancelLabel ?? t('modal.cancel')}
          </Button>
          <Button
            variant="destructive"
            disabled={!isExactMatch}
            onClick={handleSubmit}
          >
            {confirmLabel ?? t('modal.confirm')}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        {warningNote ? <AlertBanner tone="warning" description={warningNote} /> : null}
        {children}

        <div className="space-y-2">
          <p className="text-xs leading-4 text-muted">
            {t('modal.typeToConfirm', { token: '' })}{' '}
            <MonoChip emphasis="primary">{expectedToken}</MonoChip>
          </p>
          <Input
            label={expectedToken}
            value={typedValue}
            onChange={(event) => setTypedValue(event.target.value)}
            placeholder={t('modal.inputPlaceholder')}
            autoComplete="off"
            spellCheck={false}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && isExactMatch) {
                event.preventDefault();
                handleSubmit();
              }
            }}
          />
        </div>
      </div>
    </ModalBase>
  );
}
