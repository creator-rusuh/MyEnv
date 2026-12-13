import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import enLocale from '../../public/locales/en.json';
import idLocale from '../../public/locales/id.json';
import * as ipcBarrel from '@/lib/ipc';
import { isTauriRuntime, type MyEnvError } from '@/lib/ipc';
import {
  MASKED_ENV_SENTINEL,
  PHASE3_IPC_COMMANDS,
  dashboardGetTopology,
  dashboardReapplyAll,
  dashboardReloadAll,
  dashboardStopAll,
  dashboardSwitchGlobalPhp,
  databasesCreate,
  databasesCreateSnapshot,
  databasesDropTypedConfirm,
  databasesList,
  databasesListEngines,
  databasesListSnapshots,
  databasesOpenAdminUi,
  databasesRestoreSnapshotSafe,
  databasesToggleMongoRs0,
  environmentGetToolchains,
  environmentInspectShellHooks,
  environmentInstallShellHook,
  environmentListAllowlist,
  environmentListPathEntries,
  environmentRemoveAllowlistDir,
  environmentSaveUserPath,
  environmentTrustProjectDir,
  environmentUninstallShellHook,
  gitCommit,
  gitPullPush,
  gitStageToggle,
  gitStatus,
  gitSwitchBranch,
  resetPhase3PreviewState,
  sitesControlProcess,
  sitesCreate,
  sitesDelete,
  sitesGetVhost,
  sitesList,
  sitesListProcesses,
  sitesParkDir,
  sitesReadEnvMasked,
  sitesSaveEnvEntries,
  sitesSaveVhostTemplate,
  sitesSyncMyenvJson,
  sitesUnparkDir,
  sitesUpdate,
  sitesUpsertProcess,
  startupGroupsDelete,
  startupGroupsList,
  startupGroupsSave,
  startupGroupsSetDefault,
  startupGroupsStart,
  startupGroupsStop,
  startupGroupsValidateConflicts,
  trayGetState,
  trayQuitApp,
  traySetStyle,
  trayShowMainWindow,
  type AdminUiLaunchResult,
  type CreateSiteRequest,
  type DashboardActionResult,
  type DashboardTopologySnapshot,
  type DatabaseItem,
  type DbEngineStatus,
  type DbSnapshotRecord,
  type DevToolchainSummary,
  type DropDatabaseResult,
  type GitStatusReport,
  type MyEnvAllowlistEntry,
  type MyEnvProjectConfig,
  type ParkDirResult,
  type RestoreSnapshotResult,
  type SaveStartupGroupRequest,
  type ShellHookStatus,
  type SiteEnvDocument,
  type SiteProcessRecord,
  type SiteProjectConfigSyncResult,
  type SiteProvisionResult,
  type SiteRecord,
  type SiteVhostDocument,
  type StartupGroupConflictReport,
  type StartupGroupExecutionResult,
  type StartupGroupRecord,
  type TrayStateSnapshot,
  type UpsertSiteProcessRequest,
  type WindowsPathSnapshot,
} from '@/lib/phase3Ipc';

const mockInvoke = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
}));

function setTauriDesktopRuntime(enabled: boolean): void {
  const win = window as unknown as Record<string, unknown>;
  if (enabled) {
    win.__TAURI_INTERNALS__ = { invoke: mockInvoke };
  } else {
    delete win.__TAURI_INTERNALS__;
  }
}

function collectNestedStructure(
  obj: Record<string, unknown>,
  prefix = '',
): { leaves: Record<string, string>; branches: string[] } {
  const leaves: Record<string, string> = {};
  const branches: string[] = [];

  for (const [key, value] of Object.entries(obj)) {
    const fullKey = prefix ? `${prefix}.${key}` : key;
    if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
      branches.push(fullKey);
      const child = collectNestedStructure(value as Record<string, unknown>, fullKey);
      Object.assign(leaves, child.leaves);
      branches.push(...child.branches);
    } else if (typeof value === 'string') {
      leaves[fullKey] = value;
    } else {
      throw new Error(`Unexpected non-string/non-object locale value at key "${fullKey}"`);
    }
  }

  return { leaves, branches };
}

function extractPlaceholders(text: string): string[] {
  return Array.from(text.matchAll(/\{([a-zA-Z0-9_]+)\}/g))
    .map((m) => m[1] ?? '')
    .sort();
}

