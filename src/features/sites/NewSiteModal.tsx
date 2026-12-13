import { useId, useRef, useState, type FormEvent } from 'react';
import { AlertTriangle, Database } from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { ModalBase } from '@/components/ui/ModalBase';
import { Switch } from '@/components/ui/Switch';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import {
  sitesCreate,
  type SiteDbChoice,
  type SiteFramework,
  type SiteRecord,
  type SiteType,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface NewSiteModalProps {
  open: boolean;
  onClose: () => void;
  onCreated: (site: SiteRecord) => void;
}

interface FrameworkOption {
  id: SiteFramework;
  label: string;
  siteType: SiteType;
  vendor: VendorKey;
  usesPhp: boolean;
  usesNode: boolean;
}

const FRAMEWORK_OPTIONS: FrameworkOption[] = [
  {
    id: 'laravel',
    label: 'Laravel',
    siteType: 'php',
    vendor: 'laravel',
    usesPhp: true,
    usesNode: true,
  },
  {
    id: 'wordpress',
    label: 'WordPress',
    siteType: 'php',
    vendor: 'wordpress',
    usesPhp: true,
    usesNode: false,
  },
  { id: 'vite', label: 'Vite', siteType: 'node', vendor: 'vite', usesPhp: false, usesNode: true },
  {
    id: 'nextjs',
    label: 'Next.js',
    siteType: 'node',
    vendor: 'nextjs',
    usesPhp: false,
    usesNode: true,
  },
  {
    id: 'node',
    label: 'Node.js',
    siteType: 'node',
    vendor: 'nodejs',
    usesPhp: false,
    usesNode: true,
  },
  { id: 'php', label: 'PHP', siteType: 'php', vendor: 'php', usesPhp: true, usesNode: false },
  {
    id: 'static',
    label: 'Static',
    siteType: 'static',
    vendor: 'nginx',
    usesPhp: false,
    usesNode: false,
  },
  {
    id: 'custom',
    label: 'Custom',
    siteType: 'proxy',
    vendor: 'proxy',
    usesPhp: true,
    usesNode: true,
  },
];

const DB_ENGINE_OPTIONS: Array<{ id: SiteDbChoice; label: string; portHint: string }> = [
  { id: 'mysql', label: 'MySQL', portHint: ':3306' },
  { id: 'mariadb', label: 'MariaDB', portHint: ':3307' },
  { id: 'postgresql', label: 'PostgreSQL', portHint: ':5432' },
  { id: 'sqlite', label: 'SQLite', portHint: 'file' },
  { id: 'none', label: 'None', portHint: 'skip' },
];

const PHP_VERSIONS = ['8.4.5', '8.3.16', '8.2.27'];
const NODE_VERSIONS = ['22.14.0', '20.18.3'];

export function NewSiteModal({ open, onClose, onCreated }: NewSiteModalProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  const formId = useId();
  const phpSelectId = useId();
  const nodeSelectId = useId();
  const domainInputRef = useRef<HTMLInputElement | null>(null);

  const [framework, setFramework] = useState<SiteFramework>('laravel');
  const [domain, setDomain] = useState('');
  const [rootPath, setRootPath] = useState('');
  const [phpVersion, setPhpVersion] = useState('8.4.5');
  const [nodeVersion, setNodeVersion] = useState('22.14.0');
  const [dbEngine, setDbEngine] = useState<SiteDbChoice>('mysql');
  const [dbName, setDbName] = useState('');
  const [sslEnabled, setSslEnabled] = useState(true);

  const [fieldErrors, setFieldErrors] = useState<{
    domain?: string;
    rootPath?: string;
    dbName?: string;
  }>({});
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const selectedFw = FRAMEWORK_OPTIONS.find((fw) => fw.id === framework) ?? FRAMEWORK_OPTIONS[0]!;
  const hasPathSpaces = /\s/.test(rootPath.trim());

  const validateFields = (): boolean => {
    const errors: { domain?: string; rootPath?: string; dbName?: string } = {};
    const trimmedDomain = domain.trim().toLowerCase();
    const trimmedPath = rootPath.trim();
    const trimmedDb = dbName.trim();

    if (!trimmedDomain || !/^[a-z0-9][a-z0-9.-]*\.[a-z]{2,}$/.test(trimmedDomain)) {
      errors.domain = t('sites.modal.errDomainRequired');
    }
    if (!trimmedPath) {
      errors.rootPath = t('sites.modal.errFolderRequired');
    }
    if (dbEngine !== 'none' && trimmedDb && !/^[A-Za-z0-9_-]+$/.test(trimmedDb)) {
      errors.dbName = t('sites.modal.errDbNameInvalid');
    }

    setFieldErrors(errors);
    return Object.keys(errors).length === 0;
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    setSubmitError(null);

    if (!validateFields()) {
      return;
    }

    setSubmitting(true);
    const res = await sitesCreate({
      domain: domain.trim().toLowerCase(),
      rootPath: rootPath.trim(),
      framework: selectedFw.id,
      siteType: selectedFw.siteType,
      phpVersion: selectedFw.usesPhp ? phpVersion : null,
      nodeVersion: selectedFw.usesNode ? nodeVersion : null,
      sslEnabled,
      dbEngine,
      createDatabaseName: dbEngine !== 'none' && dbName.trim() ? dbName.trim() : null,
      scaffoldFiles: false,
    });
    setSubmitting(false);

    if (!res.ok) {
      setSubmitError(`${res.error.code}: ${res.error.message}`);
      return;
    }

    addToast({
      tone: 'success',
      title: t('sites.modal.createdToastTitle'),
      description: t('sites.modal.createdToastDesc', {
        domain: res.data.site.domain,
        engine: res.data.vhostEngine,
      }),
    });

    onCreated(res.data.site);
    setDomain('');
    setRootPath('');
    setDbName('');
    setFieldErrors({});
    setSubmitError(null);
    onClose();
  };

  return (
    <ModalBase
      open={open}
      onClose={onClose}
      title={t('sites.modal.title')}
      description={t('sites.modal.description')}
      size="lg"
      initialFocusRef={domainInputRef}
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
            data-testid="new-site-submit-btn"
          >
            {submitting ? t('sites.modal.creating') : t('sites.modal.createAction')}
          </Button>
        </>
      }
    >
      <form id={formId} onSubmit={(e) => void handleSubmit(e)} noValidate className="space-y-4">
        {submitError ? (
          <AlertBanner tone="error" title={t('sites.modal.title')} description={submitError} />
        ) : null}

        {/* Framework Preset Grid */}
        <fieldset className="space-y-2">
          <legend className="text-xs leading-4 font-medium text-primary">
            {t('sites.modal.frameworkLabel')}
          </legend>
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {FRAMEWORK_OPTIONS.map((fw) => {
              const selected = fw.id === framework;
              return (
                <button
                  key={fw.id}
                  type="button"
                  data-testid={`new-site-fw-${fw.id}`}
                  aria-pressed={selected}
                  onClick={() => setFramework(fw.id)}
                  className={[
                    'flex items-center gap-2 rounded-[var(--radius-control)] border px-2.5 py-2 text-start text-xs font-medium cursor-pointer',
                    'transition-colors duration-150 ease-[var(--ease-standard)]',
                    selected
                      ? 'border-brand-accent bg-brand-wash text-primary font-semibold'
                      : 'border-border-subtle bg-surface text-muted hover:bg-hover hover:text-primary',
                  ].join(' ')}
                >
                  <VendorTile vendor={fw.vendor} size={24} />
                  <span className="truncate">{fw.label}</span>
                </button>
              );
            })}
          </div>
        </fieldset>

        {/* Local Domain & Folder Path */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div>
            <label
              htmlFor={`${formId}-domain`}
              className="mb-2 block text-xs leading-4 font-medium text-primary"
            >
              {t('sites.modal.domainLabel')} <span aria-hidden="true">*</span>
            </label>
            <input
              ref={domainInputRef}
              id={`${formId}-domain`}
              name="domain"
              type="text"
              value={domain}
              required
              autoCorrect="off"
              autoCapitalize="none"
              spellCheck={false}
              placeholder={t('sites.modal.domainPlaceholder')}
              aria-invalid={fieldErrors.domain ? 'true' : undefined}
              aria-describedby={`${formId}-domain-msg`}
              data-testid="new-site-domain-input"
              onChange={(event) => {
                setDomain(event.target.value);
                if (fieldErrors.domain) {
                  setFieldErrors((prev) => ({ ...prev, domain: undefined }));
                }
              }}
              className={[
                'font-mono-ops h-9 w-full rounded-[var(--radius-control)] border px-3 text-[13px] leading-5',
                fieldErrors.domain
                  ? 'border-error-text bg-surface text-primary'
                  : 'border-border-strong bg-surface text-primary focus:border-brand-accent',
              ].join(' ')}
            />
            {fieldErrors.domain ? (
              <p
                id={`${formId}-domain-msg`}
                role="alert"
                className="mt-1.5 text-xs leading-4 font-medium text-error-text"
              >
                {fieldErrors.domain}
              </p>
            ) : (
              <p id={`${formId}-domain-msg`} className="mt-1.5 text-xs leading-4 text-muted">
                {t('sites.modal.domainHelper')}
              </p>
            )}
          </div>

          <div>
            <Input
              id={`${formId}-folder`}
              name="rootPath"
              label={t('sites.modal.folderLabel')}
              value={rootPath}
              required
              autoCorrect="off"
              autoCapitalize="none"
              spellCheck={false}
              placeholder={t('sites.modal.folderPlaceholder')}
              invalid={Boolean(fieldErrors.rootPath)}
              errorMessage={fieldErrors.rootPath}
              data-testid="new-site-folder-input"
              onChange={(event) => {
                setRootPath(event.target.value);
                if (fieldErrors.rootPath) {
                  setFieldErrors((prev) => ({ ...prev, rootPath: undefined }));
                }
              }}
            />
            {hasPathSpaces && !fieldErrors.rootPath ? (
              <p className="mt-1.5 inline-flex items-start gap-1.5 text-xs leading-4 text-warning-text">
                <AlertTriangle
                  className="mt-0.5 h-3.5 w-3.5 shrink-0"
                  strokeWidth={1.5}
                  aria-hidden="true"
                />
                <span>{t('sites.modal.folderSpaceWarning')}</span>
              </p>
            ) : null}
          </div>
        </div>

        {/* PHP & Node Version Selectors */}
        {selectedFw.usesPhp || selectedFw.usesNode ? (
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            {selectedFw.usesPhp ? (
              <div className="flex flex-col">
                <label
                  htmlFor={phpSelectId}
                  className="mb-2 text-xs leading-4 font-medium text-primary"
                >
                  {t('sites.modal.phpVersionLabel')}
                </label>
                <select
                  id={phpSelectId}
                  value={phpVersion}
                  onChange={(event) => setPhpVersion(event.target.value)}
                  className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
                >
                  {PHP_VERSIONS.map((ver) => (
                    <option key={ver} value={ver}>
                      PHP {ver}
                    </option>
                  ))}
                </select>
              </div>
            ) : null}

            {selectedFw.usesNode ? (
              <div className="flex flex-col">
                <label
                  htmlFor={nodeSelectId}
                  className="mb-2 text-xs leading-4 font-medium text-primary"
                >
                  {t('sites.modal.nodeVersionLabel')}
                </label>
                <select
                  id={nodeSelectId}
                  value={nodeVersion}
                  onChange={(event) => setNodeVersion(event.target.value)}
                  className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
                >
                  {NODE_VERSIONS.map((ver) => (
                    <option key={ver} value={ver}>
                      Node {ver}
                    </option>
                  ))}
                </select>
              </div>
            ) : null}
          </div>
        ) : null}

        {/* Interactive Database Engine Picker (NOT static text!) */}
        <fieldset className="space-y-2">
          <legend className="flex items-center gap-1.5 text-xs leading-4 font-medium text-primary">
            <Database
              className="h-3.5 w-3.5 text-brand-accent"
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <span>{t('sites.modal.dbEngineLabel')}</span>
          </legend>
          <div
            role="radiogroup"
            aria-label={t('sites.modal.dbEngineLabel')}
            className="grid grid-cols-2 gap-2 sm:grid-cols-5"
          >
            {DB_ENGINE_OPTIONS.map((opt) => {
              const checked = dbEngine === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={checked}
                  data-testid={`new-site-db-${opt.id}`}
                  onClick={() => setDbEngine(opt.id)}
                  className={[
                    'flex flex-col items-start rounded-[var(--radius-control)] border px-2.5 py-2 text-start text-xs cursor-pointer',
                    'transition-colors duration-150 ease-[var(--ease-standard)]',
                    checked
                      ? 'border-brand-accent bg-brand-wash font-semibold text-primary'
                      : 'border-border-subtle bg-surface font-medium text-muted hover:bg-hover hover:text-primary',
                  ].join(' ')}
                >
                  <span>{opt.label}</span>
                  <span className="font-mono-ops text-xs text-muted">
                    <bdi dir="ltr">{opt.portHint}</bdi>
                  </span>
                </button>
              );
            })}
          </div>

          {dbEngine !== 'none' ? (
            <div className="pt-2">
              <Input
                name="dbName"
                label={t('sites.modal.dbNameLabel')}
                value={dbName}
                autoCorrect="off"
                autoCapitalize="none"
                spellCheck={false}
                placeholder={t('sites.modal.dbNamePlaceholder')}
                invalid={Boolean(fieldErrors.dbName)}
                errorMessage={fieldErrors.dbName}
                data-testid="new-site-dbname-input"
                onChange={(event) => {
                  setDbName(event.target.value);
                  if (fieldErrors.dbName) {
                    setFieldErrors((prev) => ({ ...prev, dbName: undefined }));
                  }
                }}
              />
            </div>
          ) : null}
        </fieldset>

        {/* Local CA HTTPS Switch */}
        <div className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2.5">
          <div className="min-w-0">
            <p className="text-[13px] font-semibold text-primary">{t('sites.modal.sslLabel')}</p>
            <p className="text-xs text-muted">{t('sites.modal.sslDesc')}</p>
          </div>
          <Switch
            accent="brand"
            checked={sslEnabled}
            onCheckedChange={setSslEnabled}
            label={t('sites.modal.sslLabel')}
            data-testid="new-site-ssl-switch"
          />
        </div>
      </form>
    </ModalBase>
  );
}
