import { useRef, type KeyboardEvent, type ReactNode } from 'react';

export interface TabItem {
  id: string;
  label: string;
  badge?: ReactNode;
  disabled?: boolean;
}

export interface TabsProps {
  items?: TabItem[];
  value?: string;
  onValueChange?: (id: string) => void;
  ariaLabel?: string;
  idPrefix?: string;
  className?: string;
}

const DEFAULT_TABS: TabItem[] = [
  { id: 'logs', label: 'Logs' },
  { id: 'dumps', label: 'Dumps' },
  { id: 'mailpit', label: 'Mailpit' },
];

export function Tabs({
  items = DEFAULT_TABS,
  value,
  onValueChange,
  ariaLabel = 'Workspace sections',
  idPrefix = 'myenv-tab',
  className = '',
}: TabsProps) {
  const activeId = value ?? items[0]?.id ?? '';
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const enabledItems = items.filter((item) => !item.disabled);

  const selectAndFocus = (id: string) => {
    onValueChange?.(id);
    const el = tabRefs.current[id];
    if (el) {
      el.focus();
      el.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
    }
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (enabledItems.length === 0) return;

    const isRtl =
      typeof document !== 'undefined' && document.documentElement.dir === 'rtl';
    const nextKey = isRtl ? 'ArrowLeft' : 'ArrowRight';
    const prevKey = isRtl ? 'ArrowRight' : 'ArrowLeft';

    const currentIndex = enabledItems.findIndex((item) => item.id === activeId);
    const safeIndex = currentIndex === -1 ? 0 : currentIndex;

    if (event.key === nextKey) {
      event.preventDefault();
      const next = enabledItems[(safeIndex + 1) % enabledItems.length];
      if (next) selectAndFocus(next.id);
    } else if (event.key === prevKey) {
      event.preventDefault();
      const prev =
        enabledItems[(safeIndex - 1 + enabledItems.length) % enabledItems.length];
      if (prev) selectAndFocus(prev.id);
    } else if (event.key === 'Home') {
      event.preventDefault();
      const first = enabledItems[0];
      if (first) selectAndFocus(first.id);
    } else if (event.key === 'End') {
      event.preventDefault();
      const last = enabledItems[enabledItems.length - 1];
      if (last) selectAndFocus(last.id);
    }
  };

  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      onKeyDown={handleKeyDown}
      className={[
        'flex flex-nowrap items-center gap-1 overflow-x-auto border-b border-border-subtle',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      {items.map((item) => {
        const isSelected = item.id === activeId;
        return (
          <button
            key={item.id}
            ref={(node) => {
              tabRefs.current[item.id] = node;
            }}
            id={`${idPrefix}-${item.id}`}
            type="button"
            role="tab"
            aria-selected={isSelected}
            tabIndex={isSelected ? 0 : -1}
            disabled={item.disabled}
            onClick={() => {
              if (!item.disabled) {
                onValueChange?.(item.id);
              }
            }}
            className={[
              'relative inline-flex shrink-0 items-center gap-2 px-3 py-2 text-[13px] leading-5 whitespace-nowrap',
              'transition-colors duration-150 ease-[var(--ease-standard)]',
              'cursor-pointer disabled:cursor-not-allowed disabled:text-disabled-text',
              isSelected
                ? 'font-semibold text-primary after:pointer-events-none after:absolute after:inset-x-0 after:bottom-0 after:border-b-2 after:border-brand-accent'
                : 'font-medium text-muted hover:text-primary',
            ].join(' ')}
          >
            <span>{item.label}</span>
            {item.badge ? <span className="inline-flex">{item.badge}</span> : null}
          </button>
        );
      })}
    </div>
  );
}
