import { useEffect, useMemo, useRef } from 'react';
import { Search, Wrench, X } from 'lucide-react';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { isEditableElement } from '@/lib/shortcuts';
import { useI18n } from '@/lib/useI18n';
import { useAppStore, type ToolboxToolId } from '@/stores/useAppStore';

const LEAN_TOOLS: Array<{ id: ToolboxToolId; labelKey: string }> = [
  { id: 'playground', labelKey: 'toolbox.tools.playground' },
  { id: 'json', labelKey: 'toolbox.tools.json' },
  { id: 'codec', labelKey: 'toolbox.tools.codec' },
  { id: 'hash', labelKey: 'toolbox.tools.hash' },
  { id: 'regex', labelKey: 'toolbox.tools.regex' },
  { id: 'timestamp', labelKey: 'toolbox.tools.timestamp' },
  { id: 'envDiff', labelKey: 'toolbox.tools.envDiff' },
  { id: 'ports', labelKey: 'toolbox.tools.ports' },
  { id: 'chmodCron', labelKey: 'toolbox.tools.chmodCron' },
  { id: 'qr', labelKey: 'toolbox.tools.qr' },
];

function computePreview(tool: ToolboxToolId, input: string): string {
  switch (tool) {
    case 'json': {
      try {
        return JSON.stringify(JSON.parse(input), null, 2);
      } catch (err) {
        return `JSON parse error: ${err instanceof Error ? err.message : 'invalid input'}`;
      }
    }
    case 'codec': {
      try {
        return `Base64: ${btoa(unescape(encodeURIComponent(input)))}\nURL:    ${encodeURIComponent(input)}`;
      } catch {
        return `URL: ${encodeURIComponent(input)}`;
      }
    }
    case 'hash':
      return `Length: ${input.length} bytes\nPreview UUID v7: 0195a8f0-7c42-7000-8000-000000001000`;
    case 'timestamp': {
      const parsed = new Date(input);
      return Number.isNaN(parsed.getTime())
        ? 'Invalid date or ISO-8601 timestamp'
        : `UTC:   ${parsed.toUTCString()}\nEpoch: ${Math.floor(parsed.getTime() / 1000)}`;
    }
    case 'regex':
      return `Pattern: /${input}/\nSample "shop.test": ${
        (() => {
          try {
            return new RegExp(input).test('shop.test') ? 'MATCH' : 'NO MATCH';
          } catch {
            return 'INVALID REGEX';
          }
        })()
      }`;
    case 'ports':
      return `Tracked ports: ${input}\nPID 4 (HTTP.sys): protected (kill blocked)`;
    case 'chmodCron':
      return `Expression: ${input}\nSchedule: runs every 5 minutes (unprivileged User SID)`;
    case 'envDiff':
      return input
        .split('\n')
        .map((line) => {
          const [k, v] = line.split('=');
          if (!k) return '';
          if (k.includes('SECRET') || k.includes('PASS') || k.includes('KEY')) {
            return `${k}=•••••••• (masked)`;
          }
          return `${k}=${v ?? ''}`;
        })
        .filter(Boolean)
        .join('\n');
    case 'qr':
      return `Target URL: ${input}\nQuiet zone: 12px · Locked #0F1729 on #FFFFFF`;
    case 'playground':
    default:
      return `Ready for CodeMirror 6 + PHP/Node runner in Phase 2.\nLines buffered: ${input.split('\n').length}`;
  }
}

