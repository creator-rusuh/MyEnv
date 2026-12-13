import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
import { StreamLanguage, type StringStream } from '@codemirror/language';
import { searchKeymap } from '@codemirror/search';
import type { Extension } from '@codemirror/state';
import { oneDark } from '@codemirror/theme-one-dark';
import {
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from '@codemirror/view';

const configStreamLanguage = StreamLanguage.define({
  name: 'myenv-config',
  token(stream: StringStream): string | null {
    if (stream.eatSpace()) return null;

    // INI / Conf / Nginx comments
    if (stream.peek() === ';' || stream.peek() === '#') {
      stream.skipToEnd();
      return 'comment';
    }

    // Section headers like [PHP] or [mysqld]
    if (stream.sol() && stream.peek() === '[') {
      if (stream.match(/^\[[^\]]+\]/)) {
        return 'heading';
      }
      stream.skipToEnd();
      return 'invalid';
    }

    // Quoted strings
    if (stream.peek() === '"' || stream.peek() === "'") {
      const quote = stream.next();
      let escaped = false;
      while (!stream.eol()) {
        const ch = stream.next();
        if (ch === quote && !escaped) break;
        escaped = !escaped && ch === '\\';
      }
      return 'string';
    }

    // Equals / braces / semicolons
    if (stream.match(/^[={};]/)) {
      return 'punctuation';
    }

    // Key at start of line
    if (stream.sol() && stream.match(/^[A-Za-z0-9_.-]+(?=\s*[= ])/)) {
      return 'propertyName';
    }

    // Numbers / byte sizes (e.g. 512M, 120, 3306)
    if (stream.match(/^-?\d+[KMGkmg]?\b/)) {
      return 'number';
    }

    // Booleans / On / Off
    if (stream.match(/^(?:On|Off|true|false|yes|no)\b/i)) {
      return 'atom';
    }

    stream.next();
    return null;
  },
});

const myenvCodeMirrorTheme = EditorView.theme({
  '&': {
    backgroundColor: 'var(--bg-code-well)',
    color: 'var(--text-primary)',
    fontFamily: 'var(--font-code)',
    fontSize: '12px',
    lineHeight: '1.5',
    fontVariantNumeric: 'tabular-nums',
    fontVariantLigatures: 'none',
  },
  '.cm-content': {
    paddingBlock: '12px',
    caretColor: 'var(--brand-accent)',
  },
  '.cm-gutters': {
    backgroundColor: 'var(--bg-sidebar)',
    color: 'var(--text-muted)',
    borderRight: '1px solid var(--border-subtle)',
    minWidth: '44px',
  },
  '.cm-activeLineGutter': {
    backgroundColor: 'var(--bg-hover)',
    color: 'var(--text-primary)',
  },
  '.cm-activeLine': {
    backgroundColor: 'rgba(88, 166, 255, 0.08)',
  },
  '&.cm-focused': {
    outline: '2px solid var(--brand-accent)',
    outlineOffset: '-2px',
  },
});

export function createConfigEditorExtensions(options: {
  onChange: (nextValue: string) => void;
  onSave?: () => void;
  readOnly?: boolean;
  ariaLabel?: string;
}): Extension[] {
  const saveKeymap = keymap.of([
    {
      key: 'Mod-s',
      preventDefault: true,
      run: () => {
        options.onSave?.();
        return true;
      },
    },
  ]);

  return [
    lineNumbers(),
    highlightActiveLine(),
    highlightActiveLineGutter(),
    history(),
    configStreamLanguage,
    oneDark,
    myenvCodeMirrorTheme,
    saveKeymap,
    keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap]),
    EditorView.editable.of(!options.readOnly),
    EditorView.contentAttributes.of({
      'aria-label': options.ariaLabel ?? 'Configuration editor',
      spellcheck: 'false',
      autocorrect: 'off',
      autocapitalize: 'none',
    }),
    EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        options.onChange(update.state.doc.toString());
      }
    }),
  ];
}
