import { useState } from 'react';
import {
  ChevronDown,
  Copy,
  Globe,
  Minus,
  Moon,
  Square,
  Sun,
  X,
} from 'lucide-react';
import { SidebarToggle } from '@/components/chrome/SidebarToggle';
import { MonoChip } from '@/components/ui/MonoChip';
import {
  closeWindowToTray,
  minimizeWindow,
  toggleMaximizeWindow,
} from '@/lib/ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore, type ThemeMode } from '@/stores/useAppStore';

export type TitlebarWidthMode = 'desktop' | 'narrow';

export interface TitlebarProps {
  theme?: ThemeMode;
  width?: TitlebarWidthMode;
  hideSidebarToggle?: boolean;
  onToggleTheme?: () => void;
  className?: string;
}

export function StackedTerminalNodeLogo() {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
      className="shrink-0"
    >
      {/* Top & bottom symmetrical stack layers (y=2..14, zero clipping) */}
      <rect x="2" y="2" width="12" height="2" rx="1" fill="currentColor" />
      <rect x="2" y="12" width="12" height="2" rx="1" fill="currentColor" />
      {/* Terminal node >_ chevron */}
      <path
        d="M3 6.2 5.8 8 3 9.8"
        stroke="var(--brand-accent)"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M7.5 9.5H13"
        stroke="var(--brand-accent)"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function Titlebar({
  theme,
  width = 'desktop',
  hideSidebarToggle = false,
  onToggleTheme,
  className = '',
}: TitlebarProps) {
  const { t, language } = useI18n();
  const storeTheme = useAppStore((s) => s.theme);
  const toggleThemeStore = useAppStore((s) => s.toggleTheme);
  const toggleLanguage = useAppStore((s) => s.toggleLanguage);
  const [isMaximized, setIsMaximized] = useState(false);

  const effectiveTheme = theme ?? storeTheme;
  const isDark = effectiveTheme === 'dark';

  const handleThemeToggle = () => {
    if (onToggleTheme) {
      onToggleTheme();
    } else {
      toggleThemeStore();
    }
  };

  return (
    <header
      data-testid="app-titlebar"
      data-tauri-drag-region
      data-theme-mode={effectiveTheme}
      data-width-mode={width}
      className={[
        'myenv-titlebar flex w-full shrink-0 items-center justify-between ps-3',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      {/* Left slot: Brand mark + Wordmark + persistent PanelLeft toggle */}
      <div className="flex min-w-0 items-center gap-3">
        <div
          className={[
            'flex items-center gap-2',
            width === 'desktop' ? 'w-[196px]' : 'w-auto',
          ].join(' ')}
        >
          <span className="inline-flex h-6 w-6 items-center justify-center rounded-[var(--radius-chip)] bg-elevated border border-border-subtle text-primary">
            <StackedTerminalNodeLogo />
          </span>
          <span className="text-[14px] leading-5 font-extrabold tracking-[-0.02em] text-primary">
            My<span className="text-brand-text">Env</span>
          </span>
        </div>

        {!hideSidebarToggle ? <SidebarToggle /> : null}
      </div>

      {/* Right slot: Version pill + EN/ID switcher + Moon/Sun toggle + 46x40 Win11 captions */}
      <div
        data-tauri-drag-region="false"
        className="flex shrink-0 items-center gap-2"
      >
        <MonoChip className="hidden sm:inline-flex">{t('app.version')}</MonoChip>

        <button
          type="button"
          data-testid="language-switcher"
          data-locale={language}
          aria-label={t('titlebar.switchLanguage')}
          title={t('titlebar.switchLanguage')}
          onClick={toggleLanguage}
          className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-control)] border border-transparent px-2 text-xs leading-4 font-medium text-muted transition-colors duration-150 ease-[var(--ease-standard)] hover:border-border-subtle hover:bg-hover hover:text-primary cursor-pointer"
        >
          <Globe className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          <span className="font-mono-ops text-xs font-medium text-primary">
            {language.toUpperCase()}
          </span>
          <ChevronDown className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
        </button>

        <button
          type="button"
          data-testid="theme-toggle"
          aria-label={
            isDark ? t('titlebar.switchToLight') : t('titlebar.switchToDark')
          }
          aria-pressed={isDark}
          title={
            isDark ? t('titlebar.switchToLight') : t('titlebar.switchToDark')
          }
          onClick={handleThemeToggle}
          className="inline-flex h-7 w-7 items-center justify-center rounded-[var(--radius-control)] text-muted transition-colors duration-150 ease-[var(--ease-standard)] hover:bg-hover hover:text-primary cursor-pointer"
        >
          {isDark ? (
            <Sun className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
          ) : (
            <Moon className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
          )}
        </button>

        {/* Flush-right Windows 11 46x40px caption controls (padding-inline-end: 0) */}
        <div
          role="group"
          aria-label="Window controls"
          className="ms-1 flex items-center"
        >
          <button
            type="button"
            data-caption="minimize"
            aria-label={t('titlebar.minimize')}
            onClick={() => void minimizeWindow()}
            className="myenv-win-caption-btn cursor-pointer"
          >
            <Minus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          </button>

          <button
            type="button"
            data-caption="maximize"
            data-win-hit="HTMAXBUTTON"
            aria-label={
              isMaximized ? t('titlebar.restore') : t('titlebar.maximize')
            }
            onClick={() => {
              void toggleMaximizeWindow().then((next) => setIsMaximized(next));
            }}
            className="myenv-win-caption-btn cursor-pointer"
          >
            {isMaximized ? (
              <Copy className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
            ) : (
              <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
            )}
          </button>

          <button
            type="button"
            data-caption="close"
            aria-label={t('titlebar.closeToTray')}
            onClick={() => void closeWindowToTray()}
            className="myenv-win-caption-btn cursor-pointer"
          >
            <X className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          </button>
        </div>
      </div>
    </header>
  );
}
