import { useState, type FormEvent } from 'react';
import { Terminal, Trash2, X } from 'lucide-react';
import { Button } from '@/components/ui/Button';
import { MonoChip } from '@/components/ui/MonoChip';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export function TerminalDrawer() {
  const { t } = useI18n();
  const activeDrawer = useAppStore((s) => s.activeDrawer);
  const closeDrawer = useAppStore((s) => s.closeDrawer);
  const terminalLines = useAppStore((s) => s.terminalLines);
  const appendTerminalLine = useAppStore((s) => s.appendTerminalLine);
  const clearTerminalLines = useAppStore((s) => s.clearTerminalLines);

  const [commandInput, setCommandInput] = useState('');

  if (activeDrawer !== 'terminal') {
    return null;
  }

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmed = commandInput.trim();
    if (!trimmed) return;

    appendTerminalLine(`PS C:\\Users\\dev\\Sites\\shop> ${trimmed}`);
    if (trimmed === 'clear' || trimmed === 'cls') {
      clearTerminalLines();
    } else if (trimmed === 'php -v') {
      appendTerminalLine('PHP 8.4.5 (cli) (NTS) · MyEnv shim active');
    } else if (trimmed === 'myenv status') {
      appendTerminalLine('Laravel Core: 6 running · Helper daemon: active · MCP :7685');
    } else {
      appendTerminalLine(`[preview-pty] queued command: ${trimmed}`);
    }
    setCommandInput('');
  };

  return (
    <section
      aria-label={t('terminal.title')}
      data-testid="terminal-drawer"
      data-well-theme="dark"
      data-terminal-pty="true"
      onKeyDown={(event) => {
        // Vim / Neovim / CLI safety: Escape stays inside the PTY and NEVER dismisses the drawer.
        if (event.key === 'Escape') {
          event.stopPropagation();
        }
      }}
      className="flex h-[240px] shrink-0 flex-col border-t border-border-subtle bg-code-well text-primary"
    >
      <div className="flex h-9 shrink-0 items-center justify-between gap-3 border-b border-border-subtle bg-sidebar px-3">
        <div className="flex min-w-0 items-center gap-2">
          <Terminal
            className="h-3.5 w-3.5 shrink-0 text-brand-accent"
            strokeWidth={1.5}
            aria-hidden="true"
          />
          <span className="text-xs font-semibold text-primary">
            {t('terminal.title')}
          </span>
          <span className="hidden truncate text-xs text-muted sm:inline">
            {t('terminal.subtitle')}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <MonoChip asKbd>Ctrl+J</MonoChip>
          <Button
            variant="ghost"
            size="icon"
            aria-label={t('terminal.clear')}
            title={t('terminal.clear')}
            onClick={clearTerminalLines}
          >
            <Trash2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label={t('terminal.close')}
            title={t('terminal.close')}
            onClick={closeDrawer}
          >
            <X className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          </Button>
        </div>
      </div>

      <div className="font-mono-ops flex-1 overflow-y-auto p-3 text-xs leading-[18px] text-primary">
        {terminalLines.map((line, index) => (
          <div key={`${index}-${line}`} className="whitespace-pre-wrap">
            <bdi dir="ltr">{line}</bdi>
          </div>
        ))}
      </div>

      <form
        onSubmit={handleSubmit}
        className="flex items-center gap-2 border-t border-border-subtle bg-sidebar px-3 py-1.5"
      >
        <span className="font-mono-ops text-xs text-brand-accent" aria-hidden="true">
          <bdi dir="ltr">PS&gt;</bdi>
        </span>
        <input
          type="text"
          value={commandInput}
          onChange={(event) => setCommandInput(event.target.value)}
          aria-label={t('terminal.title')}
          placeholder={t('terminal.promptPlaceholder')}
          className="font-mono-ops h-7 flex-1 bg-transparent text-xs text-primary placeholder:text-muted focus:outline-none"
        />
      </form>
    </section>
  );
}
