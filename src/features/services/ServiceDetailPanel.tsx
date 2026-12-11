import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import {
  ArrowLeft,
  Code2,
  Play,
  RotateCcw,
  Save,
  ShieldCheck,
  SlidersHorizontal,
  Square,
  Undo2,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { Input } from '@/components/ui/Input';
import { ModalBase } from '@/components/ui/ModalBase';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import { Tabs, type TabItem } from '@/components/ui/Tabs';
import { CodeMirrorConfigEditor } from '@/features/services/CodeMirrorConfigEditor';
import { PhpExtensionsTab } from '@/features/services/PhpExtensionsTab';
import { ServiceIcon } from '@/features/services/ServiceIcon';
import {
  patchVisualConfig,
  readServiceConfig,
  revertLastValidConfig,
  validateAndSaveConfig,
  validateConfigSyntax,
  type ConfigDiagnostic,
  type ServiceCatalogItem,
  type ServiceConfigDocument,
  type ServiceRuntimeState,
  type VisualConfigField,
} from '@/lib/phase2Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface ServiceDetailPanelProps {
  service: ServiceCatalogItem;
  onBack: () => void;
  onStart: (serviceId: string, version: string) => Promise<void> | void;
  onStop: (serviceId: string, version?: string) => Promise<void> | void;
  onRestart: (serviceId: string, version: string) => Promise<void> | void;
  busyAction?: boolean;
}

type DetailTab = 'config' | 'php-extensions' | 'logs';
type EditorMode = 'visual' | 'raw';

function runtimeBadgeTone(state: ServiceRuntimeState): BadgeTone {
  if (state === 'running') return 'running';
  if (state === 'starting' || state === 'restarting' || state === 'degraded') {
    return 'warning';
  }
  if (state === 'error') return 'error';
  return 'neutral';
}

function buildLineDiffPreview(currentRaw: string, savedRaw: string): {
  changedCount: number;
  previewLines: Array<{ kind: 'removed' | 'added'; lineNo: number; text: string }>;
} {
  const currLines = currentRaw.split(/\r?\n/);
  const savedLines = savedRaw.split(/\r?\n/);
  const maxLen = Math.max(currLines.length, savedLines.length);
  const previewLines: Array<{ kind: 'removed' | 'added'; lineNo: number; text: string }> =
    [];
  let changedCount = 0;

  for (let i = 0; i < maxLen; i += 1) {
    const a = currLines[i];
    const b = savedLines[i];
    if (a !== b) {
      changedCount += 1;
      if (a !== undefined) {
        previewLines.push({ kind: 'removed', lineNo: i + 1, text: a });
      }
      if (b !== undefined) {
        previewLines.push({ kind: 'added', lineNo: i + 1, text: b });
      }
    }
  }

  return {
    changedCount: Math.max(changedCount, 1),
    previewLines: previewLines.slice(0, 24),
  };
}

