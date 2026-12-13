import { useCallback, useEffect, useId, useState, type FormEvent } from 'react';
import { Archive, History, Plus, RotateCcw, ShieldCheck } from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { ModalBase } from '@/components/ui/ModalBase';
import { MonoChip } from '@/components/ui/MonoChip';
import {
  databasesCreateSnapshot,
  databasesListSnapshots,
  databasesRestoreSnapshotSafe,
  type DbSnapshotRecord,
  type PortableDbEngineId,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface DatabaseSnapshotsModalProps {
  open: boolean;
  engine: PortableDbEngineId;
  databaseName: string | null;
  onClose: () => void;
  onSnapshotsChanged: () => void;
}

function formatSizeMb(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 MB';
  const mb = bytes / (1024 * 1024);
  return mb >= 100 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}

export function DatabaseSnapshotsModal({
  open,
  engine,
  databaseName,
  onClose,
  onSnapshotsChanged,
}: DatabaseSnapshotsModalProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const autoSafetyCheckboxId = useId();

  const [snapshots, setSnapshots] = useState<DbSnapshotRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [label, setLabel] = useState('');
  const [creating, setCreating] = useState(false);

  // Mandatory 2-step restore confirmation (NO 1-click overwrite!)
  const [pendingRestore, setPendingRestore] = useState<DbSnapshotRecord | null>(null);
  const [autoPreRestoreSafety, setAutoPreRestoreSafety] = useState(true);
  const [restoring, setRestoring] = useState(false);

  const loadSnapshots = useCallback(async () => {
    if (!databaseName) return;
    setLoading(true);
    const res = await databasesListSnapshots(engine, databaseName);
    setLoading(false);
    if (res.ok) {
      setSnapshots(res.data);
    }
  }, [engine, databaseName]);

  useEffect(() => {
    if (!open || !databaseName) {
      setPendingRestore(null);
      setAutoPreRestoreSafety(true);
      setLabel('');
      return;
    }
    void loadSnapshots();
  }, [open, databaseName, loadSnapshots]);

  const handleCreateSnapshot = async (event: FormEvent) => {
    event.preventDefault();
    if (!databaseName) return;
    setCreating(true);
    const res = await databasesCreateSnapshot(
      engine,
      databaseName,
      label.trim() || `Snapshot ${databaseName}`,
      null,
    );
    setCreating(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setLabel('');
    setSnapshots((prev) => [res.data, ...prev]);
    onSnapshotsChanged();
    addToast({
      tone: 'success',
      title: t('databases.snapshotsModal.createdToastTitle'),
      description: res.data.filePath,
    });
  };

  const handleConfirmRestore = async () => {
    if (!pendingRestore) return;
    setRestoring(true);
    const res = await databasesRestoreSnapshotSafe(pendingRestore.id, autoPreRestoreSafety);
    setRestoring(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setPendingRestore(null);
    setAutoPreRestoreSafety(true);
    await loadSnapshots();
    onSnapshotsChanged();
    addToast({
      tone: 'success',
      title: t('databases.snapshotsModal.restoredToastTitle'),
      description: res.data.message,
    });
  };

  if (!databaseName) {
    return null;
  }

  return (
    <ModalBase
      open={open}
      onClose={onClose}
      title={t('databases.snapshotsModal.title', { name: databaseName })}
      description={t('databases.snapshotsModal.description')}
      size="lg"
      footer={
        pendingRestore ? (
          <>
            <Button
              variant="outline"
              disabled={restoring}
              onClick={() => {
                setPendingRestore(null);
                setAutoPreRestoreSafety(true);
              }}
            >
              {t('databases.snapshotsModal.cancelRestore')}
            </Button>
            <Button
              variant="primary"
              disabled={restoring}
              data-testid="confirm-restore-snapshot-btn"
              onClick={() => {
                void handleConfirmRestore();
              }}
            >
              <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {restoring
                  ? t('databases.snapshotsModal.restoring')
                  : t('databases.snapshotsModal.confirmRestoreBtn')}
              </span>
            </Button>
          </>
        ) : (
          <Button variant="outline" onClick={onClose}>
            {t('modal.close')}
          </Button>
        )
      }
    >
      {pendingRestore ? (
        <div data-testid="snapshot-restore-confirm-panel" className="space-y-4">
          <AlertBanner
            tone="warning"
            title={t('databases.snapshotsModal.confirmTitle')}
            description={t('databases.snapshotsModal.confirmDesc', {
              db: pendingRestore.databaseName,
              file: pendingRestore.filePath,
            })}
          />

          <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs space-y-1.5">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-semibold text-primary">{pendingRestore.label}</span>
              <MonoChip>{formatSizeMb(pendingRestore.sizeBytes)}</MonoChip>
            </div>
            <p className="font-mono-ops break-all text-muted">
              <bdi dir="ltr">{pendingRestore.filePath}</bdi>
            </p>
          </div>

          <div className="flex items-start gap-2.5 rounded-[var(--radius-control)] border border-running-border bg-running-bg p-3">
            <input
              id={autoSafetyCheckboxId}
              type="checkbox"
              checked={autoPreRestoreSafety}
              data-testid="auto-pre-restore-checkbox"
              onChange={(e) => setAutoPreRestoreSafety(e.target.checked)}
              className="mt-0.5 h-4 w-4 shrink-0 accent-[var(--brand-accent)]"
            />
            <div className="space-y-0.5">
              <label
                htmlFor={autoSafetyCheckboxId}
                className="text-xs font-semibold text-primary cursor-pointer"
              >
                {t('databases.snapshotsModal.autoSafetyLabel')}
              </label>
              <p className="text-xs text-muted">{t('databases.snapshotsModal.autoSafetyHint')}</p>
            </div>
          </div>
        </div>
      ) : (
        <div className="space-y-4" data-testid="snapshots-list-panel">
          {/* Create Snapshot Form */}
          <form
            onSubmit={(e) => void handleCreateSnapshot(e)}
            className="flex flex-wrap items-end gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3"
          >
            <Input
              label={t('databases.snapshotsModal.createLabel')}
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              placeholder={t('databases.snapshotsModal.createPlaceholder')}
              data-testid="create-snapshot-label-input"
              wrapperClassName="flex-1 min-w-[220px]"
            />
            <Button
              type="submit"
              variant="primary"
              size="md"
              disabled={creating}
              data-testid="create-snapshot-btn"
            >
              <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {creating
                  ? t('databases.snapshotsModal.creating')
                  : t('databases.snapshotsModal.createBtn')}
              </span>
            </Button>
          </form>

          {/* Snapshots List or Calm 0-Snapshots Empty State */}
          {loading ? (
            <div className="h-24 animate-pulse rounded-[var(--radius-control)] bg-subtle" />
          ) : snapshots.length === 0 ? (
            <div
              data-testid="snapshots-empty-state"
              className="flex flex-col items-center justify-center gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-6 text-center"
            >
              <Archive className="h-5 w-5 text-muted" strokeWidth={1.5} aria-hidden="true" />
              <h3 className="text-[14px] font-semibold text-primary">
                {t('databases.snapshotsModal.emptyTitle')}
              </h3>
              <p className="max-w-[46ch] text-xs leading-5 text-muted">
                {t('databases.snapshotsModal.emptyDesc')}
              </p>
            </div>
          ) : (
            <ul className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
              {snapshots.map((snap) => (
                <li
                  key={snap.id}
                  data-testid={`snapshot-item-${snap.id}`}
                  className="flex flex-wrap items-center justify-between gap-3 p-3 text-xs"
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <History
                        className="h-3.5 w-3.5 shrink-0 text-brand-accent"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      <span className="font-semibold text-primary">{snap.label}</span>
                      {snap.isPreRestoreSafety ? (
                        <Badge tone="running" dot={false}>
                          <span className="inline-flex items-center gap-1">
                            <ShieldCheck className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                            <span>{t('databases.snapshotsModal.safetyBadge')}</span>
                          </span>
                        </Badge>
                      ) : null}
                      <MonoChip>{formatSizeMb(snap.sizeBytes)}</MonoChip>
                      <MonoChip>{snap.createdAt.slice(0, 16).replace('T', ' ')}</MonoChip>
                    </div>
                    <p className="font-mono-ops break-all text-muted">
                      <bdi dir="ltr">{snap.filePath}</bdi>
                    </p>
                  </div>

                  <Button
                    variant="outline"
                    size="sm"
                    data-testid={`restore-snapshot-btn-${snap.id}`}
                    onClick={() => {
                      setAutoPreRestoreSafety(true);
                      setPendingRestore(snap);
                    }}
                  >
                    <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('databases.snapshotsModal.restoreBtn')}</span>
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </ModalBase>
  );
}
