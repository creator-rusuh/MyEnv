import { TypedConfirmModal } from '@/components/ui/TypedConfirmModal';
import {
  databasesDropTypedConfirm,
  type DatabaseItem,
  type DropDatabaseResult,
  type PortableDbEngineId,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface DeleteDatabaseModalProps {
  open: boolean;
  engine: PortableDbEngineId;
  database: DatabaseItem | null;
  onClose: () => void;
  onDropped: (result: DropDatabaseResult) => void;
}

export function DeleteDatabaseModal({
  open,
  engine,
  database,
  onClose,
  onDropped,
}: DeleteDatabaseModalProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  if (!database) {
    return null;
  }

  const handleConfirmDrop = (typedToken: string) => {
    void databasesDropTypedConfirm(engine, database.name, typedToken).then((res) => {
      if (!res.ok) {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }
      onDropped(res.data);
      addToast({
        tone: 'success',
        title: t('databases.deleteModal.deletedToastTitle'),
        description: t('databases.deleteModal.deletedToastDesc', {
          name: res.data.databaseName,
          count: res.data.preservedSnapshotsCount,
          dir: res.data.backupsDir,
        }),
      });
    });
  };

  return (
    <TypedConfirmModal
      open={open}
      onClose={onClose}
      onConfirm={handleConfirmDrop}
      title={t('databases.deleteModal.title', { name: database.name })}
      description={t('databases.deleteModal.description', { engine: engine.toUpperCase() })}
      expectedToken={database.name}
      warningNote={t('databases.deleteModal.warningNote')}
      confirmLabel={t('databases.deleteModal.confirmAction')}
    />
  );
}
