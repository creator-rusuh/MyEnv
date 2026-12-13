import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { AlertCircle } from 'lucide-react';
import { Badge } from '@/components/ui/Badge';
import { MonoChip } from '@/components/ui/MonoChip';
import { createConfigEditorExtensions } from '@/features/services/configEditorExtensions';
import type { ConfigDiagnostic, ConfigFormat } from '@/lib/phase2Ipc';
import { useI18n } from '@/lib/useI18n';

export interface CodeMirrorConfigEditorProps {
  value: string;
  onChange: (nextValue: string) => void;
  onSave?: () => void;
  format?: ConfigFormat;
  filePath?: string;
  diagnostics?: ConfigDiagnostic[];
  readOnly?: boolean;
  ariaLabel?: string;
  minHeightPx?: number;
}

function canMountRealCodeMirror(): boolean {
  if (typeof window === 'undefined' || typeof document === 'undefined') {
    return false;
  }
  if (typeof navigator !== 'undefined' && /jsdom/i.test(navigator.userAgent)) {
    return false;
  }
  if (typeof Range === 'undefined' || typeof Range.prototype.getClientRects !== 'function') {
    return false;
  }
  return true;
}

export function CodeMirrorConfigEditor({
  value,
  onChange,
  onSave,
  format = 'ini',
  filePath,
  diagnostics = [],
  readOnly = false,
  ariaLabel,
  minHeightPx = 300,
}: CodeMirrorConfigEditorProps) {
  const { t } = useI18n();
  const labelId = useId();
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const onChangeRef = useRef(onChange);
  const onSaveRef = useRef(onSave);
  onChangeRef.current = onChange;
  onSaveRef.current = onSave;

  const [useFallback, setUseFallback] = useState(() => !canMountRealCodeMirror());
  const resolvedAriaLabel = ariaLabel ?? t('configEditor.editorLabel');

  const errorLines = useMemo(
    () => new Set(diagnostics.filter((d) => d.severity === 'error').map((d) => d.line)),
    [diagnostics],
  );

  // Mount real CodeMirror 6 EditorView in real browsers / Tauri WebView2
  useEffect(() => {
    if (useFallback || !hostRef.current) {
      return;
    }

    try {
      const state = EditorState.create({
        doc: value,
        extensions: createConfigEditorExtensions({
          onChange: (next) => onChangeRef.current(next),
          onSave: () => onSaveRef.current?.(),
          readOnly,
          ariaLabel: resolvedAriaLabel,
        }),
      });

      const view = new EditorView({
        state,
        parent: hostRef.current,
      });

      viewRef.current = view;
      return () => {
        view.destroy();
        viewRef.current = null;
      };
    } catch {
      setUseFallback(true);
      return undefined;
    }
    // Re-create EditorView only when readOnly / fallback mode / label changes;
    // external value updates sync incrementally below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [useFallback, readOnly, resolvedAriaLabel]);

  // Synchronize external document updates (e.g. Visual Form patch or Revert) into live CM6 view
  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current !== value) {
      view.dispatch({
        changes: {
          from: 0,
          to: current.length,
          insert: value,
        },
      });
    }
  }, [value]);

  const lineCount = useMemo(() => Math.max(value.split(/\r?\n/).length, 1), [value]);

  return (
    <div
      data-well-theme="dark"
      data-code-editor="true"
      data-editor-engine={useFallback ? 'codemirror-fallback' : 'codemirror6'}
      data-testid="codemirror-config-editor"
      className="overflow-hidden rounded-[var(--radius-card)] border border-border-subtle bg-code-well text-primary"
    >
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle bg-sidebar px-3 py-2">
        <div className="flex min-w-0 items-center gap-2">
          <span id={labelId} className="text-xs leading-4 font-semibold text-primary">
            CodeMirror 6
          </span>
          <MonoChip>{format.toUpperCase()}</MonoChip>
          {filePath ? (
            <MonoChip className="max-w-[340px] truncate" title={filePath}>
              {filePath}
            </MonoChip>
          ) : null}
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {diagnostics.length > 0 ? (
            <Badge tone="error" dot={false}>
              {t('configEditor.diagnosticsTitle', { count: diagnostics.length })}
            </Badge>
          ) : null}
          <MonoChip asKbd>Ctrl+S</MonoChip>
        </div>
      </div>

      {useFallback ? (
        <div className="flex min-h-[280px] bg-code-well" style={{ minHeight: `${minHeightPx}px` }}>
          <div
            aria-hidden="true"
            className="font-mono-ops w-11 shrink-0 select-none border-r border-border-subtle bg-sidebar py-3 pe-2 text-end text-xs leading-[18px] text-muted"
          >
            {Array.from({ length: lineCount }, (_, idx) => {
              const lineNo = idx + 1;
              const isErr = errorLines.has(lineNo);
              return (
                <div key={lineNo} className={isErr ? 'font-semibold text-error-text' : ''}>
                  {lineNo}
                </div>
              );
            })}
          </div>
          <textarea
            value={value}
            readOnly={readOnly}
            aria-label={resolvedAriaLabel}
            data-testid="codemirror-raw-input"
            spellCheck={false}
            autoCorrect="off"
            autoCapitalize="none"
            onChange={(event) => onChange(event.target.value)}
            onKeyDown={(event) => {
              if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
                event.preventDefault();
                onSave?.();
              }
            }}
            className="font-mono-ops min-h-[280px] w-full flex-1 resize-y bg-code-well p-3 text-xs leading-[18px] text-primary focus:outline-none"
            style={{ minHeight: `${minHeightPx}px` }}
          />
        </div>
      ) : (
        <div
          ref={hostRef}
          className="overflow-auto bg-code-well"
          style={{ minHeight: `${minHeightPx}px`, maxHeight: '460px' }}
        />
      )}

      {diagnostics.length > 0 ? (
        <div
          role="alert"
          data-testid="config-editor-diagnostics"
          className="border-t border-error-border bg-error-bg px-3 py-2 text-xs text-primary"
        >
          <ul className="space-y-1">
            {diagnostics.map((diag, index) => (
              <li
                key={`${diag.line}-${diag.code}-${index}`}
                className="flex flex-wrap items-center gap-2"
              >
                <AlertCircle
                  className="h-3.5 w-3.5 shrink-0 text-error-text"
                  strokeWidth={1.5}
                  aria-hidden="true"
                />
                <MonoChip emphasis="primary">
                  {t('configEditor.lineLabel', { line: diag.line })}
                </MonoChip>
                {diag.code ? <MonoChip>{diag.code}</MonoChip> : null}
                <span className="text-primary">{diag.message}</span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  );
}
