import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { MIN_UNDO_TOAST_DURATION_MS, ToastRegion } from '@/components/ui/Toast';
import { DashboardPage } from '@/features/dashboard/DashboardPage';
import { DatabasesPage } from '@/features/databases/DatabasesPage';
import { EnvironmentPage } from '@/features/environment/EnvironmentPage';
import { SitesPage } from '@/features/sites/SitesPage';
import { StartupGroupsPage } from '@/features/startup-groups/StartupGroupsPage';
import { TrayPopover } from '@/features/tray/TrayPopover';
import { resetPhase2PreviewState } from '@/lib/phase2Ipc';
import { MASKED_ENV_SENTINEL, resetPhase3PreviewState } from '@/lib/phase3Ipc';
import {
  INITIAL_GROUP,
  applyLanguageToDocument,
  applyThemeToDocument,
  useAppStore,
} from '@/stores/useAppStore';

function setViewportWidth(width: number): void {
  Object.defineProperty(window, 'innerWidth', {
    writable: true,
    configurable: true,
    value: width,
  });
  window.dispatchEvent(new Event('resize'));
}

function resetAllState(): void {
  setViewportWidth(1280);
  resetPhase2PreviewState();
  resetPhase3PreviewState();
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
    stackRevision: 0,
    selectedSiteId: null,
    selectedSiteDomain: null,
    toasts: [],
  });
  applyThemeToDocument('light');
  applyLanguageToDocument('en');
}