export function ToolboxDrawer() {
  const { t } = useI18n();
  const activeDrawer = useAppStore((s) => s.activeDrawer);
  const closeDrawer = useAppStore((s) => s.closeDrawer);
  const toolboxState = useAppStore((s) => s.toolboxState);
  const setToolboxActiveTool = useAppStore((s) => s.setToolboxActiveTool);
  const setToolboxSearchQuery = useAppStore((s) => s.setToolboxSearchQuery);
  const setToolboxInput = useAppStore((s) => s.setToolboxInput);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const scrimRef = useRef<HTMLDivElement | null>(null);
  const pointerDownOnScrimRef = useRef(false);

  const isOpen = activeDrawer === 'toolbox';

  useEffect(() => {
    if (!isOpen) return;

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        closeDrawer();
        return;
      }

      if (event.key === '/' && !isEditableElement(event.target)) {
        event.preventDefault();
        searchInputRef.current?.focus();
      }
    };

    document.addEventListener('keydown', handleKeyDown, true);
    return () => document.removeEventListener('keydown', handleKeyDown, true);
  }, [isOpen, closeDrawer]);

  const filteredTools = useMemo(() => {
    const q = toolboxState.searchQuery.trim().toLowerCase();
    if (!q) return LEAN_TOOLS;
    return LEAN_TOOLS.filter((tool) =>
      t(tool.labelKey).toLowerCase().includes(q),
    );
  }, [toolboxState.searchQuery, t]);

  // NFR Contract: Unmount DOM completely when closed; state stays in Zustand!
  if (!isOpen) {
    return null;
  }

  const currentInput = toolboxState.inputs[toolboxState.activeTool] ?? '';
  const output = computePreview(toolboxState.activeTool, currentInput);

  return (
    <div
      ref={scrimRef}
      data-testid="toolbox-drawer-scrim"
      className="myenv-overlay-scrim myenv-scrim flex justify-end"
      onPointerDown={(event) => {
        pointerDownOnScrimRef.current = event.target === scrimRef.current;
      }}
      onPointerUp={(event) => {
        if (pointerDownOnScrimRef.current && event.target === scrimRef.current) {
          closeDrawer();
        }
        pointerDownOnScrimRef.current = false;
      }}
    >
      <aside
        role="dialog"
        aria-modal="true"
        aria-label={t('toolbox.title')}
        data-testid="toolbox-drawer"
        className="flex h-full w-full max-w-[520px] flex-col border-s border-border-subtle bg-elevated text-primary shadow-[var(--shadow-overlay)] overscroll-contain"
      >
        <div className="flex items-start justify-between gap-3 border-b border-border-subtle px-4 py-3">
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <Wrench
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('toolbox.title')}
              </h2>
            </div>
            <p className="text-xs leading-4 text-muted">{t('toolbox.subtitle')}</p>
          </div>

          <div className="flex items-center gap-2">
            <MonoChip asKbd>Esc</MonoChip>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t('toolbox.close')}
              onClick={closeDrawer}
            >
              <X className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
            </Button>
          </div>
        </div>

        <div className="border-b border-border-subtle px-4 py-2.5">
          <div className="flex h-9 items-center gap-2 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5">
            <Search className="h-4 w-4 shrink-0 text-muted" strokeWidth={1.5} aria-hidden="true" />
            <input
              ref={searchInputRef}
              type="search"
              value={toolboxState.searchQuery}
              onChange={(event) => setToolboxSearchQuery(event.target.value)}
              aria-label={t('toolbox.searchLabel')}
              placeholder={t('toolbox.searchPlaceholder')}
              className="flex-1 bg-transparent text-[13px] text-primary placeholder:text-muted focus:outline-none"
            />
            <MonoChip asKbd>/</MonoChip>
          </div>
        </div>

        <div className="flex min-h-0 flex-1 overflow-hidden">
          <nav
            aria-label="Developer tools"
            className="w-[180px] shrink-0 overflow-y-auto border-e border-border-subtle bg-sidebar p-2"
          >
            {filteredTools.length === 0 ? (
              <div className="space-y-2 p-2 text-xs text-muted">
                <p>{t('toolbox.emptySearch')}</p>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => setToolboxSearchQuery('')}
                >
                  {t('toolbox.resetFilter')}
                </Button>
              </div>
            ) : (
              <div className="flex flex-col gap-0.5">
                {filteredTools.map((tool) => {
                  const active = tool.id === toolboxState.activeTool;
                  return (
                    <button
                      key={tool.id}
                      type="button"
                      onClick={() => setToolboxActiveTool(tool.id)}
                      className={[
                        'rounded-[var(--radius-control)] border px-2.5 py-1.5 text-start text-xs leading-4 transition-colors duration-150 cursor-pointer',
                        active
                          ? 'border-border-subtle bg-elevated font-semibold text-primary'
                          : 'border-transparent text-muted hover:bg-hover hover:text-primary',
                      ].join(' ')}
                    >
                      {t(tool.labelKey)}
                    </button>
                  );
                })}
              </div>
            )}
          </nav>

          <div className="flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
            <div className="flex flex-col gap-1.5">
              <label
                htmlFor="toolbox-tool-input"
                className="text-xs font-medium text-primary"
              >
                {t('toolbox.inputLabel')}
              </label>
              <textarea
                id="toolbox-tool-input"
                rows={5}
                value={currentInput}
                onChange={(event) =>
                  setToolboxInput(toolboxState.activeTool, event.target.value)
                }
                spellCheck={false}
                className="font-mono-ops w-full rounded-[var(--radius-control)] border border-border-strong bg-surface p-2.5 text-xs text-primary focus:border-brand-accent"
              />
            </div>

            {toolboxState.activeTool === 'qr' ? (
              <div className="flex flex-col items-start gap-2">
                <span className="text-xs font-medium text-primary">
                  {t('toolbox.outputLabel')}
                </span>
                <div className="myenv-qr-frame" data-testid="qr-invariant-frame">
                  <svg
                    width="96"
                    height="96"
                    viewBox="0 0 24 24"
                    fill="currentColor"
                    role="img"
                    aria-label={currentInput}
                  >
                    <path d="M2 2h7v7H2V2Zm2 2v3h3V4H4Zm11-2h7v7h-7V2Zm2 2v3h3V4h-3ZM2 15h7v7H2v-7Zm2 2v3h3v-3H4Zm9-4h2v2h-2v-2Zm3 0h2v2h-2v-2Zm3 0h3v3h-3v-3Zm-6 3h2v3h-2v-3Zm3 2h3v4h-3v-4Zm-3 3h2v1h-2v-1Zm7-2h2v3h-2v-3Zm-9-9h2v2h-2v-2Z" />
                  </svg>
                </div>
              </div>
            ) : null}

            <CodeWellDark title={t('toolbox.outputLabel')}>
              <pre className="whitespace-pre-wrap">{output}</pre>
            </CodeWellDark>
          </div>
        </div>
      </aside>
    </div>
  );
}
