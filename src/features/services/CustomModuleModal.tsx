import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
} from 'react';
import { Plus, ShieldCheck, Terminal, Trash2 } from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { ModalBase } from '@/components/ui/ModalBase';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import {
  extractExecutableBasename,
  isForbiddenShellExecutable,
  servicesUpsertCustomModule,
  type CustomModuleRecord,
  type CustomModuleRunMode,
} from '@/lib/phase4Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface CustomModuleModalProps {
  open: boolean;
  editingModule?: CustomModuleRecord | null;
  onClose: () => void;
  onSaved: (record: CustomModuleRecord) => void;
}

interface ArgRow {
  id: string;
  value: string;
}

interface FieldErrors {
  label?: string;
  executable?: string;
  declaredPort?: string;
  healthcheckUrl?: string;
  sha256Expected?: string;
}

const MODULE_CATEGORIES = [
  'custom',
  'web_server',
  'network',
  'database',
  'cache_queue',
  'local_ai',
] as const;

const SHA256_HEX_RE = /^[0-9a-fA-F]{64}$/;

let argRowSeq = 0;
function makeArgRow(value = ''): ArgRow {
  argRowSeq += 1;
  return { id: `arg-row-${argRowSeq}`, value };
}

function isLoopbackHttpUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
      return false;
    }
    const host = parsed.hostname.toLowerCase();
    return host === '127.0.0.1' || host === 'localhost' || host === '::1' || host === '[::1]';
  } catch {
    return false;
  }
}