describe('Phase 3 Frontend UI Verification: Dashboard, Sites, Startup Groups, Environment, Databases & Modern Tray', () => {
  beforeEach(() => {
    resetAllState();
  });

  it('1. Dashboard (01/04/46): renders Stack Topology, switches Global PHP inline (AC-DASH-01), updates Master-Detail Inspector on row click (AC-DASH-02), and blocks Kill PID on PID 4 HTTP.sys (AC-DASH-04)', async () => {
    const user = userEvent.setup();
    render(
      <>
        <DashboardPage />
        <ToastRegion />
      </>,
    );

    // Topology Card is present with sole grid surface
    const topologyCard = screen.getByTestId('stack-topology-card');
    expect(topologyCard).toBeInTheDocument();
    expect(topologyCard).toHaveClass('myenv-topology-grid');
    expect(within(topologyCard).getByText(/FastCGI :9500/i)).toBeInTheDocument();
    expect(within(topologyCard).getByText(/Xdebug :9600/i)).toBeInTheDocument();

    // AC-DASH-04: PID 4 HTTP.sys Port Conflict Banner strictly disables Kill PID
    const pid4Item = screen.getByTestId('port-conflict-item-80');
    expect(pid4Item).toHaveAttribute('data-pid4', 'true');
    expect(within(pid4Item).getByText('ERR_PID4_SYSTEM_PROTECTED')).toBeInTheDocument();
    expect(screen.getByTestId('kill-pid-btn-80')).toBeDisabled();

    // AC-DASH-01: Switch Global PHP inline via Topology dropdown
    const phpSelect = screen.getByTestId('global-php-select');
    expect(phpSelect).toHaveValue('8.4.5');
    await user.selectOptions(phpSelect, '8.3.16');

    await waitFor(() => {
      expect(screen.getByTestId('global-php-select')).toHaveValue('8.3.16');
      expect(within(topologyCard).getByText(/FastCGI :9510/i)).toBeInTheDocument();
      expect(within(topologyCard).getByText(/Xdebug :9610/i)).toBeInTheDocument();
    });

    // AC-DASH-02: Clicking service row updates right Configuration Inspector inline
    const inspector = screen.getByTestId('dashboard-service-inspector');
    expect(within(inspector).getByRole('heading', { name: 'Nginx' })).toBeInTheDocument();

    await user.click(screen.getByTestId('dashboard-service-row-mysql'));
    expect(within(inspector).getByRole('heading', { name: 'MySQL' })).toBeInTheDocument();
    expect(within(inspector).getByText(':3306')).toBeInTheDocument();
    expect(within(inspector).getByText('Non-destructive lock active')).toBeInTheDocument();

    await user.click(screen.getByTestId('dashboard-service-row-mariadb'));
    expect(within(inspector).getByRole('heading', { name: 'MariaDB' })).toBeInTheDocument();
    expect(within(inspector).getByText(':3307')).toBeInTheDocument();
  });

  it('2. Sites (09/41/10/10B): toggles Grid/List view, validates NewSiteModal DB Engine picker & preserves input on error, and verifies SiteDetail SVG breadcrumb, non-shell Workers, and masked .env reveal toggle', async () => {
    const user = userEvent.setup();
    render(
      <>
        <SitesPage />
        <ToastRegion />
      </>,
    );

    // Grid <-> List view toggle
    expect(screen.getByTestId('sites-grid-view')).toBeInTheDocument();
    await user.click(screen.getByTestId('sites-view-list-btn'));
    expect(screen.getByTestId('sites-list-view')).toBeInTheDocument();
    expect(screen.queryByTestId('sites-grid-view')).not.toBeInTheDocument();

    await user.click(screen.getByTestId('sites-view-grid-btn'));
    expect(screen.getByTestId('sites-grid-view')).toBeInTheDocument();

    // Open NewSiteModal (41) and inspect interactive Database Engine radio selector
    await user.click(screen.getByTestId('sites-new-project-btn'));
    const dialog = screen.getByRole('dialog');
    expect(dialog).toBeInTheDocument();

    const dbRadioIds = ['mysql', 'mariadb', 'postgresql', 'sqlite', 'none'] as const;
    for (const dbId of dbRadioIds) {
      expect(within(dialog).getByTestId(`new-site-db-${dbId}`)).toHaveAttribute('role', 'radio');
    }

    // Select PostgreSQL then None (hides DB name input) then MariaDB
    await user.click(within(dialog).getByTestId('new-site-db-postgresql'));
    expect(within(dialog).getByTestId('new-site-db-postgresql')).toHaveAttribute(
      'aria-checked',
      'true',
    );
    await user.click(within(dialog).getByTestId('new-site-db-none'));
    expect(within(dialog).queryByTestId('new-site-dbname-input')).not.toBeInTheDocument();
    await user.click(within(dialog).getByTestId('new-site-db-mariadb'));
    expect(within(dialog).getByTestId('new-site-dbname-input')).toBeInTheDocument();

    // Trigger inline validation error and verify typed values are preserved
    const domainInput = within(dialog).getByTestId('new-site-domain-input');
    const folderInput = within(dialog).getByTestId('new-site-folder-input');
    await user.type(domainInput, 'bad domain');
    await user.type(folderInput, 'C:\\Users\\dev\\Sites\\draft-app');
    await user.click(within(dialog).getByTestId('new-site-submit-btn'));

    expect(within(dialog).getByRole('alert')).toHaveTextContent(
      /Enter a valid local domain/i,
    );
    expect(domainInput).toHaveValue('bad domain');
    expect(folderInput).toHaveValue('C:\\Users\\dev\\Sites\\draft-app');

    // Dismiss modal with Escape
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    // Open SiteDetailPage (10/10B) for shop.test
    await user.click(screen.getByTestId('site-detail-btn-site-shop'));
    const detailPage = await screen.findByTestId('site-detail-page');
    expect(detailPage).toBeInTheDocument();

    // SVG breadcrumb: contains SVG icons and NEVER renders ASCII '<-'
    const breadcrumbNav = within(detailPage).getByRole('navigation', {
      name: 'Site breadcrumb',
    });
    expect(breadcrumbNav.querySelectorAll('svg').length).toBeGreaterThanOrEqual(2);
    expect(breadcrumbNav.textContent).not.toContain('<-');
    expect(breadcrumbNav).toHaveTextContent('Sites');
    expect(breadcrumbNav).toHaveTextContent('shop.test');

    // Workers & processes tab (10B): non-shell worker form blocks cmd.exe and accepts direct binary
    await user.click(within(detailPage).getByRole('tab', { name: /Workers & processes/i }));
    const workersTab = await screen.findByTestId('site-tab-workers');
    const exeInput = within(workersTab).getByLabelText(/Executable path/i);
    await user.clear(exeInput);
    await user.type(exeInput, 'cmd.exe');
    await user.click(within(workersTab).getByRole('button', { name: /Add worker/i }));
    expect(
      await within(workersTab).findByText(/ERR_SHELL_INVOCATION_FORBIDDEN/i),
    ).toBeInTheDocument();

    // Valid direct binary worker succeeds
    const nameInput = within(workersTab).getByLabelText(/Worker name/i);
    await user.type(nameInput, 'QA Scheduler');
    await user.clear(exeInput);
    await user.type(exeInput, 'C:\\MyEnv\\services\\php\\8.4.5\\php.exe');
    await user.click(within(workersTab).getByRole('button', { name: /Add worker/i }));
    expect(await within(workersTab).findByText('QA Scheduler')).toBeInTheDocument();

    // Env & project config tab (10B): masked .env reveal toggle
    await user.click(within(detailPage).getByRole('tab', { name: /Env & project config/i }));
    const envTab = await screen.findByTestId('site-tab-env');
    const dbPwRow = within(envTab).getByTestId('env-row-DB_PASSWORD');
    const dbPwValueInput = within(dbPwRow).getByLabelText('DB_PASSWORD value');
    expect(dbPwValueInput).toHaveValue(MASKED_ENV_SENTINEL);
    expect(dbPwValueInput).toHaveAttribute('readonly');

    const revealBtn = within(dbPwRow).getByTestId('env-reveal-btn-DB_PASSWORD');
    expect(revealBtn).toHaveAttribute('aria-pressed', 'false');
    await user.click(revealBtn);

    await waitFor(() => {
      expect(within(dbPwRow).getByLabelText('DB_PASSWORD value')).toHaveValue(
        'myenv_super_secret_pw_99',
      );
      expect(within(dbPwRow).getByTestId('env-reveal-btn-DB_PASSWORD')).toHaveAttribute(
        'aria-pressed',
        'true',
      );
    });

    // Click again to mask back
    await user.click(within(dbPwRow).getByTestId('env-reveal-btn-DB_PASSWORD'));
    await waitFor(() => {
      expect(within(dbPwRow).getByLabelText('DB_PASSWORD value')).toHaveValue(
        MASKED_ENV_SENTINEL,
      );
    });
  }, 15000);

  it('3. Startup Groups (08): disables Save when clean, blocks Delete on running Default group, and renders conflict warning on colliding ports (AC-GRP-01)', async () => {
    const user = userEvent.setup();
    render(
      <>
        <StartupGroupsPage />
        <ToastRegion />
      </>,
    );

    // Save disabled when clean
    const saveBtn = screen.getByTestId('startup-group-save-btn');
    expect(saveBtn).toBeDisabled();

    // Delete blocked/disabled on running Default Startup Group (Laravel Core)
    const deleteBtn = screen.getByTestId('startup-group-delete-btn');
    expect(deleteBtn).toBeDisabled();
    expect(deleteBtn).toHaveAttribute('aria-describedby');
    expect(
      screen.getByText(/Stop this running Default Startup Group before deleting it/i),
    ).toBeInTheDocument();

    // Clean conflict strip initially
    const conflictStrip = screen.getByTestId('startup-group-conflict-strip');
    await waitFor(() => {
      expect(conflictStrip).toHaveTextContent(/No port collisions detected/i);
    });

    // Add Apache HTTP Server (collides with Nginx on :80/:443)
    const addSelect = screen.getByTestId('startup-group-add-select');
    await user.selectOptions(addSelect, 'service_version::apache::2.4.62');
    await user.click(screen.getByTestId('startup-group-add-item-btn'));

    // Save becomes enabled (dirty) and conflict warning strip renders
    expect(saveBtn).toBeEnabled();
    await waitFor(() => {
      expect(within(conflictStrip).getByText(/Port conflict detector/i)).toBeInTheDocument();
      expect(within(conflictStrip).getByText(':80')).toBeInTheDocument();
      expect(within(conflictStrip).getByText(/Port :80 collision/i)).toBeInTheDocument();
    });
  });

  it('4. Environment (13): manages .myenv allowlist add/remove, shows PowerShell ExecutionPolicy consent command preview, and emits 8s Undo Toast on User PATH deletion (AC-CLI-02)', async () => {
    const user = userEvent.setup();
    render(
      <>
        <EnvironmentPage />
        <ToastRegion />
      </>,
    );

    await waitFor(() => {
      expect(screen.getByTestId('environment-page')).toBeInTheDocument();
    });

    // .myenv allowlist add & remove
    const allowInput = screen.getByTestId('env-allowlist-input');
    const newProjectDir = 'C:\\Users\\dev\\Sites\\qa-env-project';
    await user.type(allowInput, newProjectDir);
    await user.click(screen.getByTestId('env-allowlist-add-btn'));

    const addedItem = await screen.findByTestId(`env-allowlist-item-${newProjectDir}`);
    expect(addedItem).toBeInTheDocument();

    await user.click(
      within(addedItem).getByRole('button', {
        name: `Remove ${newProjectDir} from allowlist`,
      }),
    );
    await waitFor(() => {
      expect(
        screen.queryByTestId(`env-allowlist-item-${newProjectDir}`),
      ).not.toBeInTheDocument();
    });

    // PowerShell 5.1 ExecutionPolicy consent guard + exact command preview
    const policyGuard = screen.getByTestId('shell-policy-guard-powershell5');
    expect(policyGuard).toHaveTextContent(
      'Set-ExecutionPolicy RemoteSigned -Scope CurrentUser',
    );
    const installPs5Btn = screen.getByTestId('shell-hook-install-powershell5');
    expect(installPs5Btn).toBeDisabled();

    await user.click(screen.getByTestId('shell-policy-consent-powershell5'));
    expect(installPs5Btn).toBeEnabled();
    await user.click(installPs5Btn);

    await waitFor(() => {
      expect(screen.getByTestId('shell-hook-uninstall-powershell5')).toBeInTheDocument();
    });

    // AC-CLI-02: Deleting stale User PATH entry emits 8s Undo Toast and Undo restores it
    expect(screen.getByText('C:\\OldLaragon\\bin\\php\\php-7.4')).toBeInTheDocument();
    await user.click(screen.getByTestId('user-path-delete-4'));

    await waitFor(() => {
      expect(screen.queryByText('C:\\OldLaragon\\bin\\php\\php-7.4')).not.toBeInTheDocument();
    });

    const toastRegion = screen.getByLabelText('Notifications');
    const undoToast = within(toastRegion)
      .getAllByRole('status')
      .find((el) => el.getAttribute('data-tone') === 'undo');
    expect(undoToast).toBeDefined();
    expect(Number(undoToast?.dataset.durationMs)).toBeGreaterThanOrEqual(
      MIN_UNDO_TOAST_DURATION_MS,
    );

    // Click Undo -> deleted entry is restored cleanly
    await user.click(within(undoToast!).getByRole('button', { name: /Undo/i }));
    await waitFor(() => {
      expect(screen.getByText('C:\\OldLaragon\\bin\\php\\php-7.4')).toBeInTheDocument();
    });
  });

  it('5. Databases (12/42A/42B): renders all 6 portable engines, toggles MongoDB 1-node rs0 (AC-DB-03), verifies 42A empty/create/confirmed restore with default safety snapshot (AC-DB-01), and 42B typed-confirm delete (AC-DB-04)', async () => {
    const user = userEvent.setup();
    render(
      <>
        <DatabasesPage />
        <ToastRegion />
      </>,
    );

    await waitFor(() => {
      expect(screen.getByTestId('databases-engine-rail')).toBeInTheDocument();
    });

    // All 6 portable native engines render in rail
    for (const engine of ['mysql', 'mariadb', 'postgresql', 'sqlite', 'mongodb', 'qdrant']) {
      expect(screen.getByTestId(`db-engine-btn-${engine}`)).toBeInTheDocument();
    }

    // AC-DB-03: MongoDB 1-node rs0 toggle
    await user.click(screen.getByTestId('db-engine-btn-mongodb'));
    const rs0Switch = await screen.findByTestId('mongo-rs0-switch');
    expect(rs0Switch).toHaveAttribute('aria-checked', 'false');
    await user.click(rs0Switch);

    await waitFor(() => {
      expect(screen.getByTestId('mongo-rs0-switch')).toHaveAttribute('aria-checked', 'true');
      const dbPage = screen.getByTestId('databases-page');
      expect(
        within(dbPage).getByText('mongodb://127.0.0.1:27017/telemetry_local?replicaSet=rs0'),
      ).toBeInTheDocument();
    });

    // Switch back to MySQL for 42A & 42B tests
    await user.click(screen.getByTestId('db-engine-btn-mysql'));
    await waitFor(() => {
      expect(screen.getByTestId('db-row-billing_dev')).toBeInTheDocument();
    });

    // System DB delete button is disabled
    expect(screen.getByTestId('db-delete-btn-mysql')).toBeDisabled();

    // 42A: Open Snapshots modal on billing_dev (0 snapshots -> calm empty state -> Create -> Mandatory Restore Confirm)
    await user.click(screen.getByTestId('db-snapshots-btn-billing_dev'));
    const snapDialog = await screen.findByRole('dialog');
    expect(within(snapDialog).getByTestId('snapshots-empty-state')).toBeInTheDocument();
    expect(within(snapDialog).getByText('0 snapshots available')).toBeInTheDocument();

    // Create a snapshot
    await user.type(
      within(snapDialog).getByTestId('create-snapshot-label-input'),
      'QA pre-migration',
    );
    await user.click(within(snapDialog).getByTestId('create-snapshot-btn'));

    await waitFor(() => {
      expect(within(snapDialog).getByText('QA pre-migration')).toBeInTheDocument();
    });

    // Click Restore -> opens Mandatory Restore Confirm with default-checked Auto-create pre-restore safety snapshot
    const restoreBtn = within(snapDialog).getByRole('button', { name: 'Restore' });
    await user.click(restoreBtn);

    const confirmPanel = await within(snapDialog).findByTestId(
      'snapshot-restore-confirm-panel',
    );
    const safetyCheckbox = within(confirmPanel).getByTestId('auto-pre-restore-checkbox');
    expect(safetyCheckbox).toBeChecked();
    expect(confirmPanel).toHaveTextContent(/Auto-create pre-restore safety snapshot/i);

    await user.click(within(snapDialog).getByTestId('confirm-restore-snapshot-btn'));
    await waitFor(() => {
      expect(within(snapDialog).getByText('Pre-restore safety')).toBeInTheDocument();
    });

    // Close 42A modal
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    // 42B: Open Delete Database modal on shop_local -> disabled until exact name typed
    await user.click(screen.getByTestId('db-delete-btn-shop_local'));
    const deleteDialog = await screen.findByRole('dialog');
    const confirmDeleteBtn = within(deleteDialog).getByRole('button', {
      name: 'Delete database',
    });
    const confirmInput = within(deleteDialog).getByRole('textbox');

    expect(confirmDeleteBtn).toBeDisabled();

    await user.type(confirmInput, 'shop_loca');
    expect(confirmDeleteBtn).toBeDisabled();

    await user.clear(confirmInput);
    await user.type(confirmInput, 'SHOP_LOCAL');
    expect(confirmDeleteBtn).toBeDisabled();

    await user.clear(confirmInput);
    await user.type(confirmInput, 'shop_local');
    expect(confirmDeleteBtn).toBeEnabled();

    await user.click(confirmDeleteBtn);
    await waitFor(() => {
      expect(screen.queryByTestId('db-row-shop_local')).not.toBeInTheDocument();
    });
  });

  it('6. Modern Tray Popover (23/31): keeps Master Power switch un-nested and enforces anti fat-finger spacing (gap-4) and height (h-8 / min-h-8) on Stop all and Quit', async () => {
    const user = userEvent.setup();
    render(<TrayPopover />);

    const popover = screen.getByTestId('tray-popover');
    expect(popover).toBeInTheDocument();

    const masterSwitch = await screen.findByTestId('tray-master-switch');
    await waitFor(() => {
      expect(masterSwitch).toHaveAttribute('aria-checked', 'true');
    });

    // Master Power switch MUST NOT be nested inside another button
    expect(masterSwitch).toHaveAttribute('role', 'switch');
    expect(masterSwitch.parentElement?.closest('button')).toBeNull();

    // Anti fat-finger destructive footer: gap-4 (>= 16px) and h-8/min-h-8 (>= 32px)
    const footerActions = screen.getByTestId('tray-footer-actions');
    expect(footerActions).toHaveClass('gap-4');

    const stopAllBtn = within(footerActions).getByTestId('tray-stop-all-btn');
    const quitBtn = within(footerActions).getByTestId('tray-quit-btn');
    expect(stopAllBtn).toHaveTextContent('Stop all');
    expect(quitBtn).toHaveTextContent('Quit');
    expect(stopAllBtn).toHaveClass('h-8', 'min-h-8');
    expect(quitBtn).toHaveClass('h-8', 'min-h-8');

    // Interactive check: toggling Master Power switch stops the active stack cleanly
    await user.click(masterSwitch);
    await waitFor(() => {
      expect(screen.getByTestId('tray-master-switch')).toHaveAttribute('aria-checked', 'false');
      expect(stopAllBtn).toBeDisabled();
    });
  });
});
