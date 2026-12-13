import { useCallback, useEffect, useId, useState, type FormEvent } from 'react';
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  FolderCheck,
  Plus,
  ShieldAlert,
  ShieldCheck,
  Terminal,
  Trash2,
  Wrench,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { Tabs, type TabItem } from '@/components/ui/Tabs';
import {
  environmentGetToolchains,
  environmentInspectShellHooks,
  environmentInstallShellHook,
  environmentListAllowlist,
  environmentListPathEntries,
  environmentRemoveAllowlistDir,
  environmentSaveUserPath,
  environmentTrustProjectDir,
  environmentUninstallShellHook,
  type DevToolchainSummary,
  type MyEnvAllowlistEntry,
  type ShellHookStatus,
  type ShellKind,
  type WindowsPathSnapshot,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

type PathTabId = 'user' | 'system';

export function EnvironmentPage() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const consentIdPrefix = useId();

  const [allowlist, setAllowlist] = useState<MyEnvAllowlistEntry[]>([]);
  const [hooks, setHooks] = useState<ShellHookStatus[]>([]);
  const [pathSnapshot, setPathSnapshot] = useState<WindowsPathSnapshot | null>(null);
  const [toolchains, setToolchains] = useState<DevToolchainSummary[]>([]);

  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [trustInput, setTrustInput] = useState('');
  const [allowlistBusy, setAllowlistBusy] = useState(false);

  const [expandedSnippets, setExpandedSnippets] = useState<Record<string, boolean>>({});
  const [policyConsents, setPolicyConsents] = useState<Record<string, boolean>>({});
  const [busyShell, setBusyShell] = useState<ShellKind | null>(null);

  const [pathTab, setPathTab] = useState<PathTabId>('user');
  const [newPathEntry, setNewPathEntry] = useState('');
  const [pathBusy, setPathBusy] = useState(false);

  const loadAll = useCallback(async () => {
    setLoadError(null);
    const [allowRes, hooksRes, pathRes, toolsRes] = await Promise.all([
      environmentListAllowlist(),
      environmentInspectShellHooks(),
      environmentListPathEntries(),
      environmentGetToolchains(),
    ]);

    if (!allowRes.ok) {
      setLoadError(`${allowRes.error.code}: ${allowRes.error.message}`);
    } else {
      setAllowlist(allowRes.data);
    }
    if (hooksRes.ok) setHooks(hooksRes.data);
    if (pathRes.ok) setPathSnapshot(pathRes.data);
    if (toolsRes.ok) setToolchains(toolsRes.data);
    setLoading(false);
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const handleTrustDirectory = async (event: FormEvent) => {
    event.preventDefault();
    const dir = trustInput.trim();
    if (!dir) return;
    setAllowlistBusy(true);
    const res = await environmentTrustProjectDir(dir);
    setAllowlistBusy(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setTrustInput('');
    setAllowlist((prev) => {
      const exists = prev.some((item) => item.path.toLowerCase() === res.data.path.toLowerCase());
      return exists ? prev : [res.data, ...prev];
    });
    addToast({
      tone: 'success',
      title: t('environment.allowlistAddedTitle'),
      description: res.data.path,
    });
  };

  const handleRemoveAllowlist = async (directory: string) => {
    setAllowlistBusy(true);
    const res = await environmentRemoveAllowlistDir(directory);
    setAllowlistBusy(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setAllowlist((prev) =>
      prev.filter((item) => item.path.toLowerCase() !== directory.toLowerCase()),
    );
    addToast({
      tone: 'success',
      title: t('environment.allowlistRemovedTitle'),
      description: directory,
    });
  };

  const handleInstallHook = async (hook: ShellHookStatus) => {
    const approved = hook.requiresPolicyConsent ? Boolean(policyConsents[hook.shell]) : true;
    setBusyShell(hook.shell);
    const res = await environmentInstallShellHook(hook.shell, approved);
    setBusyShell(null);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setHooks((prev) => prev.map((h) => (h.shell === hook.shell ? res.data : h)));
    addToast({
      tone: 'success',
      title: t('environment.hookInstalledTitle'),
      description: res.data.displayName,
    });
  };

  const handleUninstallHook = async (hook: ShellHookStatus) => {
    setBusyShell(hook.shell);
    const res = await environmentUninstallShellHook(hook.shell);
    setBusyShell(null);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setHooks((prev) => prev.map((h) => (h.shell === hook.shell ? res.data : h)));
    addToast({
      tone: 'success',
      title: t('environment.hookUninstalledTitle'),
      description: res.data.displayName,
    });
  };

  const commitUserPathChange = async (nextRawEntries: string[]) => {
    setPathBusy(true);
    const res = await environmentSaveUserPath(nextRawEntries);
    setPathBusy(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }

    const previousRaw = res.data.previousUserPathRaw;
    setPathSnapshot(res.data);

    addToast({
      tone: 'undo',
      title: t('environment.pathUpdatedTitle'),
      description: t('environment.pathUpdatedUndoDesc'),
      durationMs: 8000,
      onUndo: () => {
        const restoreList = previousRaw
          .split(';')
          .map((item) => item.trim())
          .filter((item) => item.length > 0);
        void environmentSaveUserPath(restoreList).then((undoRes) => {
          if (undoRes.ok) {
            setPathSnapshot(undoRes.data);
            addToast({
              tone: 'success',
              title: t('environment.pathRestoredTitle'),
              description: t('environment.pathRestoredDesc'),
            });
          } else {
            addToast({
              tone: 'error',
              title: undoRes.error.code,
              description: undoRes.error.message,
            });
          }
        });
      },
    });
  };

  const handleAddUserPath = async (event: FormEvent) => {
    event.preventDefault();
    const clean = newPathEntry.trim();
    if (!clean || !pathSnapshot) return;
    const nextList = [...pathSnapshot.userEntries.map((e) => e.rawPath), clean];
    setNewPathEntry('');
    await commitUserPathChange(nextList);
  };

  const handleMoveUserPath = async (index: number, delta: -1 | 1) => {
    if (!pathSnapshot) return;
    const target = index + delta;
    if (target < 0 || target >= pathSnapshot.userEntries.length) return;
    const nextList = pathSnapshot.userEntries.map((e) => e.rawPath);
    const [moved] = nextList.splice(index, 1);
    if (moved !== undefined) {
      nextList.splice(target, 0, moved);
    }
    await commitUserPathChange(nextList);
  };

  const handleDeleteUserPath = async (index: number) => {
    if (!pathSnapshot) return;
    const nextList = pathSnapshot.userEntries
      .filter((_, idx) => idx !== index)
      .map((e) => e.rawPath);
    await commitUserPathChange(nextList);
  };

  const pathTabs: TabItem[] = [
    {
      id: 'user',
      label: t('environment.pathUserTab'),
      badge: pathSnapshot ? <MonoChip>{pathSnapshot.userEntries.length}</MonoChip> : undefined,
    },
    {
      id: 'system',
      label: t('environment.pathSystemTab'),
      badge: pathSnapshot ? <MonoChip>{pathSnapshot.systemEntries.length}</MonoChip> : undefined,
    },
  ];

  if (loading) {
    return (
      <div
        aria-busy="true"
        data-testid="environment-loading"
        className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
      >
        <div className="h-32 animate-pulse rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4" />
        <p className="text-xs text-muted">{t('environment.loading')}</p>
      </div>
    );
  }

  return (
    <div
      data-testid="environment-page"
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
    >
      {/* Page Intro */}
      <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
          {t('environment.title')}
        </h2>
        <p className="mt-1 text-xs leading-4 text-muted">{t('environment.subtitle')}</p>
      </section>

      {loadError ? (
        <AlertBanner
          tone="error"
          title={t('environment.errorTitle')}
          description={loadError}
          action={
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setLoading(true);
                void loadAll();
              }}
            >
              {t('environment.retry')}
            </Button>
          }
        />
      ) : null}

      {/* Section 1: .myenv Directory Allowlist Manager */}
      <section
        data-testid="env-allowlist-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <FolderCheck
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[14px] font-semibold text-primary">
                {t('environment.allowlistTitle')}
              </h3>
              <Badge tone="info" dot={false}>
                {allowlist.length}
              </Badge>
            </div>
            <p className="text-xs text-muted">{t('environment.allowlistSubtitle')}</p>
          </div>
        </div>

        <AlertBanner tone="info" description={t('environment.allowlistSecurityNote')} />

        <form
          onSubmit={(e) => void handleTrustDirectory(e)}
          className="flex flex-wrap items-end gap-2"
        >
          <Input
            label={t('environment.allowlistInputLabel')}
            value={trustInput}
            onChange={(e) => setTrustInput(e.target.value)}
            placeholder={t('environment.allowlistInputPlaceholder')}
            spellCheck={false}
            autoCorrect="off"
            autoCapitalize="none"
            data-testid="env-allowlist-input"
            wrapperClassName="flex-1 min-w-[260px]"
          />
          <Button
            type="submit"
            variant="primary"
            size="md"
            disabled={allowlistBusy || !trustInput.trim()}
            data-testid="env-allowlist-add-btn"
          >
            <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('environment.allowlistAddBtn')}</span>
          </Button>
        </form>

        {allowlist.length === 0 ? (
          <p className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs text-muted">
            {t('environment.allowlistEmpty')}
          </p>
        ) : (
          <ul className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
            {allowlist.map((entry) => (
              <li
                key={entry.path}
                data-testid={`env-allowlist-item-${entry.path}`}
                className="flex flex-wrap items-center justify-between gap-3 px-3 py-2.5 text-xs"
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono-ops break-all font-medium text-primary">
                      <bdi dir="ltr">{entry.path}</bdi>
                    </span>
                    <Badge tone={entry.hasMyenvFile ? 'running' : 'neutral'} dot={false}>
                      {entry.hasMyenvFile
                        ? t('environment.allowlistHasFile')
                        : t('environment.allowlistNoFile')}
                    </Badge>
                  </div>
                  {Object.keys(entry.detectedEnv).length > 0 ? (
                    <div className="flex flex-wrap items-center gap-1.5">
                      {Object.entries(entry.detectedEnv).map(([k, v]) => (
                        <MonoChip key={k}>
                          {k}={v}
                        </MonoChip>
                      ))}
                    </div>
                  ) : null}
                </div>

                <Button
                  variant="ghost"
                  size="icon"
                  disabled={allowlistBusy}
                  aria-label={t('environment.allowlistRemove', { path: entry.path })}
                  onClick={() => {
                    void handleRemoveAllowlist(entry.path);
                  }}
                >
                  <Trash2
                    className="h-3.5 w-3.5 text-error-text"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                </Button>
              </li>
            ))}
          </ul>
        )}
      </section>

      {/* Section 2: PowerShell 5.1/7+ & Git Bash Shell Hooks */}
      <section
        data-testid="env-shell-hooks-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Terminal className="h-4 w-4 text-brand-accent" strokeWidth={1.5} aria-hidden="true" />
            <h3 className="text-[14px] font-semibold text-primary">
              {t('environment.hooksTitle')}
            </h3>
          </div>
          <p className="text-xs text-muted">{t('environment.hooksSubtitle')}</p>
        </div>

        <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
          {hooks.map((hook) => {
            const snippetOpen = Boolean(expandedSnippets[hook.shell]);
            const consentChecked = Boolean(policyConsents[hook.shell]);
            const consentInputId = `${consentIdPrefix}-${hook.shell}`;
            const isBusy = busyShell === hook.shell;
            const installBlocked =
              !hook.available || (hook.requiresPolicyConsent && !consentChecked);

            return (
              <article
                key={hook.shell}
                data-testid={`shell-hook-card-${hook.shell}`}
                className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface p-3.5 shadow-[var(--shadow-card)]"
              >
                <div className="space-y-2.5">
                  <div className="flex items-start justify-between gap-2">
                    <h4 className="text-[13px] font-semibold text-primary">{hook.displayName}</h4>
                    <Badge
                      tone={!hook.available ? 'neutral' : hook.installed ? 'running' : 'warning'}
                    >
                      {!hook.available
                        ? t('environment.hookUnavailable')
                        : hook.installed
                          ? t('environment.hookInstalled')
                          : t('environment.hookNotInstalled')}
                    </Badge>
                  </div>

                  <div className="space-y-1 text-xs">
                    <span className="font-medium text-muted">
                      {t('environment.hookProfileLabel')}
                    </span>
                    <p className="font-mono-ops break-all rounded-[var(--radius-chip)] border border-border-subtle bg-subtle px-2 py-1 text-xs text-primary">
                      <bdi dir="ltr">{hook.profilePath}</bdi>
                    </p>
                  </div>

                  {hook.executionPolicy ? (
                    <div className="flex items-center gap-1.5 text-xs">
                      <span className="text-muted">ExecutionPolicy:</span>
                      <MonoChip emphasis={hook.requiresPolicyConsent ? 'primary' : 'muted'}>
                        {hook.executionPolicy}
                      </MonoChip>
                    </div>
                  ) : null}

                  {/* ExecutionPolicy Consent Guard (AC-CLI-01) */}
                  {hook.requiresPolicyConsent && !hook.installed ? (
                    <div
                      data-testid={`shell-policy-guard-${hook.shell}`}
                      className="space-y-2 rounded-[var(--radius-control)] border border-warning-border bg-warning-bg p-2.5 text-xs"
                    >
                      <div className="flex items-start gap-1.5 font-semibold text-warning-text">
                        <ShieldAlert
                          className="mt-0.5 h-3.5 w-3.5 shrink-0"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                        <span>{t('environment.hookPolicyWarningTitle')}</span>
                      </div>
                      <p className="text-primary">
                        {t('environment.hookPolicyWarningDesc', {
                          policy: hook.executionPolicy ?? 'Restricted',
                        })}
                      </p>
                      <code className="font-mono-ops block rounded-[var(--radius-chip)] border border-border-subtle bg-surface px-2 py-1 text-xs text-primary">
                        <bdi dir="ltr">
                          {hook.policyPreviewCommand ??
                            'Set-ExecutionPolicy RemoteSigned -Scope CurrentUser'}
                        </bdi>
                      </code>
                      <div className="flex items-start gap-2 pt-1">
                        <input
                          id={consentInputId}
                          type="checkbox"
                          checked={consentChecked}
                          data-testid={`shell-policy-consent-${hook.shell}`}
                          onChange={(e) =>
                            setPolicyConsents((prev) => ({
                              ...prev,
                              [hook.shell]: e.target.checked,
                            }))
                          }
                          className="mt-0.5 h-4 w-4 shrink-0 accent-[var(--brand-accent)]"
                        />
                        <label
                          htmlFor={consentInputId}
                          className="text-xs leading-4 font-medium text-primary cursor-pointer"
                        >
                          {t('environment.hookPolicyConsentLabel')}
                        </label>
                      </div>
                    </div>
                  ) : null}

                  {/* Git Bash Clean PATH Restore Note */}
                  {hook.shell === 'git_bash' ? (
                    <p className="rounded-[var(--radius-chip)] border border-info-border bg-info-bg px-2.5 py-2 text-xs leading-4 text-primary">
                      {t('environment.hookGitBashNote')}
                    </p>
                  ) : null}

                  {/* Collapsible CodeWellDark Hook Snippet Preview */}
                  <div>
                    <button
                      type="button"
                      aria-expanded={snippetOpen}
                      onClick={() =>
                        setExpandedSnippets((prev) => ({
                          ...prev,
                          [hook.shell]: !prev[hook.shell],
                        }))
                      }
                      className="inline-flex items-center gap-1 text-xs font-medium text-brand-text hover:underline cursor-pointer"
                    >
                      {snippetOpen ? (
                        <ChevronDown className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      ) : (
                        <ChevronRight
                          className="rtl-mirror h-3.5 w-3.5 rtl:rotate-180"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                      )}
                      <span>{t('environment.hookPreviewToggle')}</span>
                    </button>

                    {snippetOpen ? (
                      <div className="mt-2">
                        <CodeWellDark>
                          <pre className="whitespace-pre-wrap">
                            <bdi dir="ltr">{hook.hookSnippetPreview}</bdi>
                          </pre>
                        </CodeWellDark>
                      </div>
                    ) : null}
                  </div>
                </div>

                <div className="flex items-center justify-end gap-2 border-t border-border-subtle pt-3">
                  {hook.installed ? (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={isBusy}
                      data-testid={`shell-hook-uninstall-${hook.shell}`}
                      onClick={() => {
                        void handleUninstallHook(hook);
                      }}
                    >
                      {t('environment.hookUninstallBtn')}
                    </Button>
                  ) : (
                    <Button
                      variant="primary"
                      size="sm"
                      disabled={isBusy || installBlocked}
                      data-testid={`shell-hook-install-${hook.shell}`}
                      onClick={() => {
                        void handleInstallHook(hook);
                      }}
                    >
                      {t('environment.hookInstallBtn')}
                    </Button>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      </section>

      {/* Section 3: Visual Windows PATH Editor (AC-CLI-02) */}
      <section
        data-testid="env-path-editor-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <h3 className="text-[14px] font-semibold text-primary">{t('environment.pathTitle')}</h3>
            <p className="text-xs text-muted">{t('environment.pathSubtitle')}</p>
          </div>

          {pathSnapshot ? (
            <div className="flex flex-wrap items-center gap-2">
              {pathSnapshot.staleCount > 0 ? (
                <Badge tone="warning" data-testid="path-stale-count-badge">
                  {t('environment.pathStaleSummary', { count: pathSnapshot.staleCount })}
                </Badge>
              ) : null}
              {pathSnapshot.duplicateCount > 0 ? (
                <Badge tone="warning" data-testid="path-duplicate-count-badge">
                  {t('environment.pathDuplicateSummary', {
                    count: pathSnapshot.duplicateCount,
                  })}
                </Badge>
              ) : null}
              {pathSnapshot.staleCount === 0 && pathSnapshot.duplicateCount === 0 ? (
                <Badge tone="running">{t('environment.pathCleanSummary')}</Badge>
              ) : null}
            </div>
          ) : null}
        </div>

        <Tabs
          items={pathTabs}
          value={pathTab}
          onValueChange={(id) => setPathTab(id as PathTabId)}
          ariaLabel={t('environment.pathTitle')}
          idPrefix="env-path-tab"
        />

        {pathTab === 'user' && pathSnapshot ? (
          <div className="space-y-3" data-testid="env-user-path-pane">
            <form
              onSubmit={(e) => void handleAddUserPath(e)}
              className="flex flex-wrap items-end gap-2"
            >
              <Input
                label={t('environment.pathAddLabel')}
                value={newPathEntry}
                onChange={(e) => setNewPathEntry(e.target.value)}
                placeholder={t('environment.pathAddPlaceholder')}
                spellCheck={false}
                autoCorrect="off"
                autoCapitalize="none"
                data-testid="env-path-add-input"
                wrapperClassName="flex-1 min-w-[260px]"
              />
              <Button
                type="submit"
                variant="outline"
                size="md"
                disabled={pathBusy || !newPathEntry.trim()}
                data-testid="env-path-add-btn"
              >
                <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('environment.pathAddBtn')}</span>
              </Button>
            </form>

            <ol className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
              {pathSnapshot.userEntries.map((entry, idx) => (
                <li
                  key={`${entry.rawPath}-${idx}`}
                  data-testid={`user-path-row-${idx}`}
                  className={[
                    'flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs',
                    !entry.existsOnDisk ? 'bg-warning-bg' : '',
                  ].join(' ')}
                >
                  <div className="flex min-w-0 flex-1 flex-wrap items-center gap-2">
                    <MonoChip>{idx + 1}</MonoChip>
                    <span className="font-mono-ops break-all font-medium text-primary">
                      <bdi dir="ltr">{entry.rawPath}</bdi>
                    </span>
                    {entry.isMyenvManaged ? (
                      <Badge tone="info" dot={false}>
                        {t('environment.pathManagedBadge')}
                      </Badge>
                    ) : null}
                    {!entry.existsOnDisk ? (
                      <Badge tone="warning" dot={false}>
                        <span className="inline-flex items-center gap-1">
                          <AlertTriangle className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                          <span>{t('environment.pathStaleBadge')}</span>
                        </span>
                      </Badge>
                    ) : null}
                    {entry.isDuplicate ? (
                      <Badge tone="warning" dot={false}>
                        {t('environment.pathDuplicateBadge')}
                      </Badge>
                    ) : null}
                  </div>

                  <div className="flex shrink-0 items-center gap-1">
                    <Button
                      variant="outline"
                      size="icon"
                      disabled={pathBusy || idx === 0}
                      aria-label={t('environment.pathMoveUp', { path: entry.rawPath })}
                      onClick={() => {
                        void handleMoveUserPath(idx, -1);
                      }}
                    >
                      <ArrowUp className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    </Button>
                    <Button
                      variant="outline"
                      size="icon"
                      disabled={pathBusy || idx === pathSnapshot.userEntries.length - 1}
                      aria-label={t('environment.pathMoveDown', { path: entry.rawPath })}
                      onClick={() => {
                        void handleMoveUserPath(idx, 1);
                      }}
                    >
                      <ArrowDown className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      disabled={pathBusy}
                      data-testid={`user-path-delete-${idx}`}
                      aria-label={t('environment.pathDelete', { path: entry.rawPath })}
                      onClick={() => {
                        void handleDeleteUserPath(idx);
                      }}
                    >
                      <Trash2
                        className="h-3.5 w-3.5 text-error-text"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                    </Button>
                  </div>
                </li>
              ))}
            </ol>
          </div>
        ) : null}

        {pathTab === 'system' && pathSnapshot ? (
          <div className="space-y-3" data-testid="env-system-path-pane">
            <AlertBanner tone="info" description={t('environment.pathSystemNotice')} />
            <ol className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle bg-subtle">
              {pathSnapshot.systemEntries.map((entry, idx) => (
                <li
                  key={`${entry.rawPath}-${idx}`}
                  className="flex items-center gap-2 px-3 py-2 text-xs"
                >
                  <MonoChip>{idx + 1}</MonoChip>
                  <span className="font-mono-ops break-all text-primary">
                    <bdi dir="ltr">{entry.rawPath}</bdi>
                  </span>
                </li>
              ))}
            </ol>
          </div>
        ) : null}
      </section>

      {/* Section 4: Dev Toolchains Strip */}
      <section
        data-testid="env-toolchains-section"
        className="space-y-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex items-center gap-2">
          <Wrench className="h-4 w-4 text-brand-accent" strokeWidth={1.5} aria-hidden="true" />
          <div>
            <h3 className="text-[14px] font-semibold text-primary">
              {t('environment.toolchainsTitle')}
            </h3>
            <p className="text-xs text-muted">{t('environment.toolchainsSubtitle')}</p>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {toolchains.map((tool) => (
            <article
              key={tool.id}
              data-testid={`toolchain-card-${tool.id}`}
              className="flex flex-col justify-between gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[13px] font-semibold text-primary">{tool.name}</span>
                    {tool.version ? <MonoChip>{tool.version}</MonoChip> : null}
                  </div>
                  <p className="mt-1 text-xs text-muted">{tool.note}</p>
                </div>
                <Badge
                  tone={!tool.installed ? 'neutral' : tool.enabled ? 'running' : 'warning'}
                  dot={false}
                >
                  <span className="inline-flex items-center gap-1">
                    {tool.installed && tool.enabled ? (
                      <ShieldCheck className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                    ) : null}
                    <span>
                      {!tool.installed
                        ? t('environment.toolchainNotInstalled')
                        : tool.enabled
                          ? t('environment.toolchainEnabled')
                          : t('environment.toolchainOnDemand')}
                    </span>
                  </span>
                </Badge>
              </div>
              {tool.binaryPath ? (
                <p className="font-mono-ops truncate text-xs text-muted">
                  <bdi dir="ltr">{tool.binaryPath}</bdi>
                </p>
              ) : null}
            </article>
          ))}
        </div>
      </section>
    </div>
  );
}
