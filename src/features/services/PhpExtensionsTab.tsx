import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import { Lock, Search, ShieldAlert, ShieldCheck, ShieldOff } from 'lucide-react';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import {
  listPhpExtensions,
  togglePhpExtension,
  type PhpArch,
  type PhpCompiler,
  type PhpExtensionCatalogResponse,
  type PhpExtensionEntry,
  type PhpThreadSafety,
} from '@/lib/phase2Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface PhpExtensionsTabProps {
  version: string;
  availableVersions?: string[];
  onVersionChange?: (version: string) => void;
  onConfigPatched?: (patchedContent: string) => void;
}

function defaultCompilerForVersion(version: string): PhpCompiler {
  return version.startsWith('8.4') ? 'VS17' : 'VS16';
}

export function PhpExtensionsTab({
  version,
  availableVersions = ['8.4.5', '8.3.16'],
  onVersionChange,
  onConfigPatched,
}: PhpExtensionsTabProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const captionId = useId();
  const versionSelectId = useId();

  const [selectedVersion, setSelectedVersion] = useState(version);
  const [threadSafety, setThreadSafety] = useState<PhpThreadSafety>('NTS');
  const [compiler, setCompiler] = useState<PhpCompiler>(() =>
    defaultCompilerForVersion(version),
  );
  const [arch] = useState<PhpArch>('x64');
  const [searchQuery, setSearchQuery] = useState('');
  const [catalog, setCatalog] = useState<PhpExtensionCatalogResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [togglingId, setTogglingId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    setSelectedVersion(version);
    setCompiler(defaultCompilerForVersion(version));
  }, [version]);

  const loadExtensions = useCallback(async () => {
    setLoading(true);
    setErrorMsg(null);
    const res = await listPhpExtensions({
      version: selectedVersion,
      threadSafety,
      compiler,
      arch,
    });
    if (res.ok) {
      setCatalog(res.data);
    } else {
      setErrorMsg(res.error.message);
    }
    setLoading(false);
  }, [selectedVersion, threadSafety, compiler, arch]);

  useEffect(() => {
    void loadExtensions();
  }, [loadExtensions]);

  const filteredExtensions = useMemo(() => {
    const items = catalog?.extensions ?? [];
    const q = searchQuery.trim().toLowerCase();
    if (!q) return items;
    return items.filter(
      (ext) =>
        ext.name.toLowerCase().includes(q) ||
        ext.id.toLowerCase().includes(q) ||
        ext.dllName.toLowerCase().includes(q) ||
        ext.category.toLowerCase().includes(q),
    );
  }, [catalog, searchQuery]);

  const handleToggle = async (ext: PhpExtensionEntry, nextEnabled: boolean) => {
    if (!ext.compatible) return;
    setTogglingId(ext.id);
    const res = await togglePhpExtension({
      version: selectedVersion,
      extensionId: ext.id,
      enabled: nextEnabled,
      threadSafety,
      compiler,
    });
    setTogglingId(null);

    if (res.ok) {
      setCatalog((prev) =>
        prev
          ? {
              ...prev,
              extensions: prev.extensions.map((item) =>
                item.id === ext.id
                  ? { ...item, enabled: res.data.enabled, installed: true }
                  : item,
              ),
            }
          : prev,
      );
      onConfigPatched?.(res.data.patchedContent);
      addToast({
        tone: 'success',
        title: res.data.enabled
          ? t('phpExtensions.enabledToastTitle')
          : t('phpExtensions.disabledToastTitle'),
        description: t('phpExtensions.toggledToastDesc', { dll: res.data.dllName }),
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  return (
    <div className="space-y-4" data-testid="php-extensions-tab">
      {/* Header + Port Bands */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <h3 className="text-[14px] leading-5 font-semibold text-primary">
            {t('phpExtensions.title')}
          </h3>
          <p className="max-w-[68ch] text-xs leading-4 text-muted">
            {t('phpExtensions.subtitle')}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <MonoChip emphasis="primary" data-testid="php-fastcgi-band">
            {t('phpExtensions.fastcgiBand', { port: catalog?.fastcgiPort ?? 9500 })}
          </MonoChip>
          <MonoChip emphasis="primary" data-testid="php-xdebug-band">
            {t('phpExtensions.xdebugBand', { port: catalog?.xdebugPort ?? 9600 })}
          </MonoChip>
        </div>
      </div>

      {/* Strict Compatibility Filter Bar */}
      <div className="grid grid-cols-1 gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 md:grid-cols-12">
        <div className="flex flex-col gap-1 md:col-span-3">
          <label
            htmlFor={versionSelectId}
            className="text-xs leading-4 font-medium text-primary"
          >
            {t('phpExtensions.filterVersion')}
          </label>
          <select
            id={versionSelectId}
            value={selectedVersion}
            data-testid="php-ext-version-select"
            onChange={(event) => {
              const nextVer = event.target.value;
              setSelectedVersion(nextVer);
              setCompiler(defaultCompilerForVersion(nextVer));
              onVersionChange?.(nextVer);
            }}
            className="font-mono-ops h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
          >
            {availableVersions.map((ver) => (
              <option key={ver} value={ver}>
                PHP {ver}
              </option>
            ))}
          </select>
        </div>

        <fieldset className="flex flex-col gap-1 md:col-span-3">
          <legend className="mb-1 text-xs leading-4 font-medium text-primary">
            {t('phpExtensions.filterThreadSafety')}
          </legend>
          <div className="inline-flex items-center gap-1">
            {(['NTS', 'TS'] as const).map((mode) => (
              <Button
                key={mode}
                variant={threadSafety === mode ? 'primary' : 'outline'}
                size="sm"
                aria-pressed={threadSafety === mode}
                data-testid={`php-ext-ts-${mode.toLowerCase()}`}
                title={
                  mode === 'NTS'
                    ? t('phpExtensions.ntsHint')
                    : t('phpExtensions.tsHint')
                }
                onClick={() => setThreadSafety(mode)}
              >
                {mode}
              </Button>
            ))}
          </div>
        </fieldset>

        <fieldset className="flex flex-col gap-1 md:col-span-3">
          <legend className="mb-1 text-xs leading-4 font-medium text-primary">
            {t('phpExtensions.filterCompiler')}
          </legend>
          <div className="inline-flex items-center gap-1">
            {(['VS17', 'VS16'] as const).map((abi) => (
              <Button
                key={abi}
                variant={compiler === abi ? 'primary' : 'outline'}
                size="sm"
                aria-pressed={compiler === abi}
                data-testid={`php-ext-compiler-${abi.toLowerCase()}`}
                onClick={() => setCompiler(abi)}
              >
                {abi}
              </Button>
            ))}
          </div>
        </fieldset>

        <div className="flex flex-col gap-1 md:col-span-3">
          <span className="text-xs leading-4 font-medium text-primary">
            {t('phpExtensions.filterArch')}
          </span>
          <div className="flex h-8 items-center gap-2">
            <MonoChip emphasis="primary" data-testid="php-ext-arch-chip">
              {arch}
            </MonoChip>
            <span className="text-xs text-muted">
              {threadSafety === 'NTS'
                ? t('phpExtensions.ntsHint')
                : t('phpExtensions.tsHint')}
            </span>
          </div>
        </div>

        <div role="search" className="md:col-span-12">
          <div className="relative">
            <Search
              className="pointer-events-none absolute start-2.5 top-2.5 h-4 w-4 text-muted"
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <Input
              type="search"
              value={searchQuery}
              onChange={(event) => setSearchQuery(event.target.value)}
              aria-label={t('phpExtensions.searchLabel')}
              placeholder={t('phpExtensions.searchPlaceholder')}
              autoComplete="off"
              spellCheck={false}
              className="ps-8"
            />
          </div>
        </div>
      </div>

      {errorMsg ? (
        <div
          role="alert"
          className="rounded-[var(--radius-control)] border border-error-border bg-error-bg px-3 py-2 text-xs text-error-text"
        >
          {errorMsg}
        </div>
      ) : null}

      {/* Semantic Scrollable Data Table */}
      <div
        tabIndex={0}
        role="region"
        aria-labelledby={captionId}
        className="overflow-x-auto rounded-[var(--radius-card)] border border-border-subtle bg-surface"
      >
        <table className="w-full min-w-[680px] border-collapse text-start text-[13px] leading-5">
          <caption id={captionId} className="sr-only">
            {t('phpExtensions.tableCaption')}
          </caption>
          <thead className="border-b border-border-subtle bg-subtle text-xs font-semibold text-muted">
            <tr>
              <th scope="col" className="px-3 py-2.5 text-start">
                {t('phpExtensions.colExtension')}
              </th>
              <th scope="col" className="px-3 py-2.5 text-start">
                {t('phpExtensions.colDll')}
              </th>
              <th scope="col" className="px-3 py-2.5 text-start">
                {t('phpExtensions.colIntegrity')}
              </th>
              <th scope="col" className="px-3 py-2.5 text-start">
                {t('phpExtensions.colCompatibility')}
              </th>
              <th scope="col" className="px-3 py-2.5 text-end">
                {t('phpExtensions.colEnabled')}
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border-subtle">
            {loading ? (
              <tr>
                <td colSpan={5} className="px-3 py-6 text-center text-xs text-muted">
                  {t('services.loading')}
                </td>
              </tr>
            ) : filteredExtensions.length === 0 ? (
              <tr>
                <td colSpan={5} className="px-3 py-6 text-center text-xs text-muted">
                  {t('phpExtensions.emptySearch')}
                </td>
              </tr>
            ) : (
              filteredExtensions.map((ext) => {
                const reasonId = `php-ext-lock-${ext.id}`;
                return (
                  <tr
                    key={ext.id}
                    data-testid={`php-ext-row-${ext.id}`}
                    data-compatible={ext.compatible ? 'true' : 'false'}
                    className={ext.compatible ? 'hover:bg-hover' : 'bg-disabled'}
                  >
                    <th scope="row" className="px-3 py-2.5 text-start font-normal">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="font-semibold text-primary">{ext.name}</span>
                        <Badge tone="neutral" dot={false}>
                          {ext.bundled
                            ? t('phpExtensions.bundledTag')
                            : t('phpExtensions.peclTag')}
                        </Badge>
                      </div>
                      <p className="mt-0.5 text-xs leading-4 text-muted">
                        {ext.description}
                      </p>
                    </th>

                    <td className="px-3 py-2.5 align-top">
                      <div className="flex flex-col items-start gap-1">
                        <MonoChip emphasis="primary">{ext.dllName}</MonoChip>
                        <MonoChip>{ext.directive}</MonoChip>
                      </div>
                    </td>

                    <td className="px-3 py-2.5 align-top">
                      <div className="flex flex-col items-start gap-1">
                        {!ext.installed ? (
                          <Badge
                            tone="neutral"
                            dot={false}
                            data-testid={`php-ext-integrity-${ext.id}`}
                          >
                            <ShieldOff
                              className="inline h-3 w-3 me-1"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            {t('phpExtensions.notInstalled')}
                          </Badge>
                        ) : ext.sha256Verified === true ? (
                          <Badge
                            tone="running"
                            dot={false}
                            data-testid={`php-ext-integrity-${ext.id}`}
                          >
                            <ShieldCheck
                              className="inline h-3 w-3 me-1"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            {t('phpExtensions.sha256Verified')}
                          </Badge>
                        ) : (
                          <Badge
                            tone="warning"
                            dot={false}
                            data-testid={`php-ext-integrity-${ext.id}`}
                          >
                            <ShieldAlert
                              className="inline h-3 w-3 me-1"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            {t('phpExtensions.unverifiedDigest')}
                          </Badge>
                        )}
                        {ext.sha256 ? (
                          <MonoChip title={ext.sha256}>
                            {ext.sha256.slice(0, 12)}
                          </MonoChip>
                        ) : null}
                      </div>
                    </td>

                    <td className="px-3 py-2.5 align-top">
                      {ext.compatible ? (
                        <Badge tone="running">{t('phpExtensions.compatible')}</Badge>
                      ) : (
                        <div className="space-y-1">
                          <Badge tone="warning" dot={false}>
                            <Lock
                              className="inline h-3 w-3 me-1"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            {t('phpExtensions.locked')}
                          </Badge>
                          <p
                            id={reasonId}
                            className="max-w-[260px] text-xs leading-4 text-warning-text"
                          >
                            {ext.incompatibilityReason}
                          </p>
                        </div>
                      )}
                    </td>

                    <td className="px-3 py-2.5 text-end align-top">
                      <Switch
                        checked={ext.enabled}
                        disabled={!ext.compatible || togglingId === ext.id}
                        aria-describedby={!ext.compatible ? reasonId : undefined}
                        title={ext.incompatibilityReason ?? undefined}
                        label={t('phpExtensions.toggleLabel', { name: ext.name })}
                        data-testid={`php-ext-switch-${ext.id}`}
                        onCheckedChange={(next) => {
                          void handleToggle(ext, next);
                        }}
                      />
                    </td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}
