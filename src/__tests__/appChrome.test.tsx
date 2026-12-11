import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '@/App';
import { ModalBase } from '@/components/ui/ModalBase';
import { MIN_UNDO_TOAST_DURATION_MS, Toast } from '@/components/ui/Toast';
import { TypedConfirmModal } from '@/components/ui/TypedConfirmModal';
import { VENDOR_KEYS, VendorTile } from '@/components/ui/VendorTile';
import { translate } from '@/lib/i18n';
import {
  INITIAL_GROUP,
  applyLanguageToDocument,
  applyThemeToDocument,
  useAppStore,
} from '@/stores/useAppStore';

function resetStore() {
  useAppStore.setState({
    theme: 'light',
    language: 'en',
    sidebarCollapsed: false,
    activeRoute: 'dashboard',
    activeGroup: { ...INITIAL_GROUP },
    masterPowerOn: true,
    activeDrawer: 'none',
    reduceMotion: false,
    siteCount: 6,
    toasts: [],
  });
  applyThemeToDocument('light');
  applyLanguageToDocument('en');
}

describe('MyEnv Phase 0 App Chrome & Accessibility Contracts', () => {
  beforeEach(() => {
    vi.useRealTimers();
    resetStore();
  });

  it('1. renders all 10 v1.0 sidebar destinations plus pinned StackHealthPill and Settings with zero v2.0 bloat', () => {
    render(<App />);

    const sidebar = screen.getByTestId('app-sidebar');
    const navButtons = within(sidebar).getAllByRole('button');

    const expectedMainDestinations = [
      'Dashboard',
      'Startup Groups',
      'Sites',
      'Services',
      'Databases',
      'Network',
      'Environment',
      'Debug',
      'Cron',
      'AI & MCP',
    ];

    for (const label of expectedMainDestinations) {
      expect(within(sidebar).getByRole('button', { name: label })).toBeInTheDocument();
    }

    // Pinned footer: StackHealthPill + Settings
    expect(within(sidebar).getByTestId('stack-health-pill')).toBeInTheDocument();
    expect(within(sidebar).getByRole('button', { name: 'Settings' })).toBeInTheDocument();

    // Exact button count inside sidebar: 10 main + 1 StackHealthPill + 1 Settings = 12
    expect(navButtons).toHaveLength(12);

    // Zero v2.0 archive bloat items
    expect(within(sidebar).queryByText(/Containers/i)).not.toBeInTheDocument();
    expect(within(sidebar).queryByText(/Podman/i)).not.toBeInTheDocument();
    expect(within(sidebar).queryByText(/Remote Servers/i)).not.toBeInTheDocument();
    expect(within(sidebar).queryByText(/Image Studio/i)).not.toBeInTheDocument();
  });

  it('2. defaults to Architectural Light mode and toggles .dark class cleanly on ThemeToggle click', () => {
    render(<App />);

    expect(useAppStore.getState().theme).toBe('light');
    expect(document.documentElement.classList.contains('dark')).toBe(false);
    expect(document.documentElement.dataset.theme).toBe('light');

    const themeBtn = screen.getByTestId('theme-toggle');
    expect(themeBtn).toHaveAttribute('aria-pressed', 'false');

    fireEvent.click(themeBtn);
    expect(useAppStore.getState().theme).toBe('dark');
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(themeBtn).toHaveAttribute('aria-pressed', 'true');

    fireEvent.click(themeBtn);
    expect(useAppStore.getState().theme).toBe('light');
    expect(document.documentElement.classList.contains('dark')).toBe(false);
    expect(document.documentElement.dataset.theme).toBe('light');
  });

  it('3. toggles EN <-> ID cleanly when clicking Language Switcher', () => {
    render(<App />);

    const langBtn = screen.getByTestId('language-switcher');
    expect(langBtn).toHaveAttribute('data-locale', 'en');
    expect(document.documentElement.lang).toBe('en');
    expect(screen.getByRole('button', { name: 'Settings' })).toBeInTheDocument();

    fireEvent.click(langBtn);
    expect(langBtn).toHaveAttribute('data-locale', 'id');
    expect(document.documentElement.lang).toBe('id');
    expect(screen.getByRole('button', { name: 'Pengaturan' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Hentikan semua/i })).toBeInTheDocument();

    fireEvent.click(langBtn);
    expect(langBtn).toHaveAttribute('data-locale', 'en');
    expect(document.documentElement.lang).toBe('en');
    expect(screen.getByRole('button', { name: 'Settings' })).toBeInTheDocument();
  });

  it('4. toggles Sidebar Expanded <-> IconRail on Ctrl+B shortcut', () => {
    render(<App />);

    const sidebar = screen.getByTestId('app-sidebar');
    expect(sidebar).toHaveAttribute('data-state', 'expanded');

    fireEvent.keyDown(window, { key: 'b', ctrlKey: true });
    expect(sidebar).toHaveAttribute('data-state', 'icon-rail');

    fireEvent.keyDown(window, { key: 'b', ctrlKey: true });
    expect(sidebar).toHaveAttribute('data-state', 'expanded');
  });

  it('5. Toast (tone="undo") defaults to >= 8000ms and pauses auto-dismiss on mouseEnter and focus (WCAG SC 2.2.1)', () => {
    vi.useFakeTimers();
    const onDismiss = vi.fn();
    const onUndo = vi.fn();

    render(
      <Toast
        tone="undo"
        title="Active stack stopped"
        onUndo={onUndo}
        onDismiss={onDismiss}
      />,
    );

    const toastEl = screen.getByRole('status');
    expect(Number(toastEl.dataset.durationMs)).toBeGreaterThanOrEqual(
      MIN_UNDO_TOAST_DURATION_MS,
    );

    // Advance 4000ms: still visible
    act(() => {
      vi.advanceTimersByTime(4000);
    });
    expect(onDismiss).not.toHaveBeenCalled();

    // Hover pauses timer indefinitely
    fireEvent.mouseEnter(toastEl);
    expect(toastEl).toHaveAttribute('data-paused', 'true');
    act(() => {
      vi.advanceTimersByTime(20000);
    });
    expect(onDismiss).not.toHaveBeenCalled();

    // Focus keeps timer paused even after mouse leaves
    const undoBtn = screen.getByRole('button', { name: /Undo/i });
    fireEvent.focus(undoBtn);
    fireEvent.mouseLeave(toastEl);
    act(() => {
      vi.advanceTimersByTime(20000);
    });
    expect(onDismiss).not.toHaveBeenCalled();

    // Leaving focus resumes remaining ~4000ms
    fireEvent.blur(undoBtn, { relatedTarget: document.body });
    act(() => {
      vi.advanceTimersByTime(3500);
    });
    expect(onDismiss).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('6. ModalBase dismisses on Escape, while TerminalDrawer does NOT dismiss on Escape (Vim-safe)', () => {
    const onModalClose = vi.fn();
    const { unmount } = render(
      <ModalBase open onClose={onModalClose} title="Port diagnosis">
        <p>Port 80 is owned by PID 4 HTTP.sys.</p>
      </ModalBase>,
    );

    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByTestId('modal-scrim')).toHaveClass('myenv-scrim');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onModalClose).toHaveBeenCalledTimes(1);
    unmount();

    // Now test TerminalDrawer inside App
    render(<App />);
    fireEvent.keyDown(window, { key: 'j', ctrlKey: true });
    const terminalDrawer = screen.getByTestId('terminal-drawer');
    expect(terminalDrawer).toBeInTheDocument();

    // Escape inside or outside terminal MUST NOT dismiss it
    const promptInput = within(terminalDrawer).getByRole('textbox');
    promptInput.focus();
    fireEvent.keyDown(promptInput, { key: 'Escape' });
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.getByTestId('terminal-drawer')).toBeInTheDocument();

    // Ctrl+J closes it cleanly
    fireEvent.keyDown(window, { key: 'j', ctrlKey: true });
    expect(screen.queryByTestId('terminal-drawer')).not.toBeInTheDocument();
  });

  it('7. TypedConfirmModal keeps destructive confirm button disabled until exact confirmation token is entered', () => {
    const onConfirm = vi.fn();
    const onClose = vi.fn();

    render(
      <TypedConfirmModal
        open
        onClose={onClose}
        onConfirm={onConfirm}
        title="Delete database shop_local"
        expectedToken="shop_local"
        confirmLabel="Delete database"
      />,
    );

    const confirmBtn = screen.getByRole('button', { name: 'Delete database' });
    const input = screen.getByRole('textbox');

    expect(confirmBtn).toBeDisabled();

    fireEvent.change(input, { target: { value: 'shop_loca' } });
    expect(confirmBtn).toBeDisabled();

    fireEvent.change(input, { target: { value: 'SHOP_LOCAL' } });
    expect(confirmBtn).toBeDisabled();

    fireEvent.change(input, { target: { value: 'shop_local' } });
    expect(confirmBtn).toBeEnabled();

    fireEvent.click(confirmBtn);
    expect(onConfirm).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('8. preserves Toolbox state in Zustand while unmounting DOM on close and renders all 38 VendorTiles + split Master Stack controls', () => {
    render(<App />);

    // Split Master Stack Control: sibling GroupLink + standalone Switch (zero nested button inside button)
    const groupLinkBtn = screen.getByTestId('group-link-btn');
    const masterSwitch = screen.getByTestId('master-power-switch');
    expect(groupLinkBtn.contains(masterSwitch)).toBe(false);
    expect(masterSwitch.contains(groupLinkBtn)).toBe(false);
    expect(masterSwitch).toHaveAttribute('role', 'switch');
    expect(masterSwitch).toHaveAttribute('aria-checked', 'true');

    // Open Toolbox via Ctrl+Shift+T, edit payload, close via Escape (DOM unmounts), reopen and confirm state persisted
    expect(screen.queryByTestId('toolbox-drawer')).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: 'T', ctrlKey: true, shiftKey: true });
    const toolbox = screen.getByTestId('toolbox-drawer');
    expect(toolbox).toBeInTheDocument();

    const textarea = within(toolbox).getByLabelText(/Input payload/i);
    fireEvent.change(textarea, { target: { value: '{"persisted":true}' } });

    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.queryByTestId('toolbox-drawer')).not.toBeInTheDocument();

    fireEvent.keyDown(window, { key: 'T', ctrlKey: true, shiftKey: true });
    const reopenedTextarea = within(screen.getByTestId('toolbox-drawer')).getByLabelText(
      /Input payload/i,
    );
    expect(reopenedTextarea).toHaveValue('{"persisted":true}');

    // Verify all 38 VendorTile keys from figcraft.connect.json render valid SVGs
    expect(VENDOR_KEYS).toHaveLength(38);
    const { container } = render(
      <div>
        {VENDOR_KEYS.map((vendor) => (
          <VendorTile key={vendor} vendor={vendor} />
        ))}
      </div>,
    );
    expect(container.querySelectorAll('svg')).toHaveLength(38);
  });

  it('9. stopAllServices() emits localized Undo Toast title and interpolated {group} description in both en and id locales', () => {
    const locales = ['en', 'id'] as const;

    for (const locale of locales) {
      resetStore();
      useAppStore.getState().setLanguage(locale);

      const { unmount } = render(<App />);

      act(() => {
        useAppStore.getState().stopAllServices();
      });

      const stateAfterStop = useAppStore.getState();
      expect(stateAfterStop.masterPowerOn).toBe(false);
      expect(stateAfterStop.activeGroup.runningCount).toBe(0);
      expect(stateAfterStop.toasts).toHaveLength(1);

      const expectedTitle = translate(locale, 'toast.stackStoppedTitle');
      const expectedDesc = translate(locale, 'toast.stackStoppedDesc', {
        group: INITIAL_GROUP.name,
      });

      const toastItem = stateAfterStop.toasts[0];
      expect(toastItem).toBeDefined();
      expect(toastItem?.tone).toBe('undo');
      expect(toastItem?.durationMs).toBeGreaterThanOrEqual(MIN_UNDO_TOAST_DURATION_MS);
      expect(toastItem?.title).toBe(expectedTitle);
      expect(toastItem?.description).toBe(expectedDesc);
      expect(toastItem?.description).toContain(INITIAL_GROUP.name);
      expect(toastItem?.description).not.toContain('{group}');

      if (locale === 'en') {
        expect(toastItem?.title).toBe('Active stack stopped');
        expect(toastItem?.description).toBe(
          'All services in Laravel Core were stopped cleanly. Press Ctrl+Z to undo.',
        );
      } else {
        expect(toastItem?.title).toBe('Stack aktif dihentikan');
        expect(toastItem?.description).toBe(
          'Semua layanan di Laravel Core dihentikan dengan aman. Tekan Ctrl+Z untuk membatalkan.',
        );
      }

      const toastRegion = screen.getByLabelText('Notifications');
      const statusToast = within(toastRegion).getByRole('status');
      expect(statusToast).toHaveAttribute('data-tone', 'undo');
      expect(within(statusToast).getByText(expectedTitle)).toBeInTheDocument();
      expect(within(statusToast).getByText(expectedDesc)).toBeInTheDocument();

      // Triggering Undo restores previous stack running count and master power state
      act(() => {
        expect(useAppStore.getState().triggerLatestUndo()).toBe(true);
      });
      expect(useAppStore.getState().masterPowerOn).toBe(true);
      expect(useAppStore.getState().activeGroup.runningCount).toBe(
        INITIAL_GROUP.runningCount,
      );
      expect(useAppStore.getState().toasts).toHaveLength(0);

      unmount();
    }
  });
});
