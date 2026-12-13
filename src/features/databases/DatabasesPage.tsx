import { useCallback, useEffect, useId, useMemo, useState, type FormEvent } from 'react';
import { Archive, ChevronDown, Copy, ExternalLink, Lock, Plus, Trash2 } from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import { DatabaseSnapshotsModal } from '@/features/databases/DatabaseSnapshotsModal';
import { DeleteDatabaseModal } from '@/features/databases/DeleteDatabaseModal';
import {
  databasesCreate,
  databasesList,
  databasesListEngines,
  databasesOpenAdminUi,
  databasesToggleMongoRs0,
  type AdminUiKind,
  type DatabaseItem,
  type DbEngineStatus,
  type PortableDbEngineId,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

const ENGINE_TO_VENDOR: Record<PortableDbEngineId, VendorKey> = {
  mysql: 'mysql',
  mariadb: 'mariadb',
  postgresql: 'postgresql',
  sqlite: 'sqlite',
  mongodb: 'mongodb',
  qdrant: 'qdrant',
};

function formatBytesMb(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 MB';
  const mb = bytes / (1024 * 1024);
  return mb >= 100 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}

export function DatabasesPage() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const tableCaptionId = useId();

  const [engines, setEngines] = useState<DbEngineStatus[]>([]);
  const [selectedEngineId, setSelectedEngineId] = useState<PortableDbEngineId>('mysql');
  const [databases, setDatabases] = useState<DatabaseItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [newDbName, setNewDbName] = useState('');
  const [newSqlitePath, setNewSqlitePath] = useState('');
  const [creatingDb, setCreatingDb] = useState(false);
  const [togglingRs0, setTogglingRs0] = useState(false);

  const [externalMenuOpen, setExternalMenuOpen] = useState(false);
  const [snapshotsDbName, setSnapshotsDbName] = useState<string | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<DatabaseItem | null>(null);

  const loadEnginesAndDbs = useCallback(async (engineToLoad: PortableDbEngineId) => {
    setLoadError(null);
    const [enginesRes, dbsRes] = await Promise.all([
      databasesListEngines(),
      databasesList(engineToLoad),
    ]);
    if (!enginesRes.ok) {
      setLoadError(`${enginesRes.error.code}: ${enginesRes.error.message}`);
    } else {
      setEngines(enginesRes.data);
    }
    if (dbsRes.ok) {
      setDatabases(dbsRes.data);
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    void loadEnginesAndDbs(selectedEngineId);
  }, [selectedEngineId, loadEnginesAndDbs]);

  const activeEngine = useMemo(
    () => engines.find((e) => e.engine === selectedEngineId) ?? engines[0] ?? null,
    [engines, selectedEngineId],
  );

  const handleCreateDatabase = async (event: FormEvent) => {
    event.preventDefault();
    const clean = newDbName.trim();
    if (!clean) return;
    setCreatingDb(true);
    const res = await databasesCreate(
      selectedEngineId,
      clean,
      selectedEngineId === 'sqlite' && newSqlitePath.trim() ? newSqlitePath.trim() : null,
    );
    setCreatingDb(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setNewDbName('');
    setNewSqlitePath('');
    await loadEnginesAndDbs(selectedEngineId);
    addToast({
      tone: 'success',
      title: t('databases.createdToastTitle'),
      description: `${res.data.name} (${selectedEngineId})`,
    });
  };

  const handleToggleMongoRs0 = async (next: boolean) => {
    setTogglingRs0(true);
    const res = await databasesToggleMongoRs0(next);
    setTogglingRs0(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setEngines((prev) => prev.map((e) => (e.engine === 'mongodb' ? res.data : e)));
    addToast({
      tone: 'success',
      title: t('databases.mongoRs0Updated'),
      description: res.data.dsnExample,
    });
  };

  const handleLaunchAdminUi = async (tool: AdminUiKind, dbName?: string | null) => {
    setExternalMenuOpen(false);
    const res = await databasesOpenAdminUi(selectedEngineId, tool, dbName ?? null);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }

    if (tool === 'copy_dsn') {
      try {
        await navigator.clipboard?.writeText(res.data.targetUrlOrDsn);
      } catch {
        // Fallback: DSN still displayed inside toast description
      }
      addToast({
        tone: 'success',
        title: t('databases.dsnCopiedTitle'),
        description: res.data.targetUrlOrDsn,
      });
      return;
    }

    const fallbackNote = res.data.fallbackUsed ? ` (fallback: ${res.data.fallbackUsed})` : '';
    addToast({
      tone: 'success',
      title: t('databases.launcherSuccessTitle'),
      description: `${res.data.message}${fallbackNote}`,
    });
  };

  if (loading && !activeEngine) {
    return (
      <div
        aria-busy="true"
        data-testid="databases-loading"
        className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
      >
        <div className="h-44 animate-pulse rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4" />
        <p className="text-xs text-muted">{t('databases.loading')}</p>
      </div>
    );
  }

  return (
    <div
      data-testid="databases-page"
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
    >
      {/* Page Intro */}
      <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
              {t('databases.title')}
            </h2>
            <p className="mt-1 text-xs leading-4 text-muted">{t('databases.subtitle')}</p>
          </div>
          <Badge tone="info" dot={false}>
            6 v1.0 engines
          </Badge>
        </div>
      </section>

      {loadError ? (
        <AlertBanner
          tone="error"
          title={t('databases.errorTitle')}
          description={loadError}
          action={
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setLoading(true);
                void loadEnginesAndDbs(selectedEngineId);
              }}
            >
              {t('databases.retry')}
            </Button>
          }
        />
      ) : null}

      {/* 2-Pane Layout: Portable Engine Rail (6 Engines) + Selected Engine Workspace */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        {/* Left Pane: Exact 6 Portable Engines Rail */}
        <aside
          aria-label={t('databases.enginesLabel')}
          data-testid="databases-engine-rail"
          className="space-y-2 lg:col-span-4"
        >
          {engines.map((engine) => {
            const isSelected = engine.engine === selectedEngineId;
            return (
              <button
                key={engine.engine}
                type="button"
                aria-pressed={isSelected}
                data-testid={`db-engine-btn-${engine.engine}`}
                onClick={() => {
                  setSelectedEngineId(engine.engine);
                  setExternalMenuOpen(false);
                }}
                className={[
                  'flex w-full items-center justify-between gap-3 rounded-[var(--radius-card)] border p-3.5 text-start cursor-pointer',
                  'transition-colors duration-150 ease-[var(--ease-standard)]',
                  isSelected
                    ? 'border-brand-accent bg-brand-wash shadow-[var(--shadow-card)]'
                    : 'border-border-subtle bg-surface hover:bg-hover',
                ].join(' ')}
              >
                <div className="flex min-w-0 items-center gap-3">
                  <VendorTile vendor={ENGINE_TO_VENDOR[engine.engine]} size={32} />
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="truncate text-[13px] font-semibold text-primary">
                        {engine.name}
                      </span>
                      <MonoChip>{engine.version}</MonoChip>
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-1.5">
                      {engine.port ? (
                        <MonoChip>
                          :{engine.port}
                          {engine.secondaryPort ? ` / :${engine.secondaryPort}` : ''}
                        </MonoChip>
                      ) : (
                        <span className="text-xs text-muted">{t('databases.zeroDaemon')}</span>
                      )}
                      {engine.engine === 'mariadb' ? (
                        <Badge tone="info" dot={false}>
                          Parallel :3307
                        </Badge>
                      ) : null}
                      {engine.engine === 'mongodb' && engine.mongoReplicaSetRs0 ? (
                        <Badge tone="running" dot={false}>
                          rs0
                        </Badge>
                      ) : null}
                    </div>
                  </div>
                </div>

                <div className="flex shrink-0 flex-col items-end gap-1">
                  <Badge tone={engine.running ? 'running' : 'neutral'}>
                    {engine.running ? t('databases.statusRunning') : t('databases.statusStopped')}
                  </Badge>
                  <span className="font-mono-ops text-xs text-muted">
                    <bdi dir="ltr">{engine.databaseCount} DB</bdi>
                  </span>
                </div>
              </button>
            );
          })}
        </aside>

        {/* Right Pane: Engine Details, Smart Admin Launcher, Create DB & Table */}
        {activeEngine ? (
          <section className="space-y-4 lg:col-span-8">
            {/* Engine Overview Header */}
            <div className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="flex min-w-0 items-center gap-3">
                  <VendorTile vendor={ENGINE_TO_VENDOR[activeEngine.engine]} size={40} />
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <h3 className="text-[15px] font-semibold text-primary">
                        {activeEngine.name}
                      </h3>
                      <MonoChip emphasis="primary">{activeEngine.version}</MonoChip>
                      <Badge tone={activeEngine.running ? 'running' : 'neutral'}>
                        {activeEngine.running
                          ? t('databases.statusRunning')
                          : t('databases.statusStopped')}
                      </Badge>
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-2 text-xs text-muted">
                      {activeEngine.port ? (
                        <MonoChip>
                          :{activeEngine.port}
                          {activeEngine.secondaryPort ? ` / :${activeEngine.secondaryPort}` : ''}
                        </MonoChip>
                      ) : (
                        <span>{t('databases.zeroDaemon')}</span>
                      )}
                      {activeEngine.namedPipe ? (
                        <MonoChip>{activeEngine.namedPipe}</MonoChip>
                      ) : null}
                    </div>
                  </div>
                </div>

                {activeEngine.dataDirLocked ? (
                  <Badge tone="running" dot={false} data-testid="datadir-safety-lock-badge">
                    <span className="inline-flex items-center gap-1">
                      <Lock className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                      <span>{t('databases.dataDirLocked')}</span>
                    </span>
                  </Badge>
                ) : null}
              </div>

              {/* DataDir + Guard Reason + DSN */}
              <div className="grid grid-cols-1 gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs md:grid-cols-2">
                <div className="space-y-1">
                  <div className="font-medium text-muted">{t('databases.dataDirLabel')}</div>
                  <p className="font-mono-ops break-all text-primary">
                    <bdi dir="ltr">{activeEngine.dataDir}</bdi>
                  </p>
                  <p className="text-muted">{activeEngine.dataDirGuardReason}</p>
                </div>
                <div className="space-y-1">
                  <div className="font-medium text-muted">{t('databases.dsnLabel')}</div>
                  <p className="font-mono-ops break-all text-primary">
                    <bdi dir="ltr">{activeEngine.dsnExample}</bdi>
                  </p>
                </div>
              </div>

              {/* MongoDB 1-Node rs0 Toggle */}
              {activeEngine.engine === 'mongodb' ? (
                <div
                  data-testid="mongo-rs0-panel"
                  className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2.5"
                >
                  <div>
                    <p className="text-[13px] font-semibold text-primary">
                      {t('databases.mongoRs0Title')}
                    </p>
                    <p className="text-xs text-muted">{t('databases.mongoRs0Desc')}</p>
                  </div>
                  <Switch
                    accent="brand"
                    checked={activeEngine.mongoReplicaSetRs0}
                    disabled={togglingRs0}
                    onCheckedChange={(next) => {
                      void handleToggleMongoRs0(next);
                    }}
                    label={t('databases.mongoRs0Title')}
                    data-testid="mongo-rs0-switch"
                  />
                </div>
              ) : null}

              {/* Hybrid Smart Admin Launcher Toolbar */}
              <div
                data-testid="db-admin-launcher-toolbar"
                className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-3"
              >
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="primary"
                    size="sm"
                    data-testid="launch-dbgate-btn"
                    onClick={() => {
                      void handleLaunchAdminUi('dbgate');
                    }}
                  >
                    <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('databases.openDbGate')}</span>
                  </Button>

                  {activeEngine.engine === 'mysql' || activeEngine.engine === 'mariadb' ? (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        void handleLaunchAdminUi('phpmyadmin');
                      }}
                    >
                      <span>{t('databases.openPhpMyAdmin')}</span>
                    </Button>
                  ) : null}

                  {activeEngine.engine !== 'qdrant' ? (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        void handleLaunchAdminUi('adminer');
                      }}
                    >
                      <span>{t('databases.openAdminer')}</span>
                    </Button>
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => {
                        void handleLaunchAdminUi('qdrant_dashboard');
                      }}
                    >
                      <span>{t('databases.openQdrant')}</span>
                    </Button>
                  )}
                </div>

                {/* External Client Dropdown */}
                <div className="relative">
                  <Button
                    variant="outline"
                    size="sm"
                    aria-expanded={externalMenuOpen}
                    data-testid="external-client-dropdown-btn"
                    onClick={() => setExternalMenuOpen((prev) => !prev)}
                  >
                    <span>{t('databases.externalClient')}</span>
                    <ChevronDown className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  </Button>

                  {externalMenuOpen ? (
                    <div
                      role="menu"
                      data-testid="external-client-menu"
                      className="absolute end-0 top-9 z-30 flex min-w-[180px] flex-col gap-1 rounded-[var(--radius-control)] border border-border-subtle bg-elevated p-1.5 shadow-[var(--shadow-overlay)]"
                    >
                      {(
                        [
                          { id: 'tableplus', label: 'TablePlus' },
                          { id: 'dbeaver', label: 'DBeaver' },
                          { id: 'datagrip', label: 'DataGrip' },
                        ] as const
                      ).map((client) => (
                        <button
                          key={client.id}
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            void handleLaunchAdminUi(client.id);
                          }}
                          className="flex items-center gap-2 rounded-[var(--radius-chip)] px-2.5 py-1.5 text-start text-xs font-medium text-primary hover:bg-hover cursor-pointer"
                        >
                          <ExternalLink
                            className="h-3.5 w-3.5 text-muted"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                          <span>{client.label}</span>
                        </button>
                      ))}
                      <button
                        type="button"
                        role="menuitem"
                        data-testid="copy-dsn-menuitem"
                        onClick={() => {
                          void handleLaunchAdminUi('copy_dsn');
                        }}
                        className="flex items-center gap-2 rounded-[var(--radius-chip)] border-t border-border-subtle px-2.5 py-1.5 text-start text-xs font-medium text-brand-text hover:bg-hover cursor-pointer"
                      >
                        <Copy className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('databases.copyDsn')}</span>
                      </button>
                    </div>
                  ) : null}
                </div>
              </div>
            </div>

            {/* Create Database + Database Table */}
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface shadow-[var(--shadow-card)]">
              <form
                onSubmit={(e) => void handleCreateDatabase(e)}
                className="flex flex-wrap items-end gap-2 border-b border-border-subtle p-4"
              >
                <Input
                  label={t('databases.createTitle')}
                  value={newDbName}
                  onChange={(e) => setNewDbName(e.target.value)}
                  placeholder={t('databases.createPlaceholder')}
                  spellCheck={false}
                  autoCorrect="off"
                  autoCapitalize="none"
                  data-testid="create-db-name-input"
                  wrapperClassName="flex-1 min-w-[200px]"
                />
                {selectedEngineId === 'sqlite' ? (
                  <Input
                    label="SQLite path"
                    value={newSqlitePath}
                    onChange={(e) => setNewSqlitePath(e.target.value)}
                    placeholder={t('databases.sqlitePathPlaceholder')}
                    spellCheck={false}
                    autoCorrect="off"
                    autoCapitalize="none"
                    wrapperClassName="flex-1 min-w-[220px]"
                  />
                ) : null}
                <Button
                  type="submit"
                  variant="primary"
                  size="md"
                  disabled={creatingDb || !newDbName.trim()}
                  data-testid="create-db-submit-btn"
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{creatingDb ? t('databases.creating') : t('databases.createBtn')}</span>
                </Button>
              </form>

              {databases.length === 0 ? (
                <div className="p-6 text-center text-xs text-muted">
                  <p className="font-semibold text-primary">{t('databases.emptyDbTitle')}</p>
                  <p className="mt-1">{t('databases.emptyDbDesc')}</p>
                </div>
              ) : (
                <div
                  tabIndex={0}
                  role="region"
                  aria-labelledby={tableCaptionId}
                  className="overflow-x-auto"
                >
                  <table className="w-full border-collapse text-start text-[13px]">
                    <caption id={tableCaptionId} className="sr-only">
                      {t('databases.tableCaption')}
                    </caption>
                    <thead>
                      <tr className="border-b border-border-subtle bg-subtle text-xs font-medium text-muted">
                        <th scope="col" className="px-4 py-2.5 text-start">
                          {t('databases.colName')}
                        </th>
                        <th scope="col" className="px-3 py-2.5 text-start">
                          {t('databases.colMetrics')}
                        </th>
                        <th scope="col" className="px-3 py-2.5 text-start">
                          {t('databases.colSnapshots')}
                        </th>
                        <th scope="col" className="px-4 py-2.5 text-end">
                          {t('databases.colActions')}
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border-subtle">
                      {databases.map((db) => (
                        <tr
                          key={`${db.engine}-${db.name}`}
                          data-testid={`db-row-${db.name}`}
                          className="hover:bg-hover"
                        >
                          <th scope="row" className="px-4 py-2.5 text-start font-normal">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="font-mono-ops font-semibold text-primary">
                                <bdi dir="ltr">{db.name}</bdi>
                              </span>
                              {db.isSystemDb ? (
                                <Badge tone="neutral" dot={false}>
                                  {t('databases.systemBadge')}
                                </Badge>
                              ) : null}
                              {db.charset ? <MonoChip>{db.charset}</MonoChip> : null}
                            </div>
                            {db.filePath ? (
                              <p className="font-mono-ops mt-0.5 truncate text-xs text-muted">
                                <bdi dir="ltr">{db.filePath}</bdi>
                              </p>
                            ) : null}
                          </th>
                          <td className="font-mono-ops px-3 py-2.5 whitespace-nowrap text-xs text-muted">
                            <bdi dir="ltr">
                              {formatBytesMb(db.sizeBytes)} ·{' '}
                              {t('databases.tablesCount', { count: db.tablesOrCollections })}
                            </bdi>
                          </td>
                          <td className="px-3 py-2.5 whitespace-nowrap">
                            <Badge tone={db.snapshotCount > 0 ? 'info' : 'neutral'} dot={false}>
                              {t('databases.snapshotsCount', { count: db.snapshotCount })}
                            </Badge>
                          </td>
                          <td className="px-4 py-2.5 text-end whitespace-nowrap">
                            <div className="inline-flex items-center justify-end gap-1.5">
                              <Button
                                variant="outline"
                                size="sm"
                                data-testid={`db-snapshots-btn-${db.name}`}
                                onClick={() => setSnapshotsDbName(db.name)}
                              >
                                <Archive
                                  className="h-3.5 w-3.5"
                                  strokeWidth={1.5}
                                  aria-hidden="true"
                                />
                                <span>{t('databases.snapshotsBtn')}</span>
                              </Button>
                              <Button
                                variant="destructive"
                                size="sm"
                                disabled={db.isSystemDb}
                                data-testid={`db-delete-btn-${db.name}`}
                                onClick={() => setDeleteTarget(db)}
                              >
                                <Trash2
                                  className="h-3.5 w-3.5"
                                  strokeWidth={1.5}
                                  aria-hidden="true"
                                />
                                <span>{t('databases.deleteBtn')}</span>
                              </Button>
                            </div>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </section>
        ) : null}
      </div>

      {/* 42A Separate Snapshots & Confirmed Restore Modal */}
      <DatabaseSnapshotsModal
        open={Boolean(snapshotsDbName)}
        engine={selectedEngineId}
        databaseName={snapshotsDbName}
        onClose={() => setSnapshotsDbName(null)}
        onSnapshotsChanged={() => {
          void loadEnginesAndDbs(selectedEngineId);
        }}
      />

      {/* 42B Separate Typed-Confirm Delete Modal */}
      <DeleteDatabaseModal
        open={Boolean(deleteTarget)}
        engine={selectedEngineId}
        database={deleteTarget}
        onClose={() => setDeleteTarget(null)}
        onDropped={() => {
          void loadEnginesAndDbs(selectedEngineId);
        }}
      />
    </div>
  );
}