export function CustomModuleModal({
  open,
  editingModule = null,
  onClose,
  onSaved,
}: CustomModuleModalProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  const formId = useId();
  const categorySelectId = useId();
  const labelInputRef = useRef<HTMLInputElement | null>(null);
  const executableInputRef = useRef<HTMLInputElement | null>(null);
  const portInputRef = useRef<HTMLInputElement | null>(null);
  const healthcheckInputRef = useRef<HTMLInputElement | null>(null);
  const sha256InputRef = useRef<HTMLInputElement | null>(null);

  const [label, setLabel] = useState('');
  const [category, setCategory] = useState<string>('custom');
  const [runMode, setRunMode] = useState<CustomModuleRunMode>('daemon');
  const [executable, setExecutable] = useState('');
  const [argRows, setArgRows] = useState<ArgRow[]>([makeArgRow('')]);
  const [workingDir, setWorkingDir] = useState('');
  const [declaredPortText, setDeclaredPortText] = useState('');
  const [healthcheckUrl, setHealthcheckUrl] = useState('');
  const [sha256Expected, setSha256Expected] = useState('');
  const [isTray, setIsTray] = useState(true);

  const [fieldErrors, setFieldErrors] = useState<FieldErrors>({});
  const [submitError, setSubmitError] = useState<{ code: string; message: string } | null>(
    null,
  );
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (!open) return;

    if (editingModule) {
      setLabel(editingModule.label);
      setCategory(editingModule.category || 'custom');
      setRunMode(editingModule.runMode);
      setExecutable(editingModule.executable);
      setArgRows(
        editingModule.args.length > 0
          ? editingModule.args.map((arg) => makeArgRow(arg))
          : [makeArgRow('')],
      );
      setWorkingDir(editingModule.workingDir ?? '');
      setDeclaredPortText(
        editingModule.declaredPort ? String(editingModule.declaredPort) : '',
      );
      setHealthcheckUrl(editingModule.healthcheckUrl ?? '');
      setSha256Expected(editingModule.sha256Expected ?? '');
      setIsTray(editingModule.isTray);
    } else {
      setLabel('');
      setCategory('custom');
      setRunMode('daemon');
      setExecutable('');
      setArgRows([makeArgRow('')]);
      setWorkingDir('');
      setDeclaredPortText('');
      setHealthcheckUrl('');
      setSha256Expected('');
      setIsTray(true);
    }

    setFieldErrors({});
    setSubmitError(null);
  }, [open, editingModule]);

  const validateSingleField = (field: keyof FieldErrors): string | undefined => {
    if (field === 'label') {
      if (!label.trim()) return t('customModules.modal.errLabelRequired');
      return undefined;
    }

    if (field === 'executable') {
      const trimmed = executable.trim();
      if (!trimmed) return t('customModules.modal.errExecutableRequired');
      if (isForbiddenShellExecutable(trimmed)) {
        return t('customModules.modal.errShellForbidden', {
          name: extractExecutableBasename(trimmed),
        });
      }
      return undefined;
    }

    if (field === 'declaredPort') {
      const trimmed = declaredPortText.trim();
      if (!trimmed) return undefined;
      if (!/^\d+$/.test(trimmed)) return t('customModules.modal.errPortInvalid');
      const parsed = Number.parseInt(trimmed, 10);
      if (parsed < 1 || parsed > 65535) return t('customModules.modal.errPortInvalid');
      return undefined;
    }

    if (field === 'healthcheckUrl') {
      const trimmed = healthcheckUrl.trim();
      if (!trimmed) return undefined;
      if (!isLoopbackHttpUrl(trimmed)) {
        return t('customModules.modal.errHealthcheckLoopback');
      }
      return undefined;
    }

    if (field === 'sha256Expected') {
      const trimmed = sha256Expected.trim();
      if (!trimmed) return undefined;
      if (!SHA256_HEX_RE.test(trimmed)) {
        return t('customModules.modal.errSha256Invalid');
      }
      return undefined;
    }

    return undefined;
  };

  const handleFieldBlur = (field: keyof FieldErrors) => {
    const err = validateSingleField(field);
    setFieldErrors((prev) => ({ ...prev, [field]: err }));
  };

  const validateAll = (): boolean => {
    const errors: FieldErrors = {
      label: validateSingleField('label'),
      executable: validateSingleField('executable'),
      declaredPort: validateSingleField('declaredPort'),
      healthcheckUrl: validateSingleField('healthcheckUrl'),
      sha256Expected: validateSingleField('sha256Expected'),
    };
    setFieldErrors(errors);

    if (errors.label) {
      labelInputRef.current?.focus();
      return false;
    }
    if (errors.executable) {
      executableInputRef.current?.focus();
      return false;
    }
    if (errors.declaredPort) {
      portInputRef.current?.focus();
      return false;
    }
    if (errors.healthcheckUrl) {
      healthcheckInputRef.current?.focus();
      return false;
    }
    if (errors.sha256Expected) {
      sha256InputRef.current?.focus();
      return false;
    }
    return true;
  };

  const handleAddArg = () => {
    setArgRows((prev) => [...prev, makeArgRow('')]);
  };

  const handleArgChange = (id: string, value: string) => {
    setArgRows((prev) => prev.map((row) => (row.id === id ? { ...row, value } : row)));
  };

  const handleRemoveArg = (id: string) => {
    setArgRows((prev) => {
      const next = prev.filter((row) => row.id !== id);
      return next.length > 0 ? next : [makeArgRow('')];
    });
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    setSubmitError(null);

    if (!validateAll()) {
      return;
    }

    const cleanedArgs = argRows
      .map((row) => row.value.trim())
      .filter((arg) => arg.length > 0);
    const parsedPort = declaredPortText.trim()
      ? Number.parseInt(declaredPortText.trim(), 10)
      : null;

    setSubmitting(true);
    const res = await servicesUpsertCustomModule({
      id: editingModule?.id ?? null,
      label: label.trim(),
      category,
      runMode,
      isTray,
      executable: executable.trim(),
      args: cleanedArgs,
      workingDir: workingDir.trim() || null,
      declaredPort: parsedPort,
      healthcheckUrl: healthcheckUrl.trim() || null,
      sha256Expected: sha256Expected.trim() || null,
      configPaths: editingModule?.configPaths ?? [],
      logPaths: editingModule?.logPaths ?? [],
    });
    setSubmitting(false);

    if (!res.ok) {
      setSubmitError({
        code: res.error.code,
        message: res.error.message,
      });
      return;
    }

    addToast({
      tone: 'success',
      title: t('customModules.savedToastTitle'),
      description: t('customModules.savedToastDesc', { label: res.data.label }),
    });
    onSaved(res.data);
    onClose();
  };

  const nonEmptyArgs = argRows
    .map((row) => row.value.trim())
    .filter((arg) => arg.length > 0);
  const isEditing = Boolean(editingModule);

  return (
    <ModalBase
      open={open}
      onClose={onClose}
      title={
        isEditing
          ? t('customModules.modal.editTitle')
          : t('customModules.modal.createTitle')
      }
      description={t('customModules.modal.description')}
      size="lg"
      initialFocusRef={labelInputRef}
      footer={
        <>
          <Button variant="outline" onClick={onClose} disabled={submitting}>
            {t('modal.cancel')}
          </Button>
          <Button
            type="submit"
            form={formId}
            variant="primary"
            disabled={submitting}
            data-testid="custom-module-submit-btn"
          >
            {submitting
              ? t('customModules.modal.saving')
              : isEditing
                ? t('customModules.modal.saveEdit')
                : t('customModules.modal.saveCreate')}
          </Button>
        </>
      }
    >
      <form
        id={formId}
        onSubmit={(event) => {
          void handleSubmit(event);
        }}
        noValidate
        className="space-y-4"
        data-testid="custom-module-form"
      >
        <AlertBanner
          tone="info"
          title={t('customModules.modal.securityNoticeTitle')}
          description={t('customModules.modal.securityNoticeDesc')}
          data-testid="custom-module-security-banner"
        />

        {submitError ? (
          <AlertBanner
            tone="error"
            code={submitError.code}
            title={
              isEditing
                ? t('customModules.modal.editTitle')
                : t('customModules.modal.createTitle')
            }
            description={submitError.message}
            data-testid="custom-module-submit-error"
          />
        ) : null}

        {/* Label & Category */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="flex flex-col">
            <label
              htmlFor={`${formId}-label`}
              className="mb-2 text-xs leading-4 font-medium text-primary"
            >
              {t('customModules.modal.labelField')} <span aria-hidden="true">*</span>
            </label>
            <input
              ref={labelInputRef}
              id={`${formId}-label`}
              name="label"
              type="text"
              value={label}
              required
              placeholder={t('customModules.modal.labelPlaceholder')}
              aria-invalid={fieldErrors.label ? 'true' : undefined}
              aria-describedby={fieldErrors.label ? `${formId}-label-err` : undefined}
              data-testid="custom-module-label-input"
              onBlur={() => handleFieldBlur('label')}
              onChange={(event) => {
                setLabel(event.target.value);
                if (fieldErrors.label) {
                  setFieldErrors((prev) => ({ ...prev, label: undefined }));
                }
              }}
              className={[
                'h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
                'transition-colors duration-150 ease-[var(--ease-standard)] placeholder:text-muted',
                fieldErrors.label
                  ? 'border-error-text bg-surface text-primary'
                  : 'border-border-strong bg-surface text-primary focus:border-brand-accent',
              ].join(' ')}
            />
            {fieldErrors.label ? (
              <p
                id={`${formId}-label-err`}
                role="alert"
                className="mt-1.5 text-xs leading-4 font-medium text-error-text"
              >
                {fieldErrors.label}
              </p>
            ) : null}
          </div>

          <div className="flex flex-col">
            <label
              htmlFor={categorySelectId}
              className="mb-2 text-xs leading-4 font-medium text-primary"
            >
              {t('customModules.modal.categoryField')}
            </label>
            <select
              id={categorySelectId}
              name="category"
              value={category}
              data-testid="custom-module-category-select"
              onChange={(event) => setCategory(event.target.value)}
              className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
            >
              {MODULE_CATEGORIES.map((cat) => (
                <option key={cat} value={cat}>
                  {t(`customModules.modal.categories.${cat}`)}
                </option>
              ))}
            </select>
          </div>
        </div>

        {/* Run Mode (2 mutually exclusive options -> accessible radio group) */}
        <fieldset className="space-y-2">
          <legend className="text-xs leading-4 font-medium text-primary">
            {t('customModules.modal.runModeField')}
          </legend>
          <div
            role="radiogroup"
            aria-label={t('customModules.modal.runModeField')}
            className="grid grid-cols-1 gap-2 sm:grid-cols-2"
          >
            {(
              [
                {
                  id: 'daemon',
                  title: t('customModules.modal.runModeDaemon'),
                  hint: t('customModules.modal.runModeDaemonHint'),
                },
                {
                  id: 'oneshot',
                  title: t('customModules.modal.runModeOneshot'),
                  hint: t('customModules.modal.runModeOneshotHint'),
                },
              ] as const
            ).map((opt) => {
              const selected = runMode === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  data-testid={`custom-module-mode-${opt.id}`}
                  onClick={() => setRunMode(opt.id)}
                  className={[
                    'flex flex-col items-start gap-0.5 rounded-[var(--radius-control)] border px-3 py-2 text-start cursor-pointer',
                    'transition-colors duration-150 ease-[var(--ease-standard)]',
                    selected
                      ? 'border-brand-accent bg-brand-wash text-primary'
                      : 'border-border-strong bg-surface text-muted hover:bg-hover hover:text-primary',
                  ].join(' ')}
                >
                  <span className="text-xs font-semibold text-primary">{opt.title}</span>
                  <span className="text-xs leading-4 text-muted">{opt.hint}</span>
                </button>
              );
            })}
          </div>
        </fieldset>

        {/* Direct Executable Path (separate from Arguments[]) */}
        <div className="flex flex-col">
          <label
            htmlFor={`${formId}-executable`}
            className="mb-2 text-xs leading-4 font-medium text-primary"
          >
            {t('customModules.modal.executableField')} <span aria-hidden="true">*</span>
          </label>
          <input
            ref={executableInputRef}
            id={`${formId}-executable`}
            name="executable"
            type="text"
            dir="ltr"
            value={executable}
            required
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="none"
            spellCheck={false}
            placeholder={t('customModules.modal.executablePlaceholder')}
            aria-invalid={fieldErrors.executable ? 'true' : undefined}
            aria-describedby={`${formId}-executable-msg`}
            data-testid="custom-module-executable-input"
            onBlur={() => handleFieldBlur('executable')}
            onChange={(event) => {
              setExecutable(event.target.value);
              if (fieldErrors.executable) {
                setFieldErrors((prev) => ({ ...prev, executable: undefined }));
              }
            }}
            className={[
              'font-mono-ops h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
              'transition-colors duration-150 ease-[var(--ease-standard)] placeholder:text-muted',
              fieldErrors.executable
                ? 'border-error-text bg-surface text-primary'
                : 'border-border-strong bg-surface text-primary focus:border-brand-accent',
            ].join(' ')}
          />
          {fieldErrors.executable ? (
            <p
              id={`${formId}-executable-msg`}
              role="alert"
              className="mt-1.5 text-xs leading-4 font-medium text-error-text"
            >
              {fieldErrors.executable}
            </p>
          ) : (
            <p id={`${formId}-executable-msg`} className="mt-1.5 text-xs leading-4 text-muted">
              {t('customModules.modal.executableHelper')}
            </p>
          )}
        </div>

        {/* Dynamic Arguments[] Builder (NEVER a single shell command string) */}
        <fieldset
          className="space-y-2 rounded-[var(--radius-control)] border border-border-subtle bg-surface p-3"
          data-testid="custom-module-args-builder"
        >
          <legend className="flex items-center gap-1.5 px-1 text-xs leading-4 font-semibold text-primary">
            <Terminal className="h-3.5 w-3.5 text-brand-accent" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('customModules.modal.argsLegend')}</span>
          </legend>

          <p className="text-xs leading-4 text-muted">
            {t('customModules.modal.argsHelper')}
          </p>

          <div className="space-y-2">
            {argRows.map((row, index) => (
              <div key={row.id} className="flex items-center gap-2">
                <MonoChip>argv[{index + 1}]</MonoChip>
                <input
                  type="text"
                  name={`arg-${index}`}
                  dir="ltr"
                  value={row.value}
                  autoComplete="off"
                  autoCorrect="off"
                  autoCapitalize="none"
                  spellCheck={false}
                  aria-label={t('customModules.modal.argRowLabel', { index: index + 1 })}
                  placeholder={t('customModules.modal.argPlaceholder')}
                  data-testid={`custom-module-arg-input-${index}`}
                  onChange={(event) => handleArgChange(row.id, event.target.value)}
                  className="font-mono-ops h-8 min-w-0 flex-1 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary placeholder:text-muted focus:border-brand-accent"
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  aria-label={t('customModules.modal.removeArg', { index: index + 1 })}
                  data-testid={`custom-module-remove-arg-${index}`}
                  onClick={() => handleRemoveArg(row.id)}
                >
                  <Trash2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                </Button>
              </div>
            ))}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={handleAddArg}
              data-testid="custom-module-add-arg-btn"
            >
              <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('customModules.modal.addArg')}</span>
            </Button>

            {executable.trim() ? (
              <div className="flex flex-wrap items-center gap-1 text-xs text-muted">
                <span>{t('customModules.modal.argvPreviewTitle')}:</span>
                <MonoChip emphasis="primary">
                  {extractExecutableBasename(executable)}
                </MonoChip>
                {nonEmptyArgs.map((arg, idx) => (
                  <MonoChip key={`${idx}-${arg}`}>{arg}</MonoChip>
                ))}
              </div>
            ) : null}
          </div>
        </fieldset>

        {/* Working Directory & Declared Port */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <Input
            id={`${formId}-workdir`}
            name="workingDir"
            dir="ltr"
            label={t('customModules.modal.workingDirField')}
            value={workingDir}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="none"
            spellCheck={false}
            placeholder={t('customModules.modal.workingDirPlaceholder')}
            className="font-mono-ops"
            data-testid="custom-module-workdir-input"
            onChange={(event) => setWorkingDir(event.target.value)}
          />

          <div className="flex flex-col">
            <label
              htmlFor={`${formId}-port`}
              className="mb-2 text-xs leading-4 font-medium text-primary"
            >
              {t('customModules.modal.portField')}
            </label>
            <input
              ref={portInputRef}
              id={`${formId}-port`}
              name="declaredPort"
              type="text"
              inputMode="numeric"
              dir="ltr"
              value={declaredPortText}
              autoComplete="off"
              spellCheck={false}
              placeholder={t('customModules.modal.portPlaceholder')}
              aria-invalid={fieldErrors.declaredPort ? 'true' : undefined}
              aria-describedby={`${formId}-port-msg`}
              data-testid="custom-module-port-input"
              onBlur={() => handleFieldBlur('declaredPort')}
              onChange={(event) => {
                setDeclaredPortText(event.target.value);
                if (fieldErrors.declaredPort) {
                  setFieldErrors((prev) => ({ ...prev, declaredPort: undefined }));
                }
              }}
              className={[
                'font-mono-ops h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
                'transition-colors duration-150 ease-[var(--ease-standard)] placeholder:text-muted',
                fieldErrors.declaredPort
                  ? 'border-error-text bg-surface text-primary'
                  : 'border-border-strong bg-surface text-primary focus:border-brand-accent',
              ].join(' ')}
            />
            {fieldErrors.declaredPort ? (
              <p
                id={`${formId}-port-msg`}
                role="alert"
                className="mt-1.5 text-xs leading-4 font-medium text-error-text"
              >
                {fieldErrors.declaredPort}
              </p>
            ) : (
              <p id={`${formId}-port-msg`} className="mt-1.5 text-xs leading-4 text-muted">
                {t('customModules.modal.portHelper')}
              </p>
            )}
          </div>
        </div>

        {/* Healthcheck URL & Expected SHA-256 */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="flex flex-col">
            <label
              htmlFor={`${formId}-healthcheck`}
              className="mb-2 text-xs leading-4 font-medium text-primary"
            >
              {t('customModules.modal.healthcheckField')}
            </label>
            <input
              ref={healthcheckInputRef}
              id={`${formId}-healthcheck`}
              name="healthcheckUrl"
              type="url"
              dir="ltr"
              value={healthcheckUrl}
              autoComplete="off"
              autoCorrect="off"
              autoCapitalize="none"
              spellCheck={false}
              placeholder={t('customModules.modal.healthcheckPlaceholder')}
              aria-invalid={fieldErrors.healthcheckUrl ? 'true' : undefined}
              aria-describedby={
                fieldErrors.healthcheckUrl ? `${formId}-healthcheck-err` : undefined
              }
              data-testid="custom-module-healthcheck-input"
              onBlur={() => handleFieldBlur('healthcheckUrl')}
              onChange={(event) => {
                setHealthcheckUrl(event.target.value);
                if (fieldErrors.healthcheckUrl) {
                  setFieldErrors((prev) => ({ ...prev, healthcheckUrl: undefined }));
                }
              }}
              className={[
                'font-mono-ops h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
                'transition-colors duration-150 ease-[var(--ease-standard)] placeholder:text-muted',
                fieldErrors.healthcheckUrl
                  ? 'border-error-text bg-surface text-primary'
                  : 'border-border-strong bg-surface text-primary focus:border-brand-accent',
              ].join(' ')}
            />
            {fieldErrors.healthcheckUrl ? (
              <p
                id={`${formId}-healthcheck-err`}
                role="alert"
                className="mt-1.5 text-xs leading-4 font-medium text-error-text"
              >
                {fieldErrors.healthcheckUrl}
              </p>
            ) : null}
          </div>

          <div className="flex flex-col">
            <label
              htmlFor={`${formId}-sha256`}
              className="mb-2 flex items-center gap-1.5 text-xs leading-4 font-medium text-primary"
            >
              <ShieldCheck
                className="h-3.5 w-3.5 text-running-text"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <span>{t('customModules.modal.sha256Field')}</span>
            </label>
            <input
              ref={sha256InputRef}
              id={`${formId}-sha256`}
              name="sha256Expected"
              type="text"
              dir="ltr"
              value={sha256Expected}
              autoComplete="off"
              autoCorrect="off"
              autoCapitalize="none"
              spellCheck={false}
              placeholder={t('customModules.modal.sha256Placeholder')}
              aria-invalid={fieldErrors.sha256Expected ? 'true' : undefined}
              aria-describedby={`${formId}-sha256-msg`}
              data-testid="custom-module-sha256-input"
              onBlur={() => handleFieldBlur('sha256Expected')}
              onChange={(event) => {
                setSha256Expected(event.target.value);
                if (fieldErrors.sha256Expected) {
                  setFieldErrors((prev) => ({ ...prev, sha256Expected: undefined }));
                }
              }}
              className={[
                'font-mono-ops h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
                'transition-colors duration-150 ease-[var(--ease-standard)] placeholder:text-muted',
                fieldErrors.sha256Expected
                  ? 'border-error-text bg-surface text-primary'
                  : 'border-border-strong bg-surface text-primary focus:border-brand-accent',
              ].join(' ')}
            />
            {fieldErrors.sha256Expected ? (
              <p
                id={`${formId}-sha256-msg`}
                role="alert"
                className="mt-1.5 text-xs leading-4 font-medium text-error-text"
              >
                {fieldErrors.sha256Expected}
              </p>
            ) : (
              <p id={`${formId}-sha256-msg`} className="mt-1.5 text-xs leading-4 text-muted">
                {t('customModules.modal.sha256Helper')}
              </p>
            )}
          </div>
        </div>

        {/* Show in System Tray Switch */}
        <div className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2.5">
          <div className="min-w-0">
            <p className="text-[13px] font-semibold text-primary">
              {t('customModules.modal.showInTrayLabel')}
            </p>
            <p className="text-xs leading-4 text-muted">
              {t('customModules.modal.showInTrayDesc')}
            </p>
          </div>
          <Switch
            accent="brand"
            checked={isTray}
            onCheckedChange={setIsTray}
            label={t('customModules.modal.showInTrayLabel')}
            data-testid="custom-module-tray-switch"
          />
        </div>
      </form>
    </ModalBase>
  );
}
