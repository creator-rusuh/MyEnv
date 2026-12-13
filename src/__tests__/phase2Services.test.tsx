import { EditorState } from '@codemirror/state';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '@/App';
import { createConfigEditorExtensions } from '@/features/services/configEditorExtensions';
import { PhpExtensionsTab } from '@/features/services/PhpExtensionsTab';
import { PortConflictBanner } from '@/features/services/PortConflictBanner';
import { computeSafeShiftPort } from '@/features/services/portConflict';
import { ServicesPage } from '@/features/services/ServicesPage';
import { resolveConflictTargetService } from '@/features/services/conflictTarget';
import {
  listPhpExtensions,
  listServicesCatalog,
  resetPhase2PreviewState,
  type PortConflictDiagnosis,
} from '@/lib/phase2Ipc';
import {
  INITIAL_GROUP,
  applyLanguageToDocument,
  applyThemeToDocument,
  useAppStore,
} from '@/stores/useAppStore';

function resetAll() {
  resetPhase2PreviewState();
  useAppStore.setState({
    theme: 'light',
    language: 'en',
    sidebarCollapsed: false,
    activeRoute: 'services',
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

describe('Phase 2 Frontend: Services (11), CodeMirror 6 + CST (22/44), PHP .dll (22B), Port Conflict (04) & PTY Terminal (05)', () => {
  beforeEach(() => {
    resetAll();
  });

  it('1. ServicesPage (11) renders 33 built-in modules, parallel MySQL :3306 & MariaDB :3307, Community Windows build badge on Redis/Memcached, disabled FrankenPHP card, and category filtering', async () => {
    render(<ServicesPage />);

    await waitFor(() => {
      expect(screen.getByTestId('services-catalog-grid')).toBeInTheDocument();
    });

    expect(screen.getByTestId('services-total-badge')).toHaveTextContent('33 built-in modules');
    expect(screen.getByTestId('services-core-badge')).toHaveTextContent('12 Phase 2 core');

    // MySQL :3306 and MariaDB :3307 parallel
    const mysqlCard = screen.getByTestId('service-card-mysql');
    const mariadbCard = screen.getByTestId('service-card-mariadb');
    expect(within(mysqlCard).getByText(':3306')).toBeInTheDocument();
    expect(within(mariadbCard).getByText(':3307')).toBeInTheDocument();
    expect(within(mariadbCard).getByText(/Parallel :3307/i)).toBeInTheDocument();

    // Redis & Memcached Community Windows build badge
    const redisCard = screen.getByTestId('service-card-redis');
    const memcachedCard = screen.getByTestId('service-card-memcached');
    expect(within(redisCard).getByText('Community Windows build')).toBeInTheDocument();
    expect(within(memcachedCard).getByText('Community Windows build')).toBeInTheDocument();

    // FrankenPHP disabled card with explicit Linux/macOS/WSL-only reason (WCAG AA compliant)
    const frankenCard = screen.getByTestId('service-card-frankenphp');
    expect(frankenCard).toHaveAttribute('data-unsupported', 'true');
    expect(frankenCard).toHaveAttribute('aria-disabled', 'true');
    expect(within(frankenCard).getByText('Linux/macOS/WSL-only')).toBeInTheDocument();
    expect(
      within(frankenCard).getByText(/does not provide an official stable native Windows binary/i),
    ).toBeInTheDocument();
    expect(screen.getByTestId('service-unsupported-btn-frankenphp')).toBeDisabled();

    // Category filter: Databases shows exactly 6 portable native databases
    fireEvent.click(screen.getByRole('tab', { name: 'Databases' }));
    const dbGrid = screen.getByTestId('services-catalog-grid');
    expect(within(dbGrid).getAllByRole('article')).toHaveLength(6);
    expect(screen.getByTestId('service-card-mysql')).toBeInTheDocument();
    expect(screen.getByTestId('service-card-mariadb')).toBeInTheDocument();
    expect(screen.queryByTestId('service-card-nginx')).not.toBeInTheDocument();

    // Filtered-empty state & reset filters
    fireEvent.change(screen.getByTestId('services-search-input'), {
      target: { value: 'nonexistent-service-xyz' },
    });
    expect(screen.getByTestId('services-empty-filtered')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Reset filters' }));
    expect(screen.getByTestId('service-card-nginx')).toBeInTheDocument();
  });

  it('2. ServiceDetailPanel (22, 44) preserves comments across Visual Form -> Raw CodeMirror 6, locks Visual Form + disables Save on syntax error, and restores via Revert last valid', async () => {
    // Also verify real CodeMirror 6 EditorState + extensions construct cleanly
    const cmState = EditorState.create({
      doc: '; comment\nmemory_limit = 512M\n',
      extensions: createConfigEditorExtensions({
        onChange: () => {},
        onSave: () => {},
      }),
    });
    expect(cmState.doc.lines).toBe(3);

    render(<ServicesPage />);
    await waitFor(() => {
      expect(screen.getByTestId('service-configure-btn-php')).toBeInTheDocument();
    });

    // Open PHP Service Detail
    fireEvent.click(screen.getByTestId('service-configure-btn-php'));
    await waitFor(() => {
      expect(screen.getByTestId('service-detail-panel')).toBeInTheDocument();
    });

    // Wait for Visual Form field to load
    const memoryInput = await screen.findByLabelText('Memory limit');
    expect(memoryInput).toHaveValue('512M');

    // Edit memory_limit in Visual Form
    fireEvent.change(memoryInput, { target: { value: '1G' } });

    // Switch to Raw CodeMirror 6 and verify lossless comment preservation
    fireEvent.click(screen.getByTestId('config-mode-raw'));
    const rawEditor = await screen.findByTestId('codemirror-raw-input');
    await waitFor(() => {
      expect((rawEditor as HTMLTextAreaElement).value).toContain(
        'memory_limit = 1G ; keep inline comment intact',
      );
    });
    expect((rawEditor as HTMLTextAreaElement).value).toContain(
      '; Custom developer comment: preserve this header verbatim on Visual Form saves!',
    );

    // Inject broken syntax to trigger Syntax Error Lock Banner (44)
    fireEvent.change(rawEditor, {
      target: { value: '[PHP\nbroken syntax without equals\nmemory_limit = 512MB\n' },
    });

    // Visual Form is locked (Raw only), Save & Auto-restart are disabled
    expect(screen.getByTestId('syntax-error-lock-banner')).toBeInTheDocument();
    expect(screen.getByTestId('raw-only-badge')).toHaveTextContent('Raw only');
    expect(screen.getByTestId('config-mode-visual')).toBeDisabled();
    expect(screen.getByTestId('config-save-btn')).toBeDisabled();
    expect(screen.getByTestId('auto-restart-switch')).toBeDisabled();

    // Click Revert last valid -> diff preview modal opens -> Confirm revert restores valid config
    fireEvent.click(screen.getByTestId('revert-last-valid-btn'));
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByTestId('revert-diff-preview')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('confirm-revert-btn'));

    await waitFor(() => {
      expect(screen.queryByTestId('syntax-error-lock-banner')).not.toBeInTheDocument();
    });
    expect(screen.getByTestId('config-mode-visual')).toBeEnabled();
    expect(screen.getByTestId('auto-restart-switch')).toBeEnabled();
    expect((screen.getByTestId('codemirror-raw-input') as HTMLTextAreaElement).value).toContain(
      'memory_limit = 512M ; keep inline comment intact',
    );
  });

  it('3. PhpExtensionsTab (22B) displays FastCGI 9500-9599 & Xdebug 9600-9699 bands, enforces TS/NTS & VS16/VS17 locks, and toggles compatible extensions cleanly', async () => {
    const onConfigPatched = vi.fn();
    render(
      <PhpExtensionsTab
        version="8.4.5"
        availableVersions={['8.4.5', '8.3.16']}
        onConfigPatched={onConfigPatched}
      />,
    );

    await waitFor(() => {
      expect(screen.getByTestId('php-ext-row-xdebug')).toBeInTheDocument();
    });

    // Dedicated PHP port bands & x64 chip
    expect(screen.getByTestId('php-fastcgi-band')).toHaveTextContent(':9500');
    expect(screen.getByTestId('php-xdebug-band')).toHaveTextContent(':9600');
    expect(screen.getByTestId('php-ext-arch-chip')).toHaveTextContent('x64');

    // All 14 extensions rendered in table
    const rows = screen.getAllByTestId(/^php-ext-row-/);
    expect(rows).toHaveLength(14);

    // Default 8.4.5 + NTS + VS17: redis is compatible & toggleable
    const redisSwitch = screen.getByTestId('php-ext-switch-redis');
    expect(redisSwitch).toBeEnabled();
    expect(redisSwitch).toHaveAttribute('aria-checked', 'false');

    fireEvent.click(redisSwitch);
    await waitFor(() => {
      expect(screen.getByTestId('php-ext-switch-redis')).toHaveAttribute('aria-checked', 'true');
    });
    expect(onConfigPatched).toHaveBeenCalledTimes(1);

    // Switch Thread Safety to TS -> redis becomes locked with explicit TS/NTS reason
    fireEvent.click(screen.getByTestId('php-ext-ts-ts'));
    await waitFor(() => {
      expect(screen.getByTestId('php-ext-switch-redis')).toBeDisabled();
    });
    const redisRowTs = screen.getByTestId('php-ext-row-redis');
    expect(within(redisRowTs).getByText('Locked')).toBeInTheDocument();
    expect(within(redisRowTs).getByText(/Thread safety mismatch/i)).toBeInTheDocument();

    // Switch back to NTS, then switch Compiler to VS16 on PHP 8.4 -> compiler ABI lock on xdebug
    fireEvent.click(screen.getByTestId('php-ext-ts-nts'));
    fireEvent.click(screen.getByTestId('php-ext-compiler-vs16'));
    await waitFor(() => {
      expect(screen.getByTestId('php-ext-switch-xdebug')).toBeDisabled();
    });
    const xdebugRowVs16 = screen.getByTestId('php-ext-row-xdebug');
    expect(
      within(xdebugRowVs16).getByText(/Compiler ABI mismatch: PHP 8.4 requires VS17/i),
    ).toBeInTheDocument();
  });

  it('4. PortConflictBanner (04) disables Kill PID on PID 4 HTTP.sys, displays W3SVC (IIS) suspect & safe port shift, and renders user-process startTimeNs metadata', () => {
    const onShiftPorts = vi.fn();
    const onInspectHelper = vi.fn();
    const onTerminate = vi.fn();

    const conflicts: PortConflictDiagnosis[] = [
      {
        port: 80,
        expectedOwnerId: 'nginx',
        liveOwner: {
          port: 80,
          protocol: 'tcp',
          localAddr: '0.0.0.0',
          pid: 4,
          processName: 'System (HTTP.sys)',
          startTimeNs: '0',
          exePath: null,
          isPid4HttpSys: true,
          httpSysSuspects: ['W3SVC (IIS)', 'WinRM'],
        },
        remediationHint: 'Stop W3SVC via Helper or shift Nginx to :8080 / :8443.',
      },
      {
        port: 5432,
        expectedOwnerId: 'postgresql',
        liveOwner: {
          port: 5432,
          protocol: 'tcp',
          localAddr: '127.0.0.1',
          pid: 8842,
          processName: 'postgres.exe',
          startTimeNs: '13440000001987654321',
          exePath: 'C:\\Program Files\\PostgreSQL\\16\\bin\\postgres.exe',
          isPid4HttpSys: false,
          httpSysSuspects: [],
        },
        remediationHint: 'Terminate verified PID or shift PostgreSQL to :5433.',
      },
    ];

    render(
      <PortConflictBanner
        conflicts={conflicts}
        onShiftPorts={onShiftPorts}
        onInspectHelper={onInspectHelper}
        onTerminateUserProcess={onTerminate}
      />,
    );

    const pid4Item = screen.getByTestId('port-conflict-item-80');
    expect(pid4Item).toHaveAttribute('data-pid4', 'true');
    expect(within(pid4Item).getByText('ERR_PID4_SYSTEM_PROTECTED')).toBeInTheDocument();
    expect(within(pid4Item).getByText('W3SVC (IIS)')).toBeInTheDocument();

    // Kill PID MUST be strictly disabled for PID 4 HTTP.sys
    const killPid4Btn = screen.getByTestId('kill-pid-btn-80');
    expect(killPid4Btn).toBeDisabled();

    // Safe actions work cleanly
    fireEvent.click(screen.getByTestId('shift-port-btn-80'));
    expect(onShiftPorts).toHaveBeenCalledWith(conflicts[0], 8080);

    fireEvent.click(screen.getByTestId('inspect-helper-btn-80'));
    expect(onInspectHelper).toHaveBeenCalledWith(conflicts[0]);

    // User process item shows pid, processName, exePath, and 64-bit startTimeNs
    const userItem = screen.getByTestId('port-conflict-item-5432');
    expect(within(userItem).getByText('postgres.exe')).toBeInTheDocument();
    expect(within(userItem).getByText('8842')).toBeInTheDocument();
    expect(
      within(userItem).getByText('C:\\Program Files\\PostgreSQL\\16\\bin\\postgres.exe'),
    ).toBeInTheDocument();
    expect(within(userItem).getByText('13440000001987654321')).toBeInTheDocument();
    expect(screen.getByTestId('kill-pid-btn-5432')).toBeEnabled();
  });

  it('5. TerminalDrawer (05) opens via Ctrl+` and Ctrl+J, NEVER closes on Escape (Vim-safe), and exposes accessible drag-resize splitter (160..520px)', async () => {
    useAppStore.getState().setActiveRoute('dashboard');
    render(<App />);

    expect(screen.queryByTestId('terminal-drawer')).not.toBeInTheDocument();

    // Open via Ctrl+` (Backquote)
    fireEvent.keyDown(window, { key: '`', code: 'Backquote', ctrlKey: true });
    const drawer = await screen.findByTestId('terminal-drawer');
    expect(drawer).toBeInTheDocument();

    // Wait for initial preview PTY handshake to settle cleanly inside act
    await waitFor(() => {
      expect(
        within(drawer).getAllByText(/MyEnv Embedded ConPTY \(PowerShell 7\)/i).length,
      ).toBeGreaterThan(0);
    });

    // Escape inside terminal or on document MUST NOT dismiss drawer
    const input = within(drawer).getByRole('textbox');
    input.focus();
    fireEvent.keyDown(input, { key: 'Escape' });
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.getByTestId('terminal-drawer')).toBeInTheDocument();

    // Accessible drag-resize splitter with ARIA separator attributes + keyboard resize
    const splitter = screen.getByTestId('terminal-resize-handle');
    expect(splitter).toHaveAttribute('role', 'separator');
    expect(splitter).toHaveAttribute('aria-orientation', 'horizontal');
    expect(splitter).toHaveAttribute('aria-valuemin', '160');
    expect(splitter).toHaveAttribute('aria-valuemax', '520');
    const initialVal = Number(splitter.getAttribute('aria-valuenow'));

    fireEvent.keyDown(splitter, { key: 'ArrowUp' });
    expect(Number(splitter.getAttribute('aria-valuenow'))).toBe(initialVal + 20);

    fireEvent.keyDown(splitter, { key: 'End' });
    expect(Number(splitter.getAttribute('aria-valuenow'))).toBe(520);

    fireEvent.keyDown(splitter, { key: 'Home' });
    expect(Number(splitter.getAttribute('aria-valuenow'))).toBe(160);

    // Close via Ctrl+J, then re-open via Ctrl+J
    fireEvent.keyDown(window, { key: 'j', ctrlKey: true });
    expect(screen.queryByTestId('terminal-drawer')).not.toBeInTheDocument();

    fireEvent.keyDown(window, { key: 'j', ctrlKey: true });
    const reopened = await screen.findByTestId('terminal-drawer');
    expect(reopened).toBeInTheDocument();
    await waitFor(() => {
      expect(
        within(reopened).getAllByText(/MyEnv Embedded ConPTY \(PowerShell 7\)/i).length,
      ).toBeGreaterThan(0);
    });
  });

  it('6. PhpExtensionsTab (M2) renders "SHA-256 verified" ONLY when sha256Verified === true and shows honest Unverified / Not installed badges otherwise', async () => {
    const catalogRes = await listPhpExtensions({
      version: '8.4.5',
      threadSafety: 'NTS',
      compiler: 'VS17',
    });
    expect(catalogRes.ok).toBe(true);
    if (!catalogRes.ok) return;

    render(<PhpExtensionsTab version="8.4.5" availableVersions={['8.4.5', '8.3.16']} />);

    await waitFor(() => {
      expect(screen.getByTestId('php-ext-row-igbinary')).toBeInTheDocument();
    });

    // Verified bundled extension (sha256Verified === true)
    const intlRow = screen.getByTestId('php-ext-row-intl');
    expect(within(intlRow).getByTestId('php-ext-integrity-intl')).toHaveTextContent(
      'SHA-256 verified',
    );

    // Installed but unverified PECL extension (sha256Verified === false)
    const igbinaryRow = screen.getByTestId('php-ext-row-igbinary');
    expect(within(igbinaryRow).queryByText('SHA-256 verified')).not.toBeInTheDocument();
    expect(within(igbinaryRow).getByTestId('php-ext-integrity-igbinary')).toHaveTextContent(
      'Unverified digest',
    );

    // Uninstalled PECL extension (installed === false, sha256Verified === false)
    const xdebugRow = screen.getByTestId('php-ext-row-xdebug');
    expect(within(xdebugRow).queryByText('SHA-256 verified')).not.toBeInTheDocument();
    expect(within(xdebugRow).getByTestId('php-ext-integrity-xdebug')).toHaveTextContent(
      'Not installed',
    );

    // Exhaustive check across all 14 rows matching fixture sha256Verified flags
    for (const ext of catalogRes.data.extensions) {
      const row = screen.getByTestId(`php-ext-row-${ext.id}`);
      if (ext.installed && ext.sha256Verified === true) {
        expect(within(row).getByText('SHA-256 verified')).toBeInTheDocument();
      } else {
        expect(within(row).queryByText('SHA-256 verified')).not.toBeInTheDocument();
      }
    }
  });

  it('7. computeSafeShiftPort (I1) maps 80->8080, 443->8443, skips PHP/v2 reserved bands, stays in 1024..=65535, and resolveConflictTargetService resolves web_server aliases cleanly', async () => {
    expect(computeSafeShiftPort(80)).toBe(8080);
    expect(computeSafeShiftPort(443)).toBe(8443);

    const reservedBands: ReadonlyArray<readonly [number, number]> = [
      [9500, 9699],
      [13300, 13999],
      [23300, 23999],
      [33300, 33999],
    ];
    const inReservedBand = (p: number) =>
      reservedBands.some(([start, end]) => p >= start && p <= end);

    // Explicitly test ports whose +1000 offset lands in each reserved band + high-port overflow boundary
    const probePorts = [
      21,
      53,
      8500, // +1000 -> 9500 (PHP FastCGI/Xdebug band 9500..=9699)
      8650, // +1000 -> 9650 (PHP Xdebug band 9500..=9699)
      12300, // +1000 -> 13300 (v2 reserved 13300..=13999)
      12999, // +1000 -> 13999 (v2 reserved 13300..=13999)
      22300, // +1000 -> 23300 (v2 reserved 23300..=23999)
      22999, // +1000 -> 23999 (v2 reserved 23300..=23999)
      32300, // +1000 -> 33300 (v2 reserved 33300..=33999)
      32999, // +1000 -> 33999 (v2 reserved 33300..=33999)
      64536, // +1000 -> 65536 (overflow guard)
      65000, // +1000 -> 66000 (overflow guard)
      65535, // max TCP port
    ];

    for (const port of probePorts) {
      const shifted = computeSafeShiftPort(port);
      expect(shifted).toBeGreaterThanOrEqual(1024);
      expect(shifted).toBeLessThanOrEqual(65535);
      expect(shifted).not.toBe(port);
      expect(inReservedBand(shifted)).toBe(false);
    }

    expect(computeSafeShiftPort(8500)).toBe(9700);
    expect(computeSafeShiftPort(12300)).toBe(14000);
    expect(computeSafeShiftPort(22300)).toBe(24000);
    expect(computeSafeShiftPort(32300)).toBe(34000);
    expect(computeSafeShiftPort(65000)).toBe(64000);

    // Web server group alias resolution
    const catalogRes = await listServicesCatalog();
    expect(catalogRes.ok).toBe(true);
    if (!catalogRes.ok) return;

    const webServerAlias = resolveConflictTargetService('web_server', catalogRes.data);
    expect(webServerAlias.serviceId).toBe('nginx');
    expect(webServerAlias.version).toBe('1.27.4');

    const webServerPrimaryAlias = resolveConflictTargetService(
      'web_server_primary',
      catalogRes.data,
    );
    expect(webServerPrimaryAlias.serviceId).toBe('nginx');
    expect(webServerPrimaryAlias.version).toBe('1.27.4');

    // Named non-web service resolves directly
    const pgResolved = resolveConflictTargetService('postgresql', catalogRes.data);
    expect(pgResolved.serviceId).toBe('postgresql');
    expect(pgResolved.version).toBe('17.2');
  });
});