describe('Phase 3 Typed IPC Adapters, 53-Command Parity & i18n Key Parity', () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    setTauriDesktopRuntime(false);
    resetPhase3PreviewState();
  });

  afterEach(() => {
    setTauriDesktopRuntime(false);
  });

  describe('PHASE3_IPC_COMMANDS registry & barrel re-exports', () => {
    it('defines all 53 unique Phase 3 IPC command names matching Rust generate_handler![]', () => {
      const entries = Object.entries(PHASE3_IPC_COMMANDS);
      const values = Object.values(PHASE3_IPC_COMMANDS);
      const uniqueValues = new Set(values);

      expect(entries).toHaveLength(53);
      expect(uniqueValues.size).toBe(53);

      const expectedCommands = [
        // Domain A (19)
        'sites_list',
        'sites_create',
        'sites_update',
        'sites_delete',
        'sites_park_dir',
        'sites_unpark_dir',
        'sites_sync_myenv_json',
        'sites_read_env_masked',
        'sites_save_env_entries',
        'sites_list_processes',
        'sites_upsert_process',
        'sites_control_process',
        'sites_get_vhost',
        'sites_save_vhost_template',
        'git_status',
        'git_stage_toggle',
        'git_commit',
        'git_switch_branch',
        'git_pull_push',
        // Domain B (11)
        'startup_groups_list',
        'startup_groups_save',
        'startup_groups_delete',
        'startup_groups_validate_conflicts',
        'startup_groups_start',
        'startup_groups_stop',
        'startup_groups_set_default',
        'tray_get_state',
        'tray_set_style',
        'tray_show_main_window',
        'tray_quit_app',
        // Domain C (9)
        'environment_list_allowlist',
        'environment_trust_project_dir',
        'environment_remove_allowlist_dir',
        'environment_inspect_shell_hooks',
        'environment_install_shell_hook',
        'environment_uninstall_shell_hook',
        'environment_list_path_entries',
        'environment_save_user_path',
        'environment_get_toolchains',
        // Domain D (9)
        'databases_list_engines',
        'databases_list',
        'databases_create',
        'databases_drop_typed_confirm',
        'databases_list_snapshots',
        'databases_create_snapshot',
        'databases_restore_snapshot_safe',
        'databases_toggle_mongo_rs0',
        'databases_open_admin_ui',
        // Domain E (5)
        'dashboard_get_topology',
        'dashboard_switch_global_php',
        'dashboard_reapply_all',
        'dashboard_reload_all',
        'dashboard_stop_all',
      ];

      expect([...values].sort()).toEqual([...expectedCommands].sort());
    });

    it('re-exports Phase 3 registry and wrappers from src/lib/ipc.ts barrel', () => {
      expect(ipcBarrel.PHASE3_IPC_COMMANDS).toBe(PHASE3_IPC_COMMANDS);
      expect(ipcBarrel.MASKED_ENV_SENTINEL).toBe(MASKED_ENV_SENTINEL);
      expect(ipcBarrel.resetPhase3PreviewState).toBe(resetPhase3PreviewState);
      expect(ipcBarrel.sitesList).toBe(sitesList);
      expect(ipcBarrel.startupGroupsList).toBe(startupGroupsList);
      expect(ipcBarrel.trayGetState).toBe(trayGetState);
      expect(ipcBarrel.environmentListAllowlist).toBe(environmentListAllowlist);
      expect(ipcBarrel.databasesListEngines).toBe(databasesListEngines);
      expect(ipcBarrel.dashboardGetTopology).toBe(dashboardGetTopology);
    });
  });

  describe('i18n locale key-tree parity (public/locales/en.json vs public/locales/id.json)', () => {
    it('enforces identical nested branch + leaf key trees, non-empty strings, and matching interpolation tokens', () => {
      const enTree = collectNestedStructure(enLocale as Record<string, unknown>);
      const idTree = collectNestedStructure(idLocale as Record<string, unknown>);

      const enBranches = [...enTree.branches].sort();
      const idBranches = [...idTree.branches].sort();
      expect(enBranches).toEqual(idBranches);

      const enKeys = Object.keys(enTree.leaves).sort();
      const idKeys = Object.keys(idTree.leaves).sort();

      const missingInId = enKeys.filter((k) => !(k in idTree.leaves));
      const missingInEn = idKeys.filter((k) => !(k in enTree.leaves));

      expect(missingInId).toEqual([]);
      expect(missingInEn).toEqual([]);
      expect(enKeys).toEqual(idKeys);
      expect(enKeys.length).toBeGreaterThan(250);

      for (const key of enKeys) {
        const enVal = enTree.leaves[key] ?? '';
        const idVal = idTree.leaves[key] ?? '';
        expect(enVal.trim().length, `en.json empty value at "${key}"`).toBeGreaterThan(0);
        expect(idVal.trim().length, `id.json empty value at "${key}"`).toBeGreaterThan(0);
        expect(
          extractPlaceholders(idVal),
          `Interpolation placeholder mismatch at "${key}"`,
        ).toEqual(extractPlaceholders(enVal));
      }
    });
  });

  describe('Domain A — Sites, Folder Park, myenv.json, .env Masking, Non-Shell Workers & Git (Preview)', () => {
    it('supports Sites CRUD, validation errors, and optional database provisioning', async () => {
      expect(isTauriRuntime()).toBe(false);

      const initial = await sitesList();
      expect(initial.ok).toBe(true);
      if (!initial.ok) return;
      const initialCount = initial.data.length;
      expect(initialCount).toBeGreaterThanOrEqual(6);

      // Invalid domain rejected
      const badDomain = await sitesCreate({
        domain: 'invalid domain',
        rootPath: 'C:\\Users\\dev\\Sites\\bad',
        framework: 'laravel',
        siteType: 'php',
        sslEnabled: true,
      });
      expect(badDomain.ok).toBe(false);
      if (!badDomain.ok) {
        expect(badDomain.error.code).toBe('ERR_VHOST_INVALID');
      }

      // Valid creation with PostgreSQL database + space warning
      const created = await sitesCreate({
        domain: 'toko.test',
        rootPath: 'C:\\Users\\dev\\My Projects\\toko',
        framework: 'laravel',
        siteType: 'php',
        phpVersion: '8.4.5',
        sslEnabled: true,
        dbEngine: 'postgresql',
        createDatabaseName: 'toko_local',
      });
      expect(created.ok).toBe(true);
      if (!created.ok) return;

      expect(created.data.site.domain).toBe('toko.test');
      expect(created.data.certIssued).toBe(true);
      expect(created.data.warnings.some((w) => /spaces/i.test(w))).toBe(true);

      const pgList = await databasesList('postgresql');
      expect(pgList.ok).toBe(true);
      if (pgList.ok) {
        expect(pgList.data.some((d) => d.name === 'toko_local')).toBe(true);
      }

      // Duplicate domain rejected
      const dup = await sitesCreate({
        domain: 'toko.test',
        rootPath: 'C:\\Users\\dev\\Sites\\toko-dup',
        framework: 'laravel',
        siteType: 'php',
        sslEnabled: true,
      });
      expect(dup.ok).toBe(false);

      // Update site
      const updated = await sitesUpdate({
        id: created.data.site.id,
        isFavorite: true,
        phpVersion: '8.3.16',
      });
      expect(updated.ok).toBe(true);
      if (updated.ok) {
        expect(updated.data.site.isFavorite).toBe(true);
        expect(updated.data.site.phpVersion).toBe('8.3.16');
      }

      // Delete site
      const deleted = await sitesDelete(created.data.site.id);
      expect(deleted).toEqual({ ok: true, data: true });

      const afterDelete = await sitesList();
      expect(afterDelete.ok).toBe(true);
      if (afterDelete.ok) {
        expect(afterDelete.data).toHaveLength(initialCount);
      }
    });

    it('Folder Park registers subfolders once without duplicating on re-park and cleanly unparks (AC-SITE-02)', async () => {
      const firstPark = await sitesParkDir('C:\\Users\\dev\\Clients');
      expect(firstPark.ok).toBe(true);
      if (!firstPark.ok) return;
      expect(firstPark.data.addedSites).toHaveLength(2);
      expect(firstPark.data.skippedExistingDomains).toEqual([]);

      const countAfterFirst = await sitesList();
      expect(countAfterFirst.ok).toBe(true);
      if (!countAfterFirst.ok) return;

      // Re-parking same folder must NOT create duplicates
      const secondPark = await sitesParkDir('C:\\Users\\dev\\Clients');
      expect(secondPark.ok).toBe(true);
      if (!secondPark.ok) return;
      expect(secondPark.data.addedSites).toHaveLength(0);
      expect(secondPark.data.skippedExistingDomains).toHaveLength(2);

      const countAfterSecond = await sitesList();
      expect(countAfterSecond.ok).toBe(true);
      if (countAfterSecond.ok) {
        expect(countAfterSecond.data).toHaveLength(countAfterFirst.data.length);
      }

      const unparked = await sitesUnparkDir('C:\\Users\\dev\\Clients');
      expect(unparked).toEqual({ ok: true, data: 2 });
    });

    it('syncs myenv.json while preserving personal myenv.local.json overrides (AC-SITE-03)', async () => {
      const initial = await sitesSyncMyenvJson('site-shop', null);
      expect(initial.ok).toBe(true);
      if (!initial.ok) return;
      expect(initial.data.hasLocalOverride).toBe(true);
      expect(initial.data.localOverriddenKeys).toContain('php.ini.memory_limit');
      expect(initial.data.effectiveConfig.php?.ini.memory_limit).toBe('1G');

      const nextTeam: MyEnvProjectConfig = {
        schemaVersion: 1,
        php: {
          version: '8.3.16',
          extensions: ['intl', 'pdo_mysql'],
          ini: { memory_limit: '256M', upload_max_filesize: '32M' },
        },
        node: { version: '22.14.0', packageManager: 'bun' },
        services: ['nginx', 'mysql', 'redis'],
        scripts: { dev: 'vite', test: 'php artisan test' },
      };

      const synced = await sitesSyncMyenvJson('site-shop', nextTeam);
      expect(synced.ok).toBe(true);
      if (!synced.ok) return;

      expect(synced.data.teamConfig.php?.ini.memory_limit).toBe('256M');
      expect(synced.data.hasLocalOverride).toBe(true);
      // Personal override (1G + xdebug) remains intact in effectiveConfig
      expect(synced.data.effectiveConfig.php?.ini.memory_limit).toBe('1G');
      expect(synced.data.effectiveConfig.php?.extensions).toContain('xdebug');
    });

    it('masks .env secrets by default and preserves existing plaintext when keepExistingIfMasked=true', async () => {
      const masked = await sitesReadEnvMasked('site-shop');
      expect(masked.ok).toBe(true);
      if (!masked.ok) return;

      const dbPw = masked.data.entries.find((e) => e.key === 'DB_PASSWORD');
      expect(dbPw?.isSecret).toBe(true);
      expect(dbPw?.isMasked).toBe(true);
      expect(dbPw?.displayValue).toBe(MASKED_ENV_SENTINEL);

      // Reveal specifically DB_PASSWORD
      const revealedBefore = await sitesReadEnvMasked('site-shop', ['DB_PASSWORD']);
      expect(revealedBefore.ok).toBe(true);
      if (!revealedBefore.ok) return;
      const originalSecret = revealedBefore.data.entries.find(
        (e) => e.key === 'DB_PASSWORD',
      )?.displayValue;
      expect(originalSecret).toBe('myenv_super_secret_pw_99');

      // Save entries passing masked sentinel with keepExistingIfMasked: true
      const saved = await sitesSaveEnvEntries('site-shop', [
        { key: 'APP_NAME', value: 'MyEnvShopV2', keepExistingIfMasked: false },
        { key: 'APP_DEBUG', value: 'false', keepExistingIfMasked: false },
        {
          key: 'DB_PASSWORD',
          value: MASKED_ENV_SENTINEL,
          keepExistingIfMasked: true,
        },
      ]);
      expect(saved.ok).toBe(true);
      if (!saved.ok) return;
      expect(saved.data.appDebugEnabled).toBe(false);

      // Re-reveal DB_PASSWORD -> MUST still be original plaintext, NEVER '••••••••'
      const revealedAfter = await sitesReadEnvMasked('site-shop', ['DB_PASSWORD']);
      expect(revealedAfter.ok).toBe(true);
      if (!revealedAfter.ok) return;
      const secretAfterSave = revealedAfter.data.entries.find(
        (e) => e.key === 'DB_PASSWORD',
      )?.displayValue;
      expect(secretAfterSave).toBe('myenv_super_secret_pw_99');
      expect(secretAfterSave).not.toBe(MASKED_ENV_SENTINEL);
    });

    it('enforces non-shell worker execution (blocking cmd/pwsh/bash) and controls worker lifecycle', async () => {
      for (const forbidden of [
        'cmd.exe',
        'C:\\Windows\\System32\\cmd.exe',
        'powershell.exe',
        'pwsh.exe',
        'bash',
      ]) {
        const blocked = await sitesUpsertProcess({
          siteId: 'site-shop',
          kind: 'queue_worker',
          name: 'Blocked shell',
          executable: forbidden,
          args: ['/c', 'echo hi'],
          autoStart: false,
          restartPolicy: 'never',
        });
        expect(blocked.ok).toBe(false);
        if (!blocked.ok) {
          expect(blocked.error.code).toBe('ERR_SHELL_INVOCATION_FORBIDDEN');
        }
      }

      const added = await sitesUpsertProcess({
        siteId: 'site-shop',
        kind: 'custom_script',
        name: 'Horizon supervisor',
        executable: 'C:\\MyEnv\\services\\php\\8.4.5\\php.exe',
        args: ['artisan', 'horizon'],
        autoStart: true,
        restartPolicy: 'on_failure',
      });
      expect(added.ok).toBe(true);
      if (!added.ok) return;
      expect(added.data.status).toBe('stopped');

      const started = await sitesControlProcess('site-shop', added.data.id, 'start');
      expect(started.ok).toBe(true);
      if (started.ok) {
        expect(started.data.status).toBe('running');
        expect(started.data.pid).toBeTypeOf('number');
      }

      const stopped = await sitesControlProcess('site-shop', added.data.id, 'stop');
      expect(stopped.ok).toBe(true);
      if (stopped.ok) {
        expect(stopped.data.status).toBe('stopped');
        expect(stopped.data.pid).toBeNull();
      }

      const deleted = await sitesControlProcess('site-shop', added.data.id, 'delete');
      expect(deleted.ok).toBe(true);
      const list = await sitesListProcesses('site-shop');
      expect(list.ok).toBe(true);
      if (list.ok) {
        expect(list.data.some((p) => p.id === added.data.id)).toBe(false);
      }
    });

    it('handles VHost validation/saving and per-site Git status, stage, commit, branch, pull/push', async () => {
      const vhost = await sitesGetVhost('site-shop', 'nginx');
      expect(vhost.ok).toBe(true);
      if (vhost.ok) {
        expect(vhost.data.syntaxValid).toBe(true);
      }

      const invalidVhost = await sitesSaveVhostTemplate(
        'site-shop',
        'nginx',
        'server {\n  listen 80;\n', // unclosed brace
        'custom',
        false,
      );
      expect(invalidVhost.ok).toBe(false);
      if (!invalidVhost.ok) {
        expect(invalidVhost.error.code).toBe('ERR_VHOST_INVALID');
      }

      const status = await gitStatus('site-shop');
      expect(status.ok).toBe(true);
      if (!status.ok) return;
      expect(status.data.branch).toBe('main');
      expect(status.data.files.length).toBeGreaterThan(0);

      const staged = await gitStageToggle(
        'site-shop',
        'app/Http/Controllers/CheckoutController.php',
        true,
      );
      expect(staged.ok).toBe(true);
      if (staged.ok) {
        expect(
          staged.data.files.find((f) => f.path.includes('CheckoutController.php'))?.staged,
        ).toBe(true);
      }

      const committed = await gitCommit('site-shop', 'feat(qa): test commit');
      expect(committed.ok).toBe(true);
      if (committed.ok) {
        expect(committed.data.lastCommitSummary).toBe('feat(qa): test commit');
        expect(committed.data.ahead).toBeGreaterThanOrEqual(2);
      }

      const switched = await gitSwitchBranch('site-shop', 'feat/qa-verify', true);
      expect(switched.ok).toBe(true);
      if (switched.ok) {
        expect(switched.data.branch).toBe('feat/qa-verify');
        expect(switched.data.branches).toContain('feat/qa-verify');
      }

      const pushed = await gitPullPush('site-shop', 'push');
      expect(pushed.ok).toBe(true);
      if (pushed.ok) {
        expect(pushed.data.ahead).toBe(0);
      }
    });
  });

  describe('Domain B — Startup Groups, Port Conflicts, Delete Guard & Hybrid Tray (Preview)', () => {
    it('detects GlobalPortRegistry port collisions and enforces running-default delete guard', async () => {
      const groups = await startupGroupsList();
      expect(groups.ok).toBe(true);
      if (!groups.ok) return;
      const defaultGroup = groups.data.find((g) => g.isDefault);
      expect(defaultGroup).toBeDefined();
      expect(defaultGroup?.runningCount).toBeGreaterThan(0);

      // Parallel MySQL :3306 + MariaDB :3307 has ZERO conflicts
      const cleanCheck = await startupGroupsValidateConflicts([
        { itemType: 'service_version', targetId: 'mysql', versionTag: '8.4.3' },
        { itemType: 'service_version', targetId: 'mariadb', versionTag: '11.4.4' },
      ]);
      expect(cleanCheck.ok).toBe(true);
      if (cleanCheck.ok) {
        expect(cleanCheck.data.hasConflicts).toBe(false);
      }

      // Nginx + Apache collide on :80/:443
      const conflictCheck = await startupGroupsValidateConflicts([
        { itemType: 'service_version', targetId: 'nginx', versionTag: '1.27.4' },
        { itemType: 'service_version', targetId: 'apache', versionTag: '2.4.62' },
      ]);
      expect(conflictCheck.ok).toBe(true);
      if (conflictCheck.ok) {
        expect(conflictCheck.data.hasConflicts).toBe(true);
        expect(conflictCheck.data.conflicts.some((c) => c.port === 80)).toBe(true);
      }

      // Running Default Startup Group delete guard rejects without forceStopIfRunning
      const blockedDelete = await startupGroupsDelete(defaultGroup!.id, false);
      expect(blockedDelete.ok).toBe(false);

      // Save new custom group, start, stop, set default
      const saved = await startupGroupsSave({
        name: 'QA Microstack',
        description: 'PostgreSQL + Redis profile',
        color: '#7C3AED',
        isDefault: false,
        failurePolicy: 'stop',
        items: [
          { itemType: 'service_version', targetId: 'postgresql', versionTag: '17.2' },
          { itemType: 'service_version', targetId: 'redis', versionTag: '7.4.2' },
        ],
      });
      expect(saved.ok).toBe(true);
      if (!saved.ok) return;

      const startRes = await startupGroupsStart(saved.data.id);
      expect(startRes.ok).toBe(true);
      if (startRes.ok) {
        expect(startRes.data.allSucceeded).toBe(true);
        expect(startRes.data.steps).toHaveLength(2);
      }

      const stopRes = await startupGroupsStop(saved.data.id);
      expect(stopRes.ok).toBe(true);
      if (stopRes.ok) {
        expect(stopRes.data.action).toBe('stop');
        expect(stopRes.data.allSucceeded).toBe(true);
      }

      // Force delete running default group succeeds cleanly
      const forcedDelete = await startupGroupsDelete(defaultGroup!.id, true);
      expect(forcedDelete).toEqual({ ok: true, data: true });

      const promoted = await startupGroupsSetDefault(saved.data.id);
      expect(promoted.ok).toBe(true);
      if (promoted.ok) {
        expect(promoted.data.isDefault).toBe(true);
      }
    });

    it('switches Hybrid System Tray style between classic and modern_popover', async () => {
      const initial = await trayGetState();
      expect(initial.ok).toBe(true);
      if (!initial.ok) return;
      expect(initial.data.style).toBe('classic');

      const modern = await traySetStyle('modern_popover');
      expect(modern.ok).toBe(true);
      if (modern.ok) {
        expect(modern.data.style).toBe('modern_popover');
      }

      const classicAgain = await traySetStyle('classic');
      expect(classicAgain.ok).toBe(true);
      if (classicAgain.ok) {
        expect(classicAgain.data.style).toBe('classic');
      }
    });
  });

  describe('Domain C — Environment (.myenv Allowlist, ExecutionPolicy Consent & User PATH)', () => {
    it('manages .myenv allowlist, enforces PowerShell ExecutionPolicy consent, and snapshots User PATH', async () => {
      const allowlist = await environmentListAllowlist();
      expect(allowlist.ok).toBe(true);
      if (!allowlist.ok) return;
      const beforeLen = allowlist.data.length;

      const trusted = await environmentTrustProjectDir('C:\\Users\\dev\\Sites\\trusted-qa');
      expect(trusted.ok).toBe(true);
      const afterAdd = await environmentListAllowlist();
      expect(afterAdd.ok).toBe(true);
      if (afterAdd.ok) {
        expect(afterAdd.data).toHaveLength(beforeLen + 1);
      }

      const removed = await environmentRemoveAllowlistDir('C:\\Users\\dev\\Sites\\trusted-qa');
      expect(removed).toEqual({ ok: true, data: true });

      // PowerShell 5.1 requires explicit ExecutionPolicy consent before hook install
      const hooks = await environmentInspectShellHooks();
      expect(hooks.ok).toBe(true);
      if (!hooks.ok) return;
      const ps5 = hooks.data.find((h) => h.shell === 'powershell5');
      expect(ps5?.requiresPolicyConsent).toBe(true);
      expect(ps5?.policyPreviewCommand).toBe('Set-ExecutionPolicy RemoteSigned -Scope CurrentUser');

      const denied = await environmentInstallShellHook('powershell5', false);
      expect(denied.ok).toBe(false);

      const installed = await environmentInstallShellHook('powershell5', true);
      expect(installed.ok).toBe(true);
      if (installed.ok) {
        expect(installed.data.installed).toBe(true);
        expect(installed.data.requiresPolicyConsent).toBe(false);
        expect(installed.data.executionPolicy).toBe('RemoteSigned');
      }

      const uninstalled = await environmentUninstallShellHook('powershell5');
      expect(uninstalled.ok).toBe(true);
      if (uninstalled.ok) {
        expect(uninstalled.data.installed).toBe(false);
      }

      // User PATH stale/duplicate counts + previousUserPathRaw snapshot
      const pathBefore = await environmentListPathEntries();
      expect(pathBefore.ok).toBe(true);
      if (!pathBefore.ok) return;
      expect(pathBefore.data.staleCount).toBeGreaterThanOrEqual(1);
      expect(pathBefore.data.duplicateCount).toBeGreaterThanOrEqual(1);

      const cleanedEntries = pathBefore.data.userEntries
        .filter((e) => e.existsOnDisk && !e.isDuplicate)
        .map((e) => e.rawPath);
      const pathAfter = await environmentSaveUserPath(cleanedEntries);
      expect(pathAfter.ok).toBe(true);
      if (!pathAfter.ok) return;
      expect(pathAfter.data.staleCount).toBe(0);
      expect(pathAfter.data.duplicateCount).toBe(0);
      expect(pathAfter.data.previousUserPathRaw).toContain('C:\\OldLaragon\\bin\\php\\php-7.4');

      const toolchains = await environmentGetToolchains();
      expect(toolchains.ok).toBe(true);
      if (toolchains.ok) {
        expect(toolchains.data).toHaveLength(4);
      }
    });
  });

  describe('Domain D — 6 Portable Native Databases, 42A Safety Snapshot, 42B Typed Confirm & Launcher', () => {
    it('exposes exact 6 portable engines, toggles MongoDB 1-node rs0, creates 42A pre-restore safety snapshot, enforces 42B typed confirm, and launches Hybrid Admin UIs', async () => {
      const enginesRes = await databasesListEngines();
      expect(enginesRes.ok).toBe(true);
      if (!enginesRes.ok) return;
      expect(enginesRes.data).toHaveLength(6);

      const byId = new Map(enginesRes.data.map((e) => [e.engine, e]));
      expect(byId.get('mysql')?.port).toBe(3306);
      expect(byId.get('mariadb')?.port).toBe(3307);
      expect(byId.get('postgresql')?.port).toBe(5432);
      expect(byId.get('sqlite')?.port).toBeNull();
      expect(byId.get('mongodb')?.port).toBe(27017);
      expect(byId.get('qdrant')?.port).toBe(6333);
      expect(byId.get('qdrant')?.secondaryPort).toBe(6334);

      // MongoDB 1-node rs0 toggle
      const rs0On = await databasesToggleMongoRs0(true);
      expect(rs0On.ok).toBe(true);
      if (rs0On.ok) {
        expect(rs0On.data.mongoReplicaSetRs0).toBe(true);
        expect(rs0On.data.dsnExample).toContain('?replicaSet=rs0');
      }

      // 42A: Restore with autoPreRestoreSafety=true creates auto-pre-restore-*.sql.gz with isPreRestoreSafety=true
      const restored = await databasesRestoreSnapshotSafe('snap-shop-01', true);
      expect(restored.ok).toBe(true);
      if (!restored.ok) return;
      expect(restored.data.safetySnapshot).not.toBeNull();
      expect(restored.data.safetySnapshot?.isPreRestoreSafety).toBe(true);
      expect(restored.data.safetySnapshot?.filePath).toMatch(/auto-pre-restore-.*\.sql\.gz$/);

      // 42B: Mismatch and system DBs are strictly rejected
      const mismatchDrop = await databasesDropTypedConfirm('mysql', 'shop_local', 'SHOP_LOCAL');
      expect(mismatchDrop.ok).toBe(false);

      const systemDrop = await databasesDropTypedConfirm('mysql', 'mysql', 'mysql');
      expect(systemDrop.ok).toBe(false);

      // Exact match drops live DB while preserving ALL snapshots in backups/
      const snapsBeforeDrop = await databasesListSnapshots('mysql', 'shop_local');
      expect(snapsBeforeDrop.ok).toBe(true);
      if (!snapsBeforeDrop.ok) return;
      expect(snapsBeforeDrop.data.length).toBeGreaterThanOrEqual(3);

      const exactDrop = await databasesDropTypedConfirm('mysql', 'shop_local', 'shop_local');
      expect(exactDrop.ok).toBe(true);
      if (!exactDrop.ok) return;
      expect(exactDrop.data.dropped).toBe(true);
      expect(exactDrop.data.preservedSnapshotsCount).toBe(snapsBeforeDrop.data.length);
      expect(exactDrop.data.backupsDir).toContain('backups\\mysql');

      const snapsAfterDrop = await databasesListSnapshots('mysql', 'shop_local');
      expect(snapsAfterDrop.ok).toBe(true);
      if (snapsAfterDrop.ok) {
        expect(snapsAfterDrop.data).toHaveLength(snapsBeforeDrop.data.length);
      }

      // Hybrid Smart Admin Launcher
      const dbgate = await databasesOpenAdminUi('mysql', 'dbgate', 'billing_dev');
      expect(dbgate.ok).toBe(true);
      if (dbgate.ok) expect(dbgate.data.launched).toBe(true);

      const adminer = await databasesOpenAdminUi('postgresql', 'adminer', 'analytics_dev');
      expect(adminer.ok).toBe(true);
      if (adminer.ok) expect(adminer.data.targetUrlOrDsn).toContain('driver=postgresql');

      const qdrantDash = await databasesOpenAdminUi('qdrant', 'qdrant_dashboard', null);
      expect(qdrantDash.ok).toBe(true);
      if (qdrantDash.ok) {
        expect(qdrantDash.data.targetUrlOrDsn).toBe('http://127.0.0.1:6333/dashboard');
      }

      const dsn = await databasesOpenAdminUi('mariadb', 'copy_dsn', 'portal_wp');
      expect(dsn.ok).toBe(true);
      if (dsn.ok) expect(dsn.data.targetUrlOrDsn).toContain(':3307');
    });
  });

  describe('Domain E — Dashboard Global PHP Switch & Stack Controls (Preview)', () => {
    it('switches Global PHP, updates PHP FastCGI/Xdebug ports + topology, and executes reapply/reload/stop_all', async () => {
      const before = await dashboardGetTopology();
      expect(before.ok).toBe(true);
      if (!before.ok) return;
      expect(before.data.globalPhpVersion).toBe('8.4.5');
      expect(before.data.phpFastcgiPort).toBe(9500);

      const switched = await dashboardSwitchGlobalPhp('8.3.16');
      expect(switched.ok).toBe(true);
      if (!switched.ok) return;
      expect(switched.data.action).toBe('switch_global_php');
      expect(switched.data.topology.globalPhpVersion).toBe('8.3.16');
      expect(switched.data.topology.phpFastcgiPort).toBe(9510);
      expect(switched.data.topology.phpXdebugPort).toBe(9610);

      // Uninstalled PHP version fails cleanly
      const invalidPhp = await dashboardSwitchGlobalPhp('7.4.33');
      expect(invalidPhp.ok).toBe(false);

      const reapply = await dashboardReapplyAll();
      expect(reapply.ok).toBe(true);
      if (reapply.ok) expect(reapply.data.action).toBe('reapply_all');

      const reload = await dashboardReloadAll();
      expect(reload.ok).toBe(true);
      if (reload.ok) expect(reload.data.action).toBe('reload_all');

      const stopAll = await dashboardStopAll();
      expect(stopAll.ok).toBe(true);
      if (stopAll.ok) {
        expect(stopAll.data.action).toBe('stop_all');
        expect(stopAll.data.topology.runningServicesCount).toBe(0);
      }
    });
  });

  describe('Mocked Tauri Desktop Runtime — Full 53-Command Invocation Parity', () => {
    beforeEach(() => {
      setTauriDesktopRuntime(true);
    });

    it('invokes all 53 Phase 3 commands with exact Rust command names and camelCase argument keys', async () => {
      expect(isTauriRuntime()).toBe(true);

      const mockSite = { id: 's1', domain: 'shop.test' } as SiteRecord;
      const mockProv = { site: mockSite } as SiteProvisionResult;
      const mockPark = {
        directory: 'C:\\Sites',
        discoveredCount: 0,
        addedSites: [],
        skippedExistingDomains: [],
      } as ParkDirResult;
      const mockSync = { siteId: 's1' } as SiteProjectConfigSyncResult;
      const mockEnv = { siteId: 's1', entries: [] } as unknown as SiteEnvDocument;
      const mockProc = { id: 'p1', siteId: 's1' } as SiteProcessRecord;
      const mockVhost = { siteId: 's1', engine: 'nginx' } as SiteVhostDocument;
      const mockGit = { siteId: 's1', branch: 'main' } as GitStatusReport;
      const mockGroup = { id: 'g1', name: 'Core' } as StartupGroupRecord;
      const mockConflict = { hasConflicts: false, conflicts: [] } as StartupGroupConflictReport;
      const mockExec = { groupId: 'g1', action: 'start' } as StartupGroupExecutionResult;
      const mockTray = { style: 'classic' } as TrayStateSnapshot;
      const mockAllow = { path: 'C:\\Sites\\shop' } as MyEnvAllowlistEntry;
      const mockHook = { shell: 'powershell5' } as ShellHookStatus;
      const mockPath = { userEntries: [], systemEntries: [] } as unknown as WindowsPathSnapshot;
      const mockTools = [] as DevToolchainSummary[];
      const mockEngine = { engine: 'mongodb' } as DbEngineStatus;
      const mockDb = { engine: 'mysql', name: 'app' } as DatabaseItem;
      const mockDrop = {
        engine: 'mysql',
        databaseName: 'app',
        dropped: true,
      } as DropDatabaseResult;
      const mockSnap = { id: 'snap-1' } as DbSnapshotRecord;
      const mockRestore = { restoredSnapshotId: 'snap-1' } as RestoreSnapshotResult;
      const mockAdmin = { tool: 'dbgate', launched: true } as AdminUiLaunchResult;
      const mockTopo = { globalPhpVersion: '8.4.5' } as DashboardTopologySnapshot;
      const mockDashAct = { action: 'reapply_all', topology: mockTopo } as DashboardActionResult;

      const createReq: CreateSiteRequest = {
        domain: 'shop.test',
        rootPath: 'C:\\Sites\\shop',
        framework: 'laravel',
        siteType: 'php',
        sslEnabled: true,
      };
      const procReq: UpsertSiteProcessRequest = {
        siteId: 's1',
        kind: 'queue_worker',
        name: 'Queue',
        executable: 'php.exe',
        args: ['artisan', 'queue:work'],
        autoStart: true,
        restartPolicy: 'on_failure',
      };
      const saveGroupReq: SaveStartupGroupRequest = {
        name: 'Core',
        description: '',
        color: '#0284C7',
        isDefault: true,
        failurePolicy: 'stop',
        items: [],
      };

      const invocations: Array<{
        run: () => Promise<unknown>;
        cmd: string;
        args: Record<string, unknown> | undefined;
        result: unknown;
      }> = [
        // Domain A (19)
        { run: () => sitesList(), cmd: 'sites_list', args: undefined, result: [mockSite] },
        {
          run: () => sitesCreate(createReq),
          cmd: 'sites_create',
          args: { request: createReq },
          result: mockProv,
        },
        {
          run: () => sitesUpdate({ id: 's1', isFavorite: true }),
          cmd: 'sites_update',
          args: { request: { id: 's1', isFavorite: true } },
          result: mockProv,
        },
        { run: () => sitesDelete('s1'), cmd: 'sites_delete', args: { siteId: 's1' }, result: true },
        {
          run: () => sitesParkDir('C:\\Sites'),
          cmd: 'sites_park_dir',
          args: { directory: 'C:\\Sites' },
          result: mockPark,
        },
        {
          run: () => sitesUnparkDir('C:\\Sites'),
          cmd: 'sites_unpark_dir',
          args: { directory: 'C:\\Sites' },
          result: 1,
        },
        {
          run: () => sitesSyncMyenvJson('s1', null),
          cmd: 'sites_sync_myenv_json',
          args: { siteId: 's1', teamConfig: null },
          result: mockSync,
        },
        {
          run: () => sitesReadEnvMasked('s1', ['DB_PASSWORD']),
          cmd: 'sites_read_env_masked',
          args: { siteId: 's1', revealKeys: ['DB_PASSWORD'] },
          result: mockEnv,
        },
        {
          run: () => sitesSaveEnvEntries('s1', []),
          cmd: 'sites_save_env_entries',
          args: { siteId: 's1', entries: [] },
          result: mockEnv,
        },
        {
          run: () => sitesListProcesses('s1'),
          cmd: 'sites_list_processes',
          args: { siteId: 's1' },
          result: [mockProc],
        },
        {
          run: () => sitesUpsertProcess(procReq),
          cmd: 'sites_upsert_process',
          args: { request: procReq },
          result: mockProc,
        },
        {
          run: () => sitesControlProcess('s1', 'p1', 'start'),
          cmd: 'sites_control_process',
          args: { siteId: 's1', processId: 'p1', action: 'start' },
          result: mockProc,
        },
        {
          run: () => sitesGetVhost('s1', 'nginx'),
          cmd: 'sites_get_vhost',
          args: { siteId: 's1', engine: 'nginx' },
          result: mockVhost,
        },
        {
          run: () => sitesSaveVhostTemplate('s1', 'nginx', 'server {}', 'laravel', true),
          cmd: 'sites_save_vhost_template',
          args: {
            siteId: 's1',
            engine: 'nginx',
            content: 'server {}',
            preset: 'laravel',
            ipv6Enabled: true,
          },
          result: mockVhost,
        },
        { run: () => gitStatus('s1'), cmd: 'git_status', args: { siteId: 's1' }, result: mockGit },
        {
          run: () => gitStageToggle('s1', 'a.php', true),
          cmd: 'git_stage_toggle',
          args: { siteId: 's1', filePath: 'a.php', stage: true },
          result: mockGit,
        },
        {
          run: () => gitCommit('s1', 'init'),
          cmd: 'git_commit',
          args: { siteId: 's1', message: 'init' },
          result: mockGit,
        },
        {
          run: () => gitSwitchBranch('s1', 'dev', true),
          cmd: 'git_switch_branch',
          args: { siteId: 's1', branch: 'dev', create: true },
          result: mockGit,
        },
        {
          run: () => gitPullPush('s1', 'fetch'),
          cmd: 'git_pull_push',
          args: { siteId: 's1', action: 'fetch' },
          result: mockGit,
        },
        // Domain B (11)
        {
          run: () => startupGroupsList(),
          cmd: 'startup_groups_list',
          args: undefined,
          result: [mockGroup],
        },
        {
          run: () => startupGroupsSave(saveGroupReq),
          cmd: 'startup_groups_save',
          args: { request: saveGroupReq },
          result: mockGroup,
        },
        {
          run: () => startupGroupsDelete('g1', false),
          cmd: 'startup_groups_delete',
          args: { groupId: 'g1', forceStopIfRunning: false },
          result: true,
        },
        {
          run: () => startupGroupsValidateConflicts([]),
          cmd: 'startup_groups_validate_conflicts',
          args: { items: [] },
          result: mockConflict,
        },
        {
          run: () => startupGroupsStart('g1'),
          cmd: 'startup_groups_start',
          args: { groupId: 'g1' },
          result: mockExec,
        },
        {
          run: () => startupGroupsStop('g1'),
          cmd: 'startup_groups_stop',
          args: { groupId: 'g1' },
          result: mockExec,
        },
        {
          run: () => startupGroupsSetDefault('g1'),
          cmd: 'startup_groups_set_default',
          args: { groupId: 'g1' },
          result: mockGroup,
        },
        { run: () => trayGetState(), cmd: 'tray_get_state', args: undefined, result: mockTray },
        {
          run: () => traySetStyle('modern_popover'),
          cmd: 'tray_set_style',
          args: { style: 'modern_popover' },
          result: mockTray,
        },
        {
          run: () => trayShowMainWindow(),
          cmd: 'tray_show_main_window',
          args: undefined,
          result: undefined,
        },
        { run: () => trayQuitApp(), cmd: 'tray_quit_app', args: undefined, result: undefined },
        // Domain C (9)
        {
          run: () => environmentListAllowlist(),
          cmd: 'environment_list_allowlist',
          args: undefined,
          result: [mockAllow],
        },
        {
          run: () => environmentTrustProjectDir('C:\\Sites\\shop'),
          cmd: 'environment_trust_project_dir',
          args: { directory: 'C:\\Sites\\shop' },
          result: mockAllow,
        },
        {
          run: () => environmentRemoveAllowlistDir('C:\\Sites\\shop'),
          cmd: 'environment_remove_allowlist_dir',
          args: { directory: 'C:\\Sites\\shop' },
          result: true,
        },
        {
          run: () => environmentInspectShellHooks(),
          cmd: 'environment_inspect_shell_hooks',
          args: undefined,
          result: [mockHook],
        },
        {
          run: () => environmentInstallShellHook('powershell5', true),
          cmd: 'environment_install_shell_hook',
          args: { shell: 'powershell5', approveExecutionPolicy: true },
          result: mockHook,
        },
        {
          run: () => environmentUninstallShellHook('powershell5'),
          cmd: 'environment_uninstall_shell_hook',
          args: { shell: 'powershell5' },
          result: mockHook,
        },
        {
          run: () => environmentListPathEntries(),
          cmd: 'environment_list_path_entries',
          args: undefined,
          result: mockPath,
        },
        {
          run: () => environmentSaveUserPath(['C:\\MyEnv\\shims']),
          cmd: 'environment_save_user_path',
          args: { entries: ['C:\\MyEnv\\shims'] },
          result: mockPath,
        },
        {
          run: () => environmentGetToolchains(),
          cmd: 'environment_get_toolchains',
          args: undefined,
          result: mockTools,
        },
        // Domain D (9)
        {
          run: () => databasesListEngines(),
          cmd: 'databases_list_engines',
          args: undefined,
          result: [mockEngine],
        },
        {
          run: () => databasesList('mysql'),
          cmd: 'databases_list',
          args: { engine: 'mysql' },
          result: [mockDb],
        },
        {
          run: () => databasesCreate('sqlite', 'app.sqlite', 'C:\\app.sqlite'),
          cmd: 'databases_create',
          args: { engine: 'sqlite', databaseName: 'app.sqlite', sqlitePath: 'C:\\app.sqlite' },
          result: mockDb,
        },
        {
          run: () => databasesDropTypedConfirm('mysql', 'app', 'app'),
          cmd: 'databases_drop_typed_confirm',
          args: { engine: 'mysql', databaseName: 'app', typedConfirm: 'app' },
          result: mockDrop,
        },
        {
          run: () => databasesListSnapshots('mysql', 'app'),
          cmd: 'databases_list_snapshots',
          args: { engine: 'mysql', databaseName: 'app' },
          result: [mockSnap],
        },
        {
          run: () => databasesCreateSnapshot('mysql', 'app', 'Pre-deploy', 's1'),
          cmd: 'databases_create_snapshot',
          args: { engine: 'mysql', databaseName: 'app', label: 'Pre-deploy', siteId: 's1' },
          result: mockSnap,
        },
        {
          run: () => databasesRestoreSnapshotSafe('snap-1', true),
          cmd: 'databases_restore_snapshot_safe',
          args: { snapshotId: 'snap-1', autoPreRestoreSafety: true },
          result: mockRestore,
        },
        {
          run: () => databasesToggleMongoRs0(true),
          cmd: 'databases_toggle_mongo_rs0',
          args: { enabled: true },
          result: mockEngine,
        },
        {
          run: () => databasesOpenAdminUi('mysql', 'dbgate', 'app'),
          cmd: 'databases_open_admin_ui',
          args: { engine: 'mysql', tool: 'dbgate', databaseName: 'app' },
          result: mockAdmin,
        },
        // Domain E (5)
        {
          run: () => dashboardGetTopology(),
          cmd: 'dashboard_get_topology',
          args: undefined,
          result: mockTopo,
        },
        {
          run: () => dashboardSwitchGlobalPhp('8.3.16'),
          cmd: 'dashboard_switch_global_php',
          args: { version: '8.3.16' },
          result: mockDashAct,
        },
        {
          run: () => dashboardReapplyAll(),
          cmd: 'dashboard_reapply_all',
          args: undefined,
          result: mockDashAct,
        },
        {
          run: () => dashboardReloadAll(),
          cmd: 'dashboard_reload_all',
          args: undefined,
          result: mockDashAct,
        },
        {
          run: () => dashboardStopAll(),
          cmd: 'dashboard_stop_all',
          args: undefined,
          result: mockDashAct,
        },
      ];

      expect(invocations).toHaveLength(53);

      for (const spec of invocations) {
        mockInvoke.mockResolvedValueOnce(spec.result);
        const res = await spec.run();
        expect(res).toEqual({ ok: true, data: spec.result });
        expect(mockInvoke).toHaveBeenLastCalledWith(spec.cmd, spec.args);
      }

      expect(mockInvoke).toHaveBeenCalledTimes(53);
    });

    it('propagates structured MyEnvError from Rust commands without swallowing error codes', async () => {
      const shellErr: MyEnvError = {
        code: 'ERR_SHELL_INVOCATION_FORBIDDEN',
        message: 'Shell wrapper cmd.exe is forbidden.',
        remediation_hint: 'Provide direct binary path.',
      };
      mockInvoke.mockRejectedValueOnce(shellErr);

      const res = await sitesUpsertProcess({
        siteId: 'site-shop',
        kind: 'queue_worker',
        name: 'Bad',
        executable: 'cmd.exe',
        args: ['/c', 'dir'],
        autoStart: false,
        restartPolicy: 'never',
      });
      expect(res).toEqual({ ok: false, error: shellErr });
    });
  });
});
