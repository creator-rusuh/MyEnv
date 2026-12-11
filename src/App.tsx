import { useEffect, useState } from 'react';
import { PageHeader } from '@/components/chrome/PageHeader';
import { Sidebar } from '@/components/chrome/Sidebar';
import { Titlebar } from '@/components/chrome/Titlebar';
import { ToastRegion } from '@/components/ui/Toast';
import { CommandPalette } from '@/features/command-palette/CommandPalette';
import { TerminalDrawer } from '@/features/terminal-drawer/TerminalDrawer';
import { ToolboxDrawer } from '@/features/toolbox-drawer/ToolboxDrawer';
import { RouteWorkspace } from '@/features/workspace/RouteWorkspace';
import {
  isEditableElement,
  isFocusInsideCodeEditor,
  isFocusInsideTerminal,
  matchesModKey,
} from '@/lib/shortcuts';
import {
  applyLanguageToDocument,
  applyReduceMotionToDocument,
  applyThemeToDocument,
  useAppStore,
} from '@/stores/useAppStore';

export function App() {
  const theme = useAppStore((s) => s.theme);
  const language = useAppStore((s) => s.language);
  const reduceMotion = useAppStore((s) => s.reduceMotion);
  const sidebarCollapsed = useAppStore((s) => s.sidebarCollapsed);

  const [isNarrowViewport, setIsNarrowViewport] = useState(
    () => typeof window !== 'undefined' && window.innerWidth < 1024,
  );

  useEffect(() => {
    applyThemeToDocument(theme);
  }, [theme]);

  useEffect(() => {
    applyLanguageToDocument(language);
  }, [language]);

  useEffect(() => {
    applyReduceMotionToDocument(reduceMotion);
  }, [reduceMotion]);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onResize = () => setIsNarrowViewport(window.innerWidth < 1024);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  useEffect(() => {
    const handleGlobalKeyDown = (event: KeyboardEvent) => {
      const store = useAppStore.getState();
      const key = event.key.toLowerCase();
      const mod = matchesModKey(event);

      // Ctrl+B / Ctrl+Alt+B -> Sidebar toggle (yields to xterm/PTY on plain Ctrl+B so tmux works)
      if (mod && !event.shiftKey && key === 'b') {
        if (!event.altKey && isFocusInsideTerminal(event.target)) {
          return;
        }
        event.preventDefault();
        store.toggleSidebar();
        return;
      }

      // Ctrl+K (yields to terminal & CodeMirror 6) or Ctrl+Shift+P (global conflict-free)
      if (
        (mod && !event.shiftKey && !event.altKey && key === 'k') ||
        (mod && event.shiftKey && !event.altKey && key === 'p')
      ) {
        if (
          key === 'k' &&
          (isFocusInsideTerminal(event.target) ||
            isFocusInsideCodeEditor(event.target))
        ) {
          return;
        }
        event.preventDefault();
        store.toggleDrawer('commandPalette');
        return;
      }

      // Ctrl+J or Ctrl+` (event.code === 'Backquote') -> Embedded PTY Terminal Drawer
      if (
        mod &&
        !event.shiftKey &&
        !event.altKey &&
        (key === 'j' || event.code === 'Backquote' || key === '`')
      ) {
        event.preventDefault();
        store.toggleDrawer('terminal');
        return;
      }

      // Ctrl+Shift+T -> Lean 10-Tool Developer Toolbox Drawer
      if (mod && event.shiftKey && !event.altKey && key === 't') {
        event.preventDefault();
        store.toggleDrawer('toolbox');
        return;
      }

      // Ctrl+Z -> Trigger active Undo Toast when not editing text
      if (mod && !event.shiftKey && !event.altKey && key === 'z') {
        if (isEditableElement(event.target)) {
          return;
        }
        if (store.triggerLatestUndo()) {
          event.preventDefault();
        }
      }
    };

    window.addEventListener('keydown', handleGlobalKeyDown);
    return () => window.removeEventListener('keydown', handleGlobalKeyDown);
  }, []);

  return (
    <div className="flex h-dvh w-screen flex-col overflow-hidden bg-canvas text-primary">
      <Titlebar width={isNarrowViewport ? 'narrow' : 'desktop'} />

      <div className="flex min-h-0 flex-1 overflow-hidden">
        <Sidebar />

        <div className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
          <PageHeader
            sidebar={
              isNarrowViewport
                ? 'narrow'
                : sidebarCollapsed
                  ? 'collapsed'
                  : 'expanded'
            }
          />

          <main className="min-h-0 flex-1 overflow-y-auto bg-canvas">
            <RouteWorkspace />
          </main>

          <TerminalDrawer />
        </div>
      </div>

      <CommandPalette />
      <ToolboxDrawer />
      <ToastRegion />
    </div>
  );
}

export default App;
