import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  Play,
  Plus,
  Save,
  ShieldAlert,
  Square,
  Star,
  Trash2,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { isTauriRuntime } from '@/lib/ipc';
import {
  dashboardGetTopology,
  getPreviewSitesSync,
  getPreviewStartupGroupsSync,
  sitesList,
  startupGroupsDelete,
  startupGroupsList,
  startupGroupsSave,
  startupGroupsSetDefault,
  startupGroupsStart,
  startupGroupsStop,
  startupGroupsValidateConflicts,
  type SiteRecord,
  type StartupFailurePolicy,
  type StartupGroupConflictReport,
  type StartupGroupItemInput,
  type StartupGroupRecord,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

const COLOR_SWATCHES = [
  { hex: '#0284C7', label: 'Sky Blue' },
  { hex: '#0D9488', label: 'Teal' },
  { hex: '#D97706', label: 'Amber' },
  { hex: '#7C3AED', label: 'Violet' },
  { hex: '#DC2626', label: 'Crimson' },
  { hex: '#475569', label: 'Slate' },
];

const AVAILABLE_SERVICES: Array<{ id: string; label: string; version: string; ports: string }> = [
  { id: 'nginx', label: 'Nginx', version: '1.27.4', ports: ':80 / :443' },
  { id: 'apache', label: 'Apache HTTP Server', version: '2.4.62', ports: ':80 / :443' },
  { id: 'caddy', label: 'Caddy', version: '2.8.4', ports: ':80 / :443' },
  { id: 'php', label: 'PHP-FPM', version: '8.4.5', ports: ':9500 / :9600' },
  { id: 'mysql', label: 'MySQL', version: '8.4.3', ports: ':3306' },
  { id: 'mariadb', label: 'MariaDB', version: '11.4.4', ports: ':3307' },
  { id: 'postgresql', label: 'PostgreSQL', version: '17.2', ports: ':5432' },
  { id: 'mongodb', label: 'MongoDB', version: '8.0.4', ports: ':27017' },
  { id: 'qdrant', label: 'Qdrant', version: '1.13.4', ports: ':6333 / :6334' },
  { id: 'redis', label: 'Redis', version: '7.4.2', ports: ':6379' },
  { id: 'mailpit', label: 'Mailpit', version: '1.22.3', ports: ':1025 / :8025' },
  { id: 'meilisearch', label: 'Meilisearch', version: '1.12.8', ports: ':7700' },
  { id: 'ollama', label: 'Ollama', version: '0.6.2', ports: ':11434' },
];

interface DraftState {
  id: string | null;
  name: string;
  description: string;
  color: string;
  isDefault: boolean;
  failurePolicy: StartupFailurePolicy;
  items: StartupGroupItemInput[];
}

function recordToDraft(group: StartupGroupRecord): DraftState {
  return {
    id: group.id,
    name: group.name,
    description: group.description,
    color: group.color,
    isDefault: group.isDefault,
    failurePolicy: group.failurePolicy,
    items: group.items.map((item) => ({
      itemType: item.itemType,
      targetId: item.targetId,
      versionTag: item.versionTag ?? null,
    })),
  };
}

function serializeDraft(draft: DraftState): string {
  return JSON.stringify({
    id: draft.id,
    name: draft.name.trim(),
    description: draft.description.trim(),
    color: draft.color,
    isDefault: draft.isDefault,
    failurePolicy: draft.failurePolicy,
    items: draft.items.map((i) => ({
      itemType: i.itemType,
      targetId: i.targetId,
      versionTag: i.versionTag ?? null,
    })),
  });
}

export function StartupGroupsPage() {
  const { t } = useI18n();
  const addItemSelectId = useId();
  const deleteGuardReasonId = useId();

  const addToast = useAppStore((s) => s.addToast);
  const stackRevision = useAppStore((s) => s.stackRevision);
  const syncFromTopology = useAppStore((s) => s.syncFromTopology);
  const bumpStackRevision = useAppStore((s) => s.bumpStackRevision);

  const [groups, setGroups] = useState<StartupGroupRecord[]>(() =>
    isTauriRuntime() ? [] : getPreviewStartupGroupsSync(),
  );
  const [sites, setSites] = useState<SiteRecord[]>(() =>
    isTauriRuntime() ? [] : getPreviewSitesSync(),
  );
  const [selectedGroupId, setSelectedGroupId] = useState<string | null>(
    () => (isTauriRuntime() ? null : getPreviewStartupGroupsSync()[0]?.id ?? null),
  );
  const [draft, setDraft] = useState<DraftState>(() => {
    const initial = isTauriRuntime() ? undefined : getPreviewStartupGroupsSync()[0];
    return initial
      ? recordToDraft(initial)
      : {
          id: null,
          name: '',
          description: '',
          color: '#0284C7',
          isDefault: false,
          failurePolicy: 'stop',
          items: [],
        };
  });

  const [addChoice, setAddChoice] = useState('service_version::nginx::1.27.4');
  const [conflictReport, setConflictReport] = useState<StartupGroupConflictReport>({
    hasConflicts: false,
    conflicts: [],
  });
  const [saving, setSaving] = useState(false);
  const [busyGroupId, setBusyGroupId] = useState<string | null>(null);

  const refreshData = useCallback(async (keepSelectedId?: string | null) => {
    const [groupsRes, sitesRes] = await Promise.all([
      startupGroupsList(),
      sitesList(),
    ]);
    if (sitesRes.ok) setSites(sitesRes.data);
    if (groupsRes.ok) {
      setGroups(groupsRes.data);
      const targetId = keepSelectedId ?? selectedGroupId;
      const found =
        groupsRes.data.find((g) => g.id === targetId) ?? groupsRes.data[0] ?? null;
      if (found) {
        setSelectedGroupId(found.id);
        setDraft(recordToDraft(found));
      }
    }
  }, [selectedGroupId]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    void refreshData();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (stackRevision === 0) return;
    void startupGroupsList().then((res) => {
      if (res.ok) setGroups(res.data);
    });
  }, [stackRevision]);

  // Live conflict detector whenever draft.items changes
  useEffect(() => {
    let active = true;
    void startupGroupsValidateConflicts(draft.items).then((res) => {
      if (active && res.ok) {
        setConflictReport(res.data);
      }
    });
    return () => {
      active = false;
    };
  }, [draft.items]);

  const selectedGroup = useMemo(
    () => groups.find((g) => g.id === selectedGroupId) ?? null,
    [groups, selectedGroupId],
  );

  const isDirty = useMemo(() => {
    if (!draft.id) {
      return draft.name.trim().length > 0;
    }
    if (!selectedGroup) return false;
    return serializeDraft(draft) !== serializeDraft(recordToDraft(selectedGroup));
  }, [draft, selectedGroup]);

  // PRD §4.4 Operational Guard: block deleting a running Default Startup Group
  const isDeleteBlocked = Boolean(
    selectedGroup && selectedGroup.isDefault && selectedGroup.runningCount > 0,
  );

  const resolveItemDisplay = (item: StartupGroupItemInput): { name: string; meta: string } => {
    if (item.itemType === 'service_version') {
      const svc = AVAILABLE_SERVICES.find((s) => s.id === item.targetId);
      return {
        name: svc?.label ?? item.targetId,
        meta: [item.versionTag ?? svc?.version, svc?.ports].filter(Boolean).join(' · '),
      };
    }
    const site = sites.find((s) => s.id === item.targetId);
    return {
      name: site?.domain ?? item.targetId,
      meta: site ? `${site.framework}${site.devPort ? ` · :${site.devPort}` : ''}` : 'site',
    };
  };

  const handleSelectGroup = (group: StartupGroupRecord) => {
    setSelectedGroupId(group.id);
    setDraft(recordToDraft(group));
  };

  const handleCreateNewDraft = () => {
    setSelectedGroupId(null);
    setDraft({
      id: null,
      name: '',
      description: '',
      color: '#0D9488',
      isDefault: false,
      failurePolicy: 'stop',
      items: [],
    });
  };

  const handleAddItem = () => {
    const [itemType, targetId, versionTag] = addChoice.split('::');
    if (!itemType || !targetId) return;
    setDraft((prev) => ({
      ...prev,
      items: [
        ...prev.items,
        {
          itemType: itemType as 'service_version' | 'site_project',
          targetId,
          versionTag: versionTag || null,
        },
      ],
    }));
  };

  const handleMoveItem = (index: number, delta: -1 | 1) => {
    const targetIdx = index + delta;
    if (targetIdx < 0 || targetIdx >= draft.items.length) return;
    setDraft((prev) => {
      const next = [...prev.items];
      const [moved] = next.splice(index, 1);
      if (moved) {
        next.splice(targetIdx, 0, moved);
      }
      return { ...prev, items: next };
    });
  };

  const handleRemoveItem = (index: number) => {
    setDraft((prev) => ({
      ...prev,
      items: prev.items.filter((_, idx) => idx !== index),
    }));
  };

  const syncGlobalTopology = async () => {
    const topo = await dashboardGetTopology();
    if (topo.ok) {
      syncFromTopology(topo.data);
      bumpStackRevision();
    }
  };

  const handleSave = async () => {
    if (!isDirty || !draft.name.trim()) return;
    setSaving(true);
    const res = await startupGroupsSave({
      id: draft.id,
      name: draft.name.trim(),
      description: draft.description.trim(),
      color: draft.color,
      isDefault: draft.isDefault,
      failurePolicy: draft.failurePolicy,
      items: draft.items,
    });
    setSaving(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    await refreshData(res.data.id);
    await syncGlobalTopology();
    addToast({
      tone: 'success',
      title: t('startupGroups.savedToastTitle'),
      description: t('startupGroups.savedToastDesc', {
        name: res.data.name,
        count: res.data.items.length,
      }),
    });
  };

  const handleRunGroup = async (group: StartupGroupRecord, action: 'start' | 'stop') => {
    setBusyGroupId(group.id);
    const res =
      action === 'start'
        ? await startupGroupsStart(group.id)
        : await startupGroupsStop(group.id);
    setBusyGroupId(null);

    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }

    await refreshData(selectedGroupId);
    await syncGlobalTopology();
    addToast({
      tone: res.data.allSucceeded ? 'success' : 'error',
      title:
        action === 'start'
          ? t('startupGroups.startedToastTitle')
          : t('startupGroups.stoppedToastTitle'),
      description:
        res.data.steps[0]?.message ?? `${group.name} (${action})`,
    });
  };

  const handleSetDefault = async (group: StartupGroupRecord) => {
    setBusyGroupId(group.id);
    const res = await startupGroupsSetDefault(group.id);
    setBusyGroupId(null);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    await refreshData(group.id);
    await syncGlobalTopology();
    addToast({
      tone: 'success',
      title: t('startupGroups.defaultToastTitle'),
      description: t('startupGroups.defaultToastDesc', { name: res.data.name }),
    });
  };

  const handleDeleteGroup = async () => {
    if (!selectedGroup || isDeleteBlocked) return;
    setBusyGroupId(selectedGroup.id);
    const res = await startupGroupsDelete(selectedGroup.id, false);
    setBusyGroupId(null);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    addToast({
      tone: 'success',
      title: t('startupGroups.deletedToastTitle'),
      description: selectedGroup.name,
    });
    await refreshData(null);
    await syncGlobalTopology();
  };

  return (
    <div
      data-testid="startup-groups-page"
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
    >
      {/* Header */}
      <section className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="space-y-1">
          <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
            {t('startupGroups.title')}
          </h2>
          <p className="text-xs leading-4 text-muted">{t('startupGroups.subtitle')}</p>
        </div>

        <Button
          variant="primary"
          size="md"
          data-testid="startup-groups-new-btn"
          onClick={handleCreateNewDraft}
        >
          <Plus className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
          <span>{t('startupGroups.newGroup')}</span>
        </Button>
      </section>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        {/* Master Group List */}
        <section
          aria-label={t('startupGroups.title')}
          className="space-y-3 lg:col-span-5"
        >
          {groups.map((group) => {
            const isSelected = selectedGroupId === group.id;
            const isRunning = group.runningCount > 0;
            const isBusy = busyGroupId === group.id;
            return (
              <article
                key={group.id}
                data-testid={`startup-group-card-${group.id}`}
                className={[
                  'rounded-[var(--radius-card)] border bg-surface p-4 shadow-[var(--shadow-card)]',
                  'transition-colors duration-150 ease-[var(--ease-standard)]',
                  isSelected ? 'border-brand-accent bg-brand-wash' : 'border-border-subtle',
                ].join(' ')}
              >
                <div className="flex items-start justify-between gap-2">
                  <button
                    type="button"
                    aria-pressed={isSelected}
                    onClick={() => handleSelectGroup(group)}
                    className="flex min-w-0 flex-1 items-start gap-2.5 text-start cursor-pointer"
                  >
                    <span
                      aria-hidden="true"
                      style={{ backgroundColor: group.color }}
                      className="mt-1.5 h-2.5 w-2.5 shrink-0 rounded-full"
                    />
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="truncate text-[14px] font-semibold text-primary">
                          {group.name}
                        </span>
                        {group.isDefault ? (
                          <Badge tone="info" dot={false}>
                            {t('startupGroups.defaultBadge')}
                          </Badge>
                        ) : null}
                      </div>
                      {group.description ? (
                        <p className="mt-1 text-xs leading-4 text-muted">
                          {group.description}
                        </p>
                      ) : null}
                    </div>
                  </button>

                  <Badge tone={isRunning ? 'running' : 'neutral'}>
                    {t('startupGroups.runningSummary', {
                      running: group.runningCount,
                      total: group.totalCount,
                    })}
                  </Badge>
                </div>

                <div className="mt-3 flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-3">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                      variant="primary"
                      size="sm"
                      disabled={isBusy}
                      data-testid={`startup-group-start-${group.id}`}
                      onClick={() => {
                        void handleRunGroup(group, 'start');
                      }}
                    >
                      <Play className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                      <span>{t('startupGroups.startGroup')}</span>
                    </Button>
                    <Button
                      variant="destructive"
                      size="sm"
                      disabled={isBusy || !isRunning}
                      data-testid={`startup-group-stop-${group.id}`}
                      onClick={() => {
                        void handleRunGroup(group, 'stop');
                      }}
                    >
                      <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                      <span>{t('startupGroups.stopGroup')}</span>
                    </Button>
                  </div>

                  {!group.isDefault ? (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={isBusy}
                      onClick={() => {
                        void handleSetDefault(group);
                      }}
                    >
                      <Star className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      <span>{t('startupGroups.setDefault')}</span>
                    </Button>
                  ) : null}
                </div>
              </article>
            );
          })}
        </section>

        {/* Group Builder Pane */}
        <section
          data-testid="startup-group-builder"
          className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)] lg:col-span-7"
        >
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-3">
            <h3 className="text-[15px] font-semibold text-primary">
              {t('startupGroups.builderTitle')}
            </h3>
            <div className="flex items-center gap-2">
              {!isDirty ? (
                <span className="text-xs text-muted">{t('startupGroups.cleanStateHint')}</span>
              ) : null}
              <Button
                variant="primary"
                size="sm"
                disabled={!isDirty || saving || !draft.name.trim()}
                data-testid="startup-group-save-btn"
                onClick={() => {
                  void handleSave();
                }}
              >
                <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>
                  {saving ? t('startupGroups.saving') : t('startupGroups.saveChanges')}
                </span>
              </Button>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <Input
              label={t('startupGroups.nameLabel')}
              value={draft.name}
              placeholder={t('startupGroups.namePlaceholder')}
              data-testid="startup-group-name-input"
              onChange={(e) => setDraft((prev) => ({ ...prev, name: e.target.value }))}
            />
            <Input
              label={t('startupGroups.descriptionLabel')}
              value={draft.description}
              placeholder={t('startupGroups.descriptionPlaceholder')}
              onChange={(e) =>
                setDraft((prev) => ({ ...prev, description: e.target.value }))
              }
            />
          </div>

          {/* Color Swatch Picker & Failure Policy */}
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <fieldset className="space-y-2">
              <legend className="text-xs font-medium text-primary">
                {t('startupGroups.colorLabel')}
              </legend>
              <div className="flex flex-wrap items-center gap-2">
                {COLOR_SWATCHES.map((swatch) => {
                  const active = draft.color === swatch.hex;
                  return (
                    <button
                      key={swatch.hex}
                      type="button"
                      aria-label={swatch.label}
                      aria-pressed={active}
                      onClick={() => setDraft((prev) => ({ ...prev, color: swatch.hex }))}
                      className={[
                        'inline-flex h-7 w-7 items-center justify-center rounded-full border-2 cursor-pointer',
                        active ? 'border-primary scale-105' : 'border-transparent',
                      ].join(' ')}
                    >
                      <span
                        aria-hidden="true"
                        style={{ backgroundColor: swatch.hex }}
                        className="h-5 w-5 rounded-full"
                      />
                    </button>
                  );
                })}
              </div>
            </fieldset>

            <fieldset className="space-y-2">
              <legend className="text-xs font-medium text-primary">
                {t('startupGroups.failurePolicyLabel')}
              </legend>
              <div className="flex flex-wrap items-center gap-2">
                {(['stop', 'continue'] as const).map((policy) => {
                  const active = draft.failurePolicy === policy;
                  return (
                    <button
                      key={policy}
                      type="button"
                      aria-pressed={active}
                      onClick={() =>
                        setDraft((prev) => ({ ...prev, failurePolicy: policy }))
                      }
                      className={[
                        'rounded-[var(--radius-control)] border px-3 py-1.5 text-xs font-medium cursor-pointer',
                        active
                          ? 'border-brand-accent bg-brand-wash font-semibold text-primary'
                          : 'border-border-strong bg-elevated text-muted hover:bg-hover hover:text-primary',
                      ].join(' ')}
                    >
                      {policy === 'stop'
                        ? t('startupGroups.policyStop')
                        : t('startupGroups.policyContinue')}
                    </button>
                  );
                })}
              </div>
            </fieldset>
          </div>

          {/* Live Conflict Detector Strip */}
          <div data-testid="startup-group-conflict-strip">
            {conflictReport.hasConflicts ? (
              <AlertBanner
                tone="warning"
                title={t('startupGroups.conflictsTitle', {
                  count: conflictReport.conflicts.length,
                })}
              >
                <ul className="mt-1 space-y-1 text-xs text-primary">
                  {conflictReport.conflicts.map((conflict, idx) => (
                    <li
                      key={`${conflict.port}-${conflict.leftItem}-${conflict.rightItem}-${idx}`}
                      className="flex flex-wrap items-center gap-1.5"
                    >
                      {conflict.port > 0 ? (
                        <MonoChip emphasis="primary">:{conflict.port}</MonoChip>
                      ) : null}
                      <span>{conflict.reason}</span>
                    </li>
                  ))}
                </ul>
              </AlertBanner>
            ) : (
              <div className="flex items-center gap-2 rounded-[var(--radius-control)] border border-running-border bg-running-bg px-3 py-2 text-xs font-medium text-running-text">
                <CheckCircle2 className="h-4 w-4 shrink-0" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('startupGroups.conflictsClean')}</span>
              </div>
            )}
          </div>

          {/* Ordered Items List */}
          <div className="space-y-2">
            <h4 className="text-[13px] font-semibold text-primary">
              {t('startupGroups.itemsTitle', { count: draft.items.length })}
            </h4>

            {draft.items.length === 0 ? (
              <p className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs text-muted">
                {t('startupGroups.itemsEmpty')}
              </p>
            ) : (
              <ol className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
                {draft.items.map((item, idx) => {
                  const display = resolveItemDisplay(item);
                  return (
                    <li
                      key={`${item.itemType}-${item.targetId}-${idx}`}
                      data-testid={`startup-item-row-${idx}`}
                      className="flex items-center justify-between gap-2 px-3 py-2 text-xs"
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <MonoChip>{idx + 1}</MonoChip>
                        <div className="min-w-0">
                          <div className="truncate font-semibold text-primary">
                            {display.name}
                          </div>
                          {display.meta ? (
                            <div className="font-mono-ops text-xs text-muted">
                              <bdi dir="ltr">{display.meta}</bdi>
                            </div>
                          ) : null}
                        </div>
                      </div>

                      <div className="flex shrink-0 items-center gap-1">
                        <Button
                          variant="outline"
                          size="icon"
                          disabled={idx === 0}
                          aria-label={t('startupGroups.moveUp', { name: display.name })}
                          onClick={() => handleMoveItem(idx, -1)}
                        >
                          <ArrowUp className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        </Button>
                        <Button
                          variant="outline"
                          size="icon"
                          disabled={idx === draft.items.length - 1}
                          aria-label={t('startupGroups.moveDown', { name: display.name })}
                          onClick={() => handleMoveItem(idx, 1)}
                        >
                          <ArrowDown className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={t('startupGroups.removeItem', { name: display.name })}
                          onClick={() => handleRemoveItem(idx)}
                        >
                          <Trash2 className="h-3.5 w-3.5 text-error-text" strokeWidth={1.5} aria-hidden="true" />
                        </Button>
                      </div>
                    </li>
                  );
                })}
              </ol>
            )}

            {/* Add Service / Site Picker */}
            <div className="flex flex-wrap items-end gap-2 pt-2">
              <div className="flex flex-1 flex-col min-w-[220px]">
                <label
                  htmlFor={addItemSelectId}
                  className="mb-1.5 text-xs font-medium text-muted"
                >
                  {t('startupGroups.addItemLabel')}
                </label>
                <select
                  id={addItemSelectId}
                  value={addChoice}
                  onChange={(e) => setAddChoice(e.target.value)}
                  data-testid="startup-group-add-select"
                  className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-xs text-primary"
                >
                  <optgroup label={t('startupGroups.addServiceGroup')}>
                    {AVAILABLE_SERVICES.map((svc) => (
                      <option
                        key={svc.id}
                        value={`service_version::${svc.id}::${svc.version}`}
                      >
                        {svc.label} ({svc.version} · {svc.ports})
                      </option>
                    ))}
                  </optgroup>
                  <optgroup label={t('startupGroups.addSiteGroup')}>
                    {sites.map((site) => (
                      <option
                        key={site.id}
                        value={`site_project::${site.id}::${site.phpVersion ?? site.nodeVersion ?? ''}`}
                      >
                        {site.domain} ({site.framework})
                      </option>
                    ))}
                  </optgroup>
                </select>
              </div>
              <Button
                variant="outline"
                size="md"
                data-testid="startup-group-add-item-btn"
                onClick={handleAddItem}
              >
                <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('startupGroups.addItemBtn')}</span>
              </Button>
            </div>
          </div>

          {/* Delete Group Section with Running Default Guard */}
          {selectedGroup ? (
            <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border-subtle pt-4">
              <div className="min-w-0 flex-1">
                {isDeleteBlocked ? (
                  <p
                    id={deleteGuardReasonId}
                    className="inline-flex items-start gap-1.5 text-xs leading-4 text-warning-text"
                  >
                    <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('startupGroups.deleteBlockedReason')}</span>
                  </p>
                ) : null}
              </div>

              <Button
                variant="destructive"
                size="sm"
                disabled={isDeleteBlocked || busyGroupId === selectedGroup.id}
                aria-describedby={isDeleteBlocked ? deleteGuardReasonId : undefined}
                data-testid="startup-group-delete-btn"
                onClick={() => {
                  void handleDeleteGroup();
                }}
              >
                <Trash2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('startupGroups.deleteGroup')}</span>
              </Button>
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}
