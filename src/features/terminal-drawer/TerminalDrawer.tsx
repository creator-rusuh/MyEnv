import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import type { FitAddon } from '@xterm/addon-fit';
import type { Terminal as XTerm } from '@xterm/xterm';
import { RotateCw, Terminal, Trash2, X } from 'lucide-react';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { MonoChip } from '@/components/ui/MonoChip';
import { isTauriRuntime } from '@/lib/ipc';
import {
  ptyKill,
  ptyResize,
  ptySpawn,
  ptyWrite,
  type PtyOutputEvent,
  type PtySessionInfo,
} from '@/lib/phase2Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export const TERMINAL_MIN_HEIGHT = 160;
export const TERMINAL_MAX_HEIGHT = 520;
export const TERMINAL_DEFAULT_HEIGHT = 260;

type ShellOption = 'pwsh' | 'powershell' | 'git-bash';

function clampHeight(value: number): number {
  return Math.max(TERMINAL_MIN_HEIGHT, Math.min(TERMINAL_MAX_HEIGHT, Math.round(value)));
}

function canMountXtermCanvas(): boolean {
  if (typeof window === 'undefined' || typeof document === 'undefined') {
    return false;
  }
  if (typeof navigator !== 'undefined' && /jsdom/i.test(navigator.userAgent)) {
    return false;
  }
  try {
    const canvas = document.createElement('canvas');
    return Boolean(canvas.getContext && canvas.getContext('2d'));
  } catch {
    return false;
  }
}

function stripAnsiForFallback(chunk: string): string {
  // eslint-disable-next-line no-control-regex
  return chunk.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, '');
}