export function ServiceDetailPanel({
  service,
  onBack,
  onStart,
  onStop,
  onRestart,
  busyAction = false,
}: ServiceDetailPanelProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const versionSelectId = useId();
  const autoRestartSwitchId = useId();

  const availableVersions = useMemo(() => {
    if (service.installedVersions.length > 0) {
      return service.installedVersions.map((v) => v.version);
    }
    return [service.activeVersion ?? 'default'];
  }, [service.installedVersions, service.activeVersion]);

  const [selectedVersion, setSelectedVersion] = useState(
    () => service.activeVersion ?? availableVersions[0] ?? 'default',
  );
  const [activeTab, setActiveTab] = useState<DetailTab>('config');
  const [editorMode, setEditorMode] = useState<EditorMode>('visual');
  const [configDoc, setConfigDoc] = useState<ServiceConfigDocument | null>(null);
  const [rawContent, setRawContent] = useState('');
  const [savedContent, setSavedContent] = useState('');
  const [visualFields, setVisualFields] = useState<VisualConfigField[]>([]);
  const [diagnostics, setDiagnostics] = useState<ConfigDiagnostic[]>([]);
  const [rawOnly, setRawOnly] = useState(false);
  const [autoRestart, setAutoRestart] = useState(true);
  const [loadingConfig, setLoadingConfig] = useState(true);
  const [saving, setSaving] = useState(false);
  const [reverting, setReverting] = useState(false);
  const [revertModalOpen, setRevertModalOpen] = useState(false);

  useEffect(() => {
    const nextVer = service.activeVersion ?? availableVersions[0] ?? 'default';
    setSelectedVersion(nextVer);
    setActiveTab('config');
  }, [service.id, service.activeVersion, availableVersions]);

  const loadConfig = useCallback(
    async (ver: string) => {
      setLoadingConfig(true);
      const res = await readServiceConfig({
        serviceId: service.id,
        version: ver,
      });
      if (res.ok) {
        setConfigDoc(res.data);
        setRawContent(res.data.rawContent);
        setSavedContent(res.data.rawContent);
        setVisualFields(res.data.visualFields);
        setDiagnostics(res.data.diagnostics);
        setRawOnly(res.data.rawOnly);
        if (res.data.rawOnly || res.data.visualFields.length === 0) {
          setEditorMode('raw');
        }
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
      setLoadingConfig(false);
    },
    [service.id, addToast],
  );

  useEffect(() => {
    void loadConfig(selectedVersion);
  }, [loadConfig, selectedVersion]);

  const hasSyntaxErrors = useMemo(
    () => rawOnly || diagnostics.some((d) => d.severity === 'error'),
    [rawOnly, diagnostics],
  );

  const isDirty = rawContent !== savedContent;

  const handleVisualFieldChange = async (field: VisualConfigField, nextValue: string) => {
    setVisualFields((prev) =>
      prev.map((item) =>
        item.key === field.key ? { ...item, value: nextValue } : item,
      ),
    );

    const res = await patchVisualConfig({
      serviceId: service.id,
      version: selectedVersion,
      rawContent,
      patches: [
        {
          key: field.key,
          value: nextValue,
          section: field.section ?? null,
        },
      ],
    });

    if (res.ok) {
      setRawContent(res.data.patchedContent);
      setDiagnostics(res.data.diagnostics);
      setRawOnly(res.data.rawOnly);
      if (res.data.rawOnly) {
        setEditorMode('raw');
      }
    }
  };

  const handleRawChange = (nextRaw: string) => {
    setRawContent(nextRaw);
    const format = configDoc?.format ?? 'ini';
    const nextDiagnostics = validateConfigSyntax(format, nextRaw);
    const nextRawOnly = nextDiagnostics.some((d) => d.severity === 'error');
    setDiagnostics(nextDiagnostics);
    setRawOnly(nextRawOnly);
    if (nextRawOnly) {
      setEditorMode('raw');
    }
  };

  const handleSave = useCallback(async () => {
    if (saving || hasSyntaxErrors || !isDirty) {
      return;
    }

    setSaving(true);
    const res = await validateAndSaveConfig({
      serviceId: service.id,
      version: selectedVersion,
      rawContent,
      autoRestart,
    });
    setSaving(false);

    if (res.ok) {
      setDiagnostics(res.data.diagnostics);
      setRawOnly(res.data.rawOnly);

      if (res.data.saved) {
        setSavedContent(rawContent);
        setConfigDoc((prev) =>
          prev
            ? {
                ...prev,
                rawContent,
                diagnostics: res.data.diagnostics,
                rawOnly: res.data.rawOnly,
                hasBackup: true,
                lastValidBackupAt: new Date().toISOString(),
              }
            : prev,
        );
        addToast({
          tone: 'success',
          title: t('configEditor.saveSuccessTitle'),
          description: res.data.restarted
            ? t('configEditor.saveRestartedDesc', { path: res.data.configPath })
            : t('configEditor.saveSuccessDesc', { path: res.data.configPath }),
        });
      } else {
        setEditorMode('raw');
        addToast({
          tone: 'error',
          title: t('configEditor.saveErrorTitle'),
          description: res.data.message,
        });
      }
    } else {
      if (res.error.code === 'ERR_CONFIG_SYNTAX_INVALID') {
        const rawDiagnostics = res.error.details?.diagnostics;
        if (Array.isArray(rawDiagnostics)) {
          const parsedDiagnostics = rawDiagnostics.filter(
            (item): item is ConfigDiagnostic =>
              typeof item === 'object' &&
              item !== null &&
              typeof (item as ConfigDiagnostic).line === 'number' &&
              typeof (item as ConfigDiagnostic).message === 'string' &&
              typeof (item as ConfigDiagnostic).severity === 'string',
          );
          if (parsedDiagnostics.length > 0) {
            setDiagnostics(parsedDiagnostics);
          }
        }
        setRawOnly(true);
        setEditorMode('raw');
      }
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  }, [saving, hasSyntaxErrors, isDirty, service.id, selectedVersion, rawContent, autoRestart, addToast, t]);

  const handleConfirmRevert = async () => {
    setReverting(true);
    const res = await revertLastValidConfig({
      serviceId: service.id,
      version: selectedVersion,
    });
    setReverting(false);
    setRevertModalOpen(false);

    if (res.ok) {
      setRawContent(res.data.restoredContent);
      setSavedContent(res.data.restoredContent);
      setDiagnostics(res.data.diagnostics);
      setRawOnly(res.data.diagnostics.some((d) => d.severity === 'error'));

      // Refresh visual fields from restored content
      const refreshed = await readServiceConfig({
        serviceId: service.id,
        version: selectedVersion,
      });
      if (refreshed.ok) {
        setConfigDoc(refreshed.data);
        setVisualFields(refreshed.data.visualFields);
      }

      addToast({
        tone: 'success',
        title: t('configEditor.revertSuccessTitle'),
        description: t('configEditor.revertSuccessDesc', {
          count: res.data.linesChanged,
        }),
      });
    } else {
      if (res.error.code === 'ERR_CONFIG_SYNTAX_INVALID') {
        const rawDiagnostics = res.error.details?.diagnostics;
        if (Array.isArray(rawDiagnostics)) {
          const parsedDiagnostics = rawDiagnostics.filter(
            (item): item is ConfigDiagnostic =>
              typeof item === 'object' &&
              item !== null &&
              typeof (item as ConfigDiagnostic).line === 'number' &&
              typeof (item as ConfigDiagnostic).message === 'string' &&
              typeof (item as ConfigDiagnostic).severity === 'string',
          );
          if (parsedDiagnostics.length > 0) {
            setDiagnostics(parsedDiagnostics);
          }
        }
        setRawOnly(true);
        setEditorMode('raw');
      }
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  const tabs: TabItem[] = useMemo(() => {
    const base: TabItem[] = [
      { id: 'config', label: t('services.detail.tabConfig') },
    ];
    if (service.id === 'php') {
      base.push({
        id: 'php-extensions',
        label: t('services.detail.tabPhpExtensions'),
        badge: <MonoChip>14</MonoChip>,
      });
    }
    base.push({ id: 'logs', label: t('services.detail.tabLogs') });
    return base;
  }, [service.id, t]);

  const diffPreview = useMemo(
    () => buildLineDiffPreview(rawContent, savedContent),
    [rawContent, savedContent],
  );

  const portEntries = Object.entries(service.defaultPorts);
  const isRunning = service.runtimeState === 'running';

  return (
    <section
      data-testid="service-detail-panel"
      data-service-id={service.id}
      className="flex flex-col gap-4"
    >
      {/* Top Detail Header */}
      <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={onBack}
            data-testid="back-to-services-btn"
          >
            <ArrowLeft
              className="rtl-mirror h-4 w-4 rtl:rotate-180"
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <span>{t('services.actions.backToCatalog')}</span>
          </Button>

          <div className="flex flex-wrap items-center gap-2">
            {isRunning ? (
              <>
                <Button
                  variant="outline"
                  size="sm"
                  disabled={busyAction}
                  onClick={() => onRestart(service.id, selectedVersion)}
                >
                  <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('services.actions.restart')}</span>
                </Button>
                <Button
                  variant="destructive"
                  size="sm"
                  disabled={busyAction}
                  onClick={() => onStop(service.id, selectedVersion)}
                >
                  <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('services.actions.stop')}</span>
                </Button>
              </>
            ) : (
              <Button
                variant="primary"
                size="sm"
                disabled={busyAction || service.platformSupport.status === 'unsupported_native'}
                onClick={() => onStart(service.id, selectedVersion)}
              >
                <Play className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('services.actions.start')}</span>
              </Button>
            )}
          </div>
        </div>

        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex min-w-0 items-start gap-3">
            <ServiceIcon
              serviceId={service.id}
              name={service.name}
              category={service.category}
              size={40}
            />
            <div className="min-w-0 space-y-1.5">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-[16px] leading-6 font-semibold tracking-[-0.01em] text-primary">
                  {service.name}
                </h2>
                <Badge tone={runtimeBadgeTone(service.runtimeState)}>
                  {t(`services.status.${service.runtimeState}`)}
                </Badge>
                {service.phase2Core ? (
                  <Badge tone="info" dot={false}>
                    {t('services.badges.phase2Core')}
                  </Badge>
                ) : null}
                {service.platformSupport.status === 'community_windows_build' ? (
                  <Badge tone="warning" dot={false}>
                    {t('services.badges.communityWindowsBuild')}
                  </Badge>
                ) : null}
                {service.dataDirProtected ? (
                  <Badge tone="running" dot={false}>
                    <ShieldCheck
                      className="inline h-3 w-3 me-1"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                    {t('services.badges.dataDirProtected')}
                  </Badge>
                ) : null}
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {portEntries.length > 0 ? (
                  portEntries.map(([name, port]) => (
                    <MonoChip key={name} emphasis="primary">
                      {name}:{port}
                    </MonoChip>
                  ))
                ) : (
                  <MonoChip>{t('services.detail.noPorts')}</MonoChip>
                )}

                {service.id === 'mysql' ? (
                  <Badge tone="info" dot={false}>
                    {t('services.badges.parallelMariaDb')}
                  </Badge>
                ) : null}
                {service.id === 'mariadb' ? (
                  <Badge tone="info" dot={false}>
                    {t('services.badges.parallelMySql')}
                  </Badge>
                ) : null}
                {service.runningPid ? (
                  <MonoChip>
                    {t('services.detail.pidLabel')} {service.runningPid}
                  </MonoChip>
                ) : null}
              </div>
            </div>
          </div>

          {/* Inline Version Switcher */}
          <div className="flex items-center gap-2">
            <label
              htmlFor={versionSelectId}
              className="text-xs font-medium text-muted"
            >
              {t('services.detail.versionLabel')}
            </label>
            <select
              id={versionSelectId}
              value={selectedVersion}
              data-testid="service-version-switcher"
              onChange={(event) => setSelectedVersion(event.target.value)}
              className="font-mono-ops h-8 rounded-[var(--radius-control)] border border-border-strong bg-elevated px-2.5 text-xs text-primary focus:border-brand-accent"
            >
              {availableVersions.map((ver) => (
                <option key={ver} value={ver}>
                  {ver}
                </option>
              ))}
            </select>
          </div>
        </div>
      </div>

      {/* Main Tabbed Workspace */}
      <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <Tabs
          items={tabs}
          value={activeTab}
          onValueChange={(id) => setActiveTab(id as DetailTab)}
          ariaLabel={t('services.detail.tabsLabel')}
          idPrefix={`svc-detail-${service.id}`}
        />

        <div className="pt-4">
          {activeTab === 'config' ? (
            <div className="space-y-4">
              {/* Syntax Error Lock Banner (44) */}
              {hasSyntaxErrors ? (
                <AlertBanner
                  tone="error"
                  code="ERR_CONFIG_SYNTAX_INVALID"
                  title={t('configEditor.syntaxLockTitle')}
                  description={t('configEditor.syntaxLockDesc')}
                  data-testid="syntax-error-lock-banner"
                  action={
                    configDoc?.hasBackup ? (
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => setRevertModalOpen(true)}
                        data-testid="revert-last-valid-btn"
                      >
                        <Undo2
                          className="h-3.5 w-3.5"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                        <span>{t('configEditor.revertLastValid')}</span>
                      </Button>
                    ) : null
                  }
                />
              ) : null}

              {/* Config Editor Toolbar */}
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle px-3 py-2">
                <div className="flex flex-wrap items-center gap-2">
                  <div
                    role="group"
                    aria-label="Configuration editor mode"
                    className="inline-flex items-center gap-1"
                  >
                    <Button
                      variant={editorMode === 'visual' ? 'primary' : 'outline'}
                      size="sm"
                      disabled={hasSyntaxErrors}
                      aria-pressed={editorMode === 'visual'}
                      data-testid="config-mode-visual"
                      onClick={() => setEditorMode('visual')}
                    >
                      <SlidersHorizontal
                        className="h-3.5 w-3.5"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      <span>{t('configEditor.modeVisual')}</span>
                    </Button>

                    <Button
                      variant={editorMode === 'raw' ? 'primary' : 'outline'}
                      size="sm"
                      aria-pressed={editorMode === 'raw'}
                      data-testid="config-mode-raw"
                      onClick={() => setEditorMode('raw')}
                    >
                      <Code2
                        className="h-3.5 w-3.5"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      <span>{t('configEditor.modeRaw')}</span>
                    </Button>
                  </div>

                  {hasSyntaxErrors ? (
                    <Badge tone="error" dot={false} data-testid="raw-only-badge">
                      {t('configEditor.rawOnlyBadge')}
                    </Badge>
                  ) : isDirty ? (
                    <Badge tone="warning" data-testid="dirty-badge">
                      {t('configEditor.dirtyBadge')}
                    </Badge>
                  ) : (
                    <Badge tone="running" dot={false}>
                      {t('configEditor.cleanBadge')}
                    </Badge>
                  )}
                </div>

                <div className="flex flex-wrap items-center gap-3">
                  <div className="flex items-center gap-2">
                    <Switch
                      id={autoRestartSwitchId}
                      accent="brand"
                      checked={autoRestart}
                      disabled={hasSyntaxErrors}
                      onCheckedChange={setAutoRestart}
                      label={t('configEditor.autoRestartLabel')}
                      data-testid="auto-restart-switch"
                    />
                    <label
                      htmlFor={autoRestartSwitchId}
                      className={
                        hasSyntaxErrors
                          ? 'text-xs font-medium text-disabled-text'
                          : 'text-xs font-medium text-primary cursor-pointer'
                      }
                    >
                      {t('configEditor.autoRestartLabel')}
                    </label>
                  </div>

                  {configDoc?.hasBackup && (isDirty || hasSyntaxErrors) && !hasSyntaxErrors ? (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => setRevertModalOpen(true)}
                      data-testid="toolbar-revert-btn"
                    >
                      <Undo2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      <span>{t('configEditor.revertLastValid')}</span>
                    </Button>
                  ) : null}

                  <Button
                    variant="primary"
                    size="sm"
                    disabled={saving || hasSyntaxErrors || !isDirty}
                    onClick={() => {
                      void handleSave();
                    }}
                    data-testid="config-save-btn"
                  >
                    <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>
                      {saving ? t('configEditor.saving') : t('configEditor.save')}
                    </span>
                    <MonoChip asKbd className="hidden sm:inline-flex">
                      Ctrl+S
                    </MonoChip>
                  </Button>
                </div>
              </div>

              {loadingConfig ? (
                <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-6 text-center text-xs text-muted">
                  {t('services.loading')}
                </div>
              ) : editorMode === 'visual' && !hasSyntaxErrors ? (
                visualFields.length > 0 ? (
                  <form
                    aria-label={t('configEditor.visualLegend')}
                    onSubmit={(event) => {
                      event.preventDefault();
                      void handleSave();
                    }}
                    className="space-y-4"
                  >
                    <fieldset className="space-y-3 rounded-[var(--radius-control)] border border-border-subtle p-4">
                      <legend className="px-1 text-xs font-semibold text-primary">
                        {t('configEditor.visualLegend')}
                      </legend>

                      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                        {visualFields.map((field) => {
                          const fieldId = `visual-field-${service.id}-${field.key}`;
                          if (field.fieldType === 'select' && field.options) {
                            return (
                              <div key={field.key} className="flex flex-col">
                                <label
                                  htmlFor={fieldId}
                                  className="mb-2 flex items-center justify-between gap-2 text-xs leading-4 font-medium text-primary"
                                >
                                  <span>{field.label}</span>
                                  <MonoChip>{field.key}</MonoChip>
                                </label>
                                <select
                                  id={fieldId}
                                  value={field.value}
                                  onChange={(event) => {
                                    void handleVisualFieldChange(field, event.target.value);
                                  }}
                                  className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
                                >
                                  {field.options.map((opt) => (
                                    <option key={opt} value={opt}>
                                      {opt}
                                    </option>
                                  ))}
                                </select>
                                <p className="mt-1.5 text-xs leading-4 text-muted">
                                  {field.description}
                                </p>
                              </div>
                            );
                          }

                          return (
                            <div key={field.key}>
                              <div className="mb-1 flex items-center justify-between gap-2">
                                <label
                                  htmlFor={fieldId}
                                  className="text-xs leading-4 font-medium text-primary"
                                >
                                  {field.label}
                                </label>
                                <MonoChip>{field.key}</MonoChip>
                              </div>
                              <Input
                                id={fieldId}
                                type="text"
                                inputMode={field.fieldType === 'number' ? 'numeric' : 'text'}
                                value={field.value}
                                helperText={field.description}
                                autoComplete="off"
                                spellCheck={false}
                                onChange={(event) => {
                                  void handleVisualFieldChange(field, event.target.value);
                                }}
                              />
                            </div>
                          );
                        })}
                      </div>
                    </fieldset>
                  </form>
                ) : (
                  <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-4 text-xs text-muted">
                    {t('configEditor.visualEmpty')}
                  </div>
                )
              ) : (
                <CodeMirrorConfigEditor
                  value={rawContent}
                  onChange={handleRawChange}
                  onSave={() => {
                    void handleSave();
                  }}
                  format={configDoc?.format ?? 'ini'}
                  filePath={configDoc?.configPath}
                  diagnostics={diagnostics}
                  ariaLabel={`${service.name} ${t('configEditor.editorLabel')}`}
                />
              )}

              {configDoc?.lastValidBackupAt ? (
                <p className="font-mono-ops text-xs text-muted">
                  <bdi dir="ltr">
                    {t('configEditor.backupTimestamp', {
                      time: configDoc.lastValidBackupAt,
                    })}
                  </bdi>
                </p>
              ) : null}
            </div>
          ) : null}

          {activeTab === 'php-extensions' && service.id === 'php' ? (
            <PhpExtensionsTab
              version={selectedVersion}
              availableVersions={availableVersions}
              onVersionChange={(nextVer) => setSelectedVersion(nextVer)}
              onConfigPatched={(patched) => {
                setRawContent(patched);
                setSavedContent(patched);
              }}
            />
          ) : null}

          {activeTab === 'logs' ? (
            <div className="space-y-4">
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
                <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 space-y-1.5">
                  <h3 className="text-xs font-semibold text-primary">
                    {t('services.detail.windowsNotesTitle')}
                  </h3>
                  <p className="text-xs leading-5 text-muted">{service.windowsNotes}</p>
                </div>

                <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 space-y-1.5">
                  <h3 className="text-xs font-semibold text-primary">
                    {t('services.detail.healthTitle')}
                  </h3>
                  <p className="text-xs leading-5 text-muted">
                    {service.dataDirProtected
                      ? t('services.detail.dataDirGuardNote')
                      : service.windowsNotes}
                  </p>
                  {service.id === 'mysql' || service.id === 'mariadb' ? (
                    <p className="text-xs leading-5 text-brand-text">
                      {t('services.detail.parallelDbNote')}
                    </p>
                  ) : null}
                </div>
              </div>

              <CodeWellDark
                title={`${service.name} · ${t('services.detail.liveLogPreview')}`}
                headerRight={
                  <Badge tone={runtimeBadgeTone(service.runtimeState)}>
                    {t(`services.status.${service.runtimeState}`)}
                  </Badge>
                }
              >
                <div className="space-y-1">
                  <div>
                    <bdi dir="ltr">
                      [ready] {service.id}@{selectedVersion} managed by MyEnv ProcessSupervisor (Win32 Job Object)
                    </bdi>
                  </div>
                  <div>
                    <bdi dir="ltr">
                      [config] {configDoc?.configPath ?? `C:\\MyEnv\\services\\${service.id}\\${selectedVersion}`}
                    </bdi>
                  </div>
                  <div>
                    <bdi dir="ltr">
                      [ports] {portEntries.length > 0 ? portEntries.map(([k, p]) => `${k}=:${p}`).join(', ') : 'none (CLI / file-based)'}
                    </bdi>
                  </div>
                </div>
              </CodeWellDark>
            </div>
          ) : null}
        </div>
      </div>

      {/* Revert Last Valid Confirmation Modal with Diff Preview */}
      <ModalBase
        open={revertModalOpen}
        onClose={() => setRevertModalOpen(false)}
        title={t('configEditor.revertModalTitle')}
        description={t('configEditor.revertModalDesc')}
        size="md"
        footer={
          <>
            <Button variant="outline" size="sm" onClick={() => setRevertModalOpen(false)}>
              {t('modal.cancel')}
            </Button>
            <Button
              variant="primary"
              size="sm"
              disabled={reverting}
              onClick={() => {
                void handleConfirmRevert();
              }}
              data-testid="confirm-revert-btn"
            >
              <Undo2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('configEditor.revertConfirm')}</span>
            </Button>
          </>
        }
      >
        <div className="space-y-3" data-testid="revert-diff-preview">
          <div className="flex items-center justify-between gap-2">
            <Badge tone="info" dot={false}>
              {t('configEditor.revertDiffLines', { count: diffPreview.changedCount })}
            </Badge>
            {configDoc?.configPath ? (
              <MonoChip>{`${configDoc.configPath}.bak`}</MonoChip>
            ) : null}
          </div>

          <CodeWellDark title="Diff preview (.bak restore)">
            <div className="space-y-0.5">
              {diffPreview.previewLines.length > 0 ? (
                diffPreview.previewLines.map((item, idx) => (
                  <div
                    key={`${item.kind}-${item.lineNo}-${idx}`}
                    className={
                      item.kind === 'removed'
                        ? 'text-error-text'
                        : 'text-running-text'
                    }
                  >
                    <bdi dir="ltr">
                      {item.kind === 'removed' ? '-' : '+'} L{item.lineNo}: {item.text}
                    </bdi>
                  </div>
                ))
              ) : (
                <div className="text-muted">
                  <bdi dir="ltr">Restoring verified snapshot from disk backup.</bdi>
                </div>
              )}
            </div>
          </CodeWellDark>
        </div>
      </ModalBase>
    </section>
  );
}
