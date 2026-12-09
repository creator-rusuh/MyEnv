import { PanelLeft } from 'lucide-react';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export type SidebarToggleState = 'collapse' | 'expand';

export interface SidebarToggleProps {
  state?: SidebarToggleState;
  onClick?: () => void;
  className?: string;
}

export function SidebarToggle({
  state,
  onClick,
  className = '',
}: SidebarToggleProps) {
  const { t } = useI18n();
  const sidebarCollapsed = useAppStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);

  const isCollapsed = state ? state === 'expand' : sidebarCollapsed;
  const label = isCollapsed
    ? t('titlebar.expandSidebar')
    : t('titlebar.collapseSidebar');

  return (
    <button
      type="button"
      data-testid="sidebar-toggle"
      data-tauri-drag-region="false"
      data-state={isCollapsed ? 'expand' : 'collapse'}
      aria-label={label}
      aria-expanded={!isCollapsed}
      title={label}
      onClick={() => {
        if (onClick) {
          onClick();
        } else {
          toggleSidebar();
        }
      }}
      className={[
        'inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--radius-control)] text-muted',
        'transition-colors duration-150 ease-[var(--ease-standard)]',
        'hover:bg-hover hover:text-primary cursor-pointer',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      <PanelLeft className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
    </button>
  );
}