export function TerminalDrawer() {
  const { t } = useI18n();
  const activeDrawer = useAppStore((s) => s.activeDrawer);
  const closeDrawer = useAppStore((s) => s.closeDrawer);
  const terminalLines = useAppStore((s) => s.terminalLines);
  const appendTerminalLine = useAppStore((s) => s.appendTerminalLine);
  const clearTerminalLines = useAppStore((s) => s.clearTerminalLines);

  const shellSelectId = useId();
  const xtermHostRef = useRef<HTMLDivElement | null>(null);
  const xtermInstanceRef = useRef<XTerm | null>(null);
  const fitAddonRef = useRef<FitAddon | null>(null);
  const sessionIdRef = useRef<string | null>(null);
  const dragStartYRef = useRef<number | null>(null);
  const dragStartHeightRef = useRef<number>(TERMINAL_DEFAULT_HEIGHT);

  const [height, setHeight] = useState(TERMINAL_DEFAULT_HEIGHT);
  const [shell, setShell] = useState<ShellOption>('pwsh');
  const [sessionNonce, setSessionNonce] = useState(0);
  const [sessionInfo, setSessionInfo] = useState<PtySessionInfo | null>(null);
  const [exitCode, setExitCode] = useState<number | null>(null);
  const [commandInput, setCommandInput] = useState('');
  const [useXtermDom, setUseXtermDom] = useState(() => canMountXtermCanvas());

  const isOpen = activeDrawer === 'terminal';

  const handlePtyEvent = useCallback(
    (evt: PtyOutputEvent) => {
      if (evt.event === 'output') {
        const term = xtermInstanceRef.current;
        if (term) {
          term.write(evt.data);
        } else {
          const clean = stripAnsiForFallback(evt.data);
          if (evt.data.includes('\x1b[2J')) {
            clearTerminalLines();
            return;
          }
          const lines = clean
            .split(/\r?\n/)
            .map((l) => l.trimEnd())
            .filter((l) => l.length > 0);
          for (const line of lines) {
            appendTerminalLine(line);
          }
        }
      } else if (evt.event === 'exit') {
        setExitCode(evt.exitCode);
        const term = xtermInstanceRef.current;
        const notice = `\r\n[${t('terminal.exited', { code: evt.exitCode ?? 0 })}]\r\n`;
        if (term) {
          term.write(notice);
        } else {
          appendTerminalLine(t('terminal.exited', { code: evt.exitCode ?? 0 }));
        }
      }
    },
    [appendTerminalLine, clearTerminalLines, t],
  );

  // Lazily load @xterm/xterm + @xterm/addon-fit when canvas is available, then spawn PTY session
  useEffect(() => {
    if (!isOpen) {
      return;
    }

    let cancelled = false;
    let term: XTerm | null = null;
    let fitAddon: FitAddon | null = null;
    let resizeObserver: ResizeObserver | null = null;

    setExitCode(null);

    const bootstrap = async () => {
      if (useXtermDom && xtermHostRef.current) {
        try {
          const [{ Terminal: XTermCtor }, { FitAddon: FitAddonCtor }] =
            await Promise.all([
              import('@xterm/xterm'),
              import('@xterm/addon-fit'),
            ]);

          if (cancelled || !xtermHostRef.current) {
            return;
          }

          term = new XTermCtor({
            fontFamily:
              '"JetBrains Mono Variable", "JetBrains Mono", "Cascadia Code", Consolas, monospace',
            fontSize: 12,
            lineHeight: 1.4,
            cursorBlink: true,
            convertEol: true,
            theme: {
              background: '#14171C',
              foreground: '#ECEFF4',
              cursor: '#58A6FF',
              selectionBackground: 'rgba(88, 166, 255, 0.25)',
              black: '#14171C',
              red: '#F87171',
              green: '#34D399',
              yellow: '#FBBF24',
              blue: '#58A6FF',
              cyan: '#388BFD',
              white: '#ECEFF4',
            },
          });

          fitAddon = new FitAddonCtor();
          term.loadAddon(fitAddon);
          term.open(xtermHostRef.current);
          fitAddon.fit();

          // Allow Ctrl+J / Ctrl+` to bubble up for drawer toggle while keeping Escape strictly inside PTY (Vim-safe!)
          term.attachCustomKeyEventHandler((event) => {
            const mod = event.ctrlKey || event.metaKey;
            if (
              mod &&
              !event.shiftKey &&
              !event.altKey &&
              (event.key.toLowerCase() === 'j' ||
                event.code === 'Backquote' ||
                event.key === '`')
            ) {
              return false;
            }
            if (event.key === 'Escape') {
              event.stopPropagation();
              return true;
            }
            return true;
          });

          term.onData((data) => {
            if (sessionIdRef.current) {
              void ptyWrite({ sessionId: sessionIdRef.current, data });
            }
          });

          xtermInstanceRef.current = term;
          fitAddonRef.current = fitAddon;

          if (typeof ResizeObserver !== 'undefined') {
            resizeObserver = new ResizeObserver(() => {
              try {
                fitAddon?.fit();
                const sid = sessionIdRef.current;
                if (sid && term) {
                  void ptyResize({
                    sessionId: sid,
                    cols: Math.max(term.cols, 40),
                    rows: Math.max(term.rows, 6),
                  });
                }
              } catch {
                // Ignore transient resize measurements
              }
            });
            resizeObserver.observe(xtermHostRef.current);
          }
        } catch {
          term?.dispose();
          term = null;
          fitAddon = null;
          if (!cancelled) {
            setUseXtermDom(false);
          }
        }
      }

      if (cancelled) return;

      const initialCols = Math.max(term?.cols ?? 100, 40);
      const initialRows = Math.max(term?.rows ?? 14, 6);

      const res = await ptySpawn({
        cols: initialCols,
        rows: initialRows,
        shell,
        onEvent: (evt) => {
          if (!cancelled) {
            handlePtyEvent(evt);
          }
        },
      });

      if (cancelled) {
        if (res.ok) {
          void ptyKill({ sessionId: res.data.sessionId });
        }
        return;
      }

      if (res.ok) {
        sessionIdRef.current = res.data.sessionId;
        setSessionInfo(res.data);
      }
    };

    void bootstrap();

    return () => {
      cancelled = true;
      resizeObserver?.disconnect();
      const activeSessionId = sessionIdRef.current;
      sessionIdRef.current = null;
      if (activeSessionId) {
        void ptyKill({ sessionId: activeSessionId });
      }
      term?.dispose();
      xtermInstanceRef.current = null;
      fitAddonRef.current = null;
    };
  }, [isOpen, shell, sessionNonce, useXtermDom, handlePtyEvent]);

  // Refit xterm & notify backend PTY whenever drawer height changes
  useEffect(() => {
    if (!isOpen) return;
    if (fitAddonRef.current && xtermInstanceRef.current) {
      try {
        fitAddonRef.current.fit();
        const sid = sessionIdRef.current;
        if (sid) {
          void ptyResize({
            sessionId: sid,
            cols: Math.max(xtermInstanceRef.current.cols, 40),
            rows: Math.max(xtermInstanceRef.current.rows, 6),
          });
        }
      } catch {
        // Ignore fit error when container has zero dimensions
      }
    } else if (sessionIdRef.current) {
      const approxRows = Math.max(6, Math.floor((height - 76) / 18));
      void ptyResize({
        sessionId: sessionIdRef.current,
        cols: 100,
        rows: approxRows,
      });
    }
  }, [height, isOpen]);

  const handleSplitterPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    dragStartYRef.current = event.clientY;
    dragStartHeightRef.current = height;

    const handlePointerMove = (moveEvent: PointerEvent) => {
      if (dragStartYRef.current === null) return;
      const deltaY = dragStartYRef.current - moveEvent.clientY;
      setHeight(clampHeight(dragStartHeightRef.current + deltaY));
    };

    const handlePointerUp = () => {
      dragStartYRef.current = null;
      window.removeEventListener('pointermove', handlePointerMove);
      window.removeEventListener('pointerup', handlePointerUp);
    };

    window.addEventListener('pointermove', handlePointerMove);
    window.addEventListener('pointerup', handlePointerUp);
  };

  const handleSplitterKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'ArrowUp') {
      event.preventDefault();
      setHeight((prev) => clampHeight(prev + 20));
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      setHeight((prev) => clampHeight(prev - 20));
    } else if (event.key === 'Home') {
      event.preventDefault();
      setHeight(TERMINAL_MIN_HEIGHT);
    } else if (event.key === 'End') {
      event.preventDefault();
      setHeight(TERMINAL_MAX_HEIGHT);
    }
  };

  const handleFallbackSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmed = commandInput.trim();
    if (!trimmed) return;

    const cwd = sessionInfo?.cwd ?? 'C:\\Users\\dev\\Sites\\shop';
    appendTerminalLine(`PS ${cwd}> ${trimmed}`);
    if (trimmed === 'clear' || trimmed === 'cls') {
      clearTerminalLines();
    } else if (sessionIdRef.current) {
      void ptyWrite({ sessionId: sessionIdRef.current, data: `${trimmed}\r` });
    } else {
      appendTerminalLine(`[preview-pty] queued command: ${trimmed}`);
    }
    setCommandInput('');
  };

  const handleClear = () => {
    if (xtermInstanceRef.current) {
      xtermInstanceRef.current.clear();
    }
    clearTerminalLines();
  };

  const handleRestart = () => {
    clearTerminalLines();
    setSessionNonce((prev) => prev + 1);
  };

  if (!isOpen) {
    return null;
  }

  return (
    <section
      aria-label={t('terminal.title')}
      data-testid="terminal-drawer"
      data-well-theme="dark"
      data-terminal-pty="true"
      style={{ height: `${height}px` }}
      onKeyDown={(event) => {
        // Vim / Neovim / CLI safety: Escape stays inside the PTY and NEVER dismisses the drawer.
        if (event.key === 'Escape') {
          event.stopPropagation();
          if (sessionIdRef.current && !useXtermDom) {
            void ptyWrite({ sessionId: sessionIdRef.current, data: '\x1b' });
          }
        }
      }}
      className="flex shrink-0 flex-col border-t border-border-subtle bg-code-well text-primary"
    >
      {/* Drag-resize top splitter (160px..520px) */}
      <div
        role="separator"
        aria-orientation="horizontal"
        aria-label={t('terminal.resizeHandle')}
        aria-valuemin={TERMINAL_MIN_HEIGHT}
        aria-valuemax={TERMINAL_MAX_HEIGHT}
        aria-valuenow={height}
        tabIndex={0}
        data-testid="terminal-resize-handle"
        onPointerDown={handleSplitterPointerDown}
        onKeyDown={handleSplitterKeyDown}
        className="group flex h-2 shrink-0 cursor-row-resize items-center justify-center bg-sidebar hover:bg-hover focus-visible:bg-brand-wash"
      >
        <span
          aria-hidden="true"
          className="h-0.5 w-10 rounded-full bg-border-strong group-hover:bg-brand-accent"
        />
      </div>

      {/* Header bar */}
      <div className="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-border-subtle bg-sidebar px-3">
        <div className="flex min-w-0 items-center gap-2">
          <Terminal
            className="h-3.5 w-3.5 shrink-0 text-brand-accent"
            strokeWidth={1.5}
            aria-hidden="true"
          />
          <span className="text-xs font-semibold text-primary">
            {t('terminal.title')}
          </span>
          <Badge tone={exitCode !== null ? 'warning' : 'running'} dot={exitCode === null}>
            {exitCode !== null
              ? t('terminal.exited', { code: exitCode })
              : isTauriRuntime()
                ? t('terminal.connected')
                : t('terminal.previewMode')}
          </Badge>
          {sessionInfo?.cwd ? (
            <MonoChip className="hidden max-w-[260px] truncate lg:inline-flex">
              {sessionInfo.cwd}
            </MonoChip>
          ) : null}
          <span className="hidden truncate text-xs text-muted xl:inline">
            {t('terminal.subtitle')}
          </span>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <label htmlFor={shellSelectId} className="sr-only">
            {t('terminal.shellLabel')}
          </label>
          <select
            id={shellSelectId}
            value={shell}
            aria-label={t('terminal.shellLabel')}
            data-testid="terminal-shell-select"
            onChange={(event) => setShell(event.target.value as ShellOption)}
            className="h-6 rounded-[var(--radius-chip)] border border-border-strong bg-elevated px-2 text-xs text-primary focus:border-brand-accent"
          >
            <option value="pwsh">{t('terminal.shellPwsh')}</option>
            <option value="powershell">{t('terminal.shellPowershell')}</option>
            <option value="git-bash">{t('terminal.shellGitBash')}</option>
          </select>

          <MonoChip asKbd className="hidden sm:inline-flex">
            Ctrl+`
          </MonoChip>
          <MonoChip asKbd className="hidden md:inline-flex">
            Ctrl+J
          </MonoChip>

          <Button
            variant="ghost"
            size="icon"
            aria-label={t('terminal.restart')}
            title={t('terminal.restart')}
            onClick={handleRestart}
            data-testid="terminal-restart-btn"
          >
            <RotateCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label={t('terminal.clear')}
            title={t('terminal.clear')}
            onClick={handleClear}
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

      {/* Terminal Body: real xterm.js canvas in desktop/browser, accessible fallback in jsdom */}
      {useXtermDom ? (
        <div
          ref={xtermHostRef}
          data-testid="xterm-container"
          className="min-h-0 flex-1 overflow-hidden bg-code-well px-2 py-1"
        />
      ) : (
        <>
          <div className="font-mono-ops min-h-0 flex-1 overflow-y-auto p-3 text-xs leading-[18px] text-primary">
            {terminalLines.map((line, index) => (
              <div key={`${index}-${line}`} className="whitespace-pre-wrap">
                <bdi dir="ltr">{line}</bdi>
              </div>
            ))}
          </div>

          <form
            onSubmit={handleFallbackSubmit}
            className="flex shrink-0 items-center gap-2 border-t border-border-subtle bg-sidebar px-3 py-1.5"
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
              autoComplete="off"
              spellCheck={false}
              className="font-mono-ops h-7 flex-1 bg-transparent text-xs text-primary placeholder:text-muted focus:outline-none"
            />
          </form>
        </>
      )}
    </section>
  );
}
