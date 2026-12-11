import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import enLocale from '../../public/locales/en.json';
import idLocale from '../../public/locales/id.json';
import * as ipcBarrel from '@/lib/ipc';
import { isTauriRuntime, type MyEnvError } from '@/lib/ipc';
import {
  PHASE2_IPC_COMMANDS,
  diagnoseServiceConflicts,
  listInstalledVersions,
  listPhpExtensions,
  listServicesCatalog,
  patchIniLossless,
  patchVisualConfig,
  ptyKill,
  ptyResize,
  ptySpawn,
  ptyWrite,
  readServiceConfig,
  resetPhase2PreviewState,
  restartService,
  revertLastValidConfig,
  startService,
  stopService,
  togglePhpExtension,
  validateAndSaveConfig,
  type ConfigPatchResult,
  type ConfigRevertResult,
  type ConfigSaveResult,
  type InstalledVersion,
  type PhpExtensionCatalogResponse,
  type PhpExtensionToggleResult,
  type PortConflictDiagnosis,
  type PtyOutputEvent,
  type PtySessionInfo,
  type ServiceCatalogItem,
  type ServiceConfigDocument,
  type ServiceLifecycleResult,
} from '@/lib/phase2Ipc';

const mockInvoke = vi.fn();
const createdChannels: MockChannel<PtyOutputEvent>[] = [];

class MockChannel<T> {
  public id = createdChannels.length + 1;
  public onmessage: ((response: T) => void) | null = null;

  constructor(onmessage?: (response: T) => void) {
    if (onmessage) {
      this.onmessage = onmessage;
    }
    createdChannels.push(this as unknown as MockChannel<PtyOutputEvent>);
  }
}

vi.mock('@tauri-apps/api/core', () => ({
  invoke: (...args: unknown[]) => mockInvoke(...args),
  Channel: MockChannel,
}));

function setTauriDesktopRuntime(enabled: boolean): void {
  const win = window as unknown as Record<string, unknown>;
  if (enabled) {
    win.__TAURI_INTERNALS__ = { invoke: mockInvoke };
  } else {
    delete win.__TAURI_INTERNALS__;
  }
}

function collectLeafKeys(
  obj: Record<string, unknown>,
  prefix = '',
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(obj)) {
    const fullKey = prefix ? `${prefix}.${key}` : key;
    if (typeof value === 'object' && value !== null && !Array.isArray(value)) {
      Object.assign(out, collectLeafKeys(value as Record<string, unknown>, fullKey));
    } else if (typeof value === 'string') {
      out[fullKey] = value;
    }
  }
  return out;
}

describe('Phase 2 Typed IPC Adapters & i18n Parity', () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    createdChannels.length = 0;
    setTauriDesktopRuntime(false);
    resetPhase2PreviewState();
  });

  afterEach(() => {
    setTauriDesktopRuntime(false);
  });

  describe('re-export barrel (src/lib/ipc.ts)', () => {
    it('re-exports all Phase 2 typed IPC wrappers alongside Phase 0 and Phase 1 exports', () => {
      expect(ipcBarrel.PHASE2_IPC_COMMANDS).toBe(PHASE2_IPC_COMMANDS);
      expect(ipcBarrel.listServicesCatalog).toBe(listServicesCatalog);
      expect(ipcBarrel.listInstalledVersions).toBe(listInstalledVersions);
      expect(ipcBarrel.startService).toBe(startService);
      expect(ipcBarrel.stopService).toBe(stopService);
      expect(ipcBarrel.restartService).toBe(restartService);
      expect(ipcBarrel.diagnoseServiceConflicts).toBe(diagnoseServiceConflicts);
      expect(ipcBarrel.readServiceConfig).toBe(readServiceConfig);
      expect(ipcBarrel.patchVisualConfig).toBe(patchVisualConfig);
      expect(ipcBarrel.validateAndSaveConfig).toBe(validateAndSaveConfig);
      expect(ipcBarrel.revertLastValidConfig).toBe(revertLastValidConfig);
      expect(ipcBarrel.listPhpExtensions).toBe(listPhpExtensions);
      expect(ipcBarrel.togglePhpExtension).toBe(togglePhpExtension);
      expect(ipcBarrel.ptySpawn).toBe(ptySpawn);
      expect(ipcBarrel.ptyWrite).toBe(ptyWrite);
      expect(ipcBarrel.ptyResize).toBe(ptyResize);
      expect(ipcBarrel.ptyKill).toBe(ptyKill);
    });
  });

  describe('i18n locale parity (en.json vs id.json)', () => {
    it('maintains 100% recursive key parity with zero missing keys and non-empty values', () => {
      const enLeaves = collectLeafKeys(enLocale as Record<string, unknown>);
      const idLeaves = collectLeafKeys(idLocale as Record<string, unknown>);

      const enKeys = Object.keys(enLeaves).sort();
      const idKeys = Object.keys(idLeaves).sort();

      const onlyInEn = enKeys.filter((k) => !(k in idLeaves));
      const onlyInId = idKeys.filter((k) => !(k in enLeaves));

      expect(onlyInEn).toEqual([]);
      expect(onlyInId).toEqual([]);
      expect(enKeys.length).toBe(idKeys.length);
      expect(enKeys.length).toBeGreaterThan(100);

      for (const key of enKeys) {
        expect(enLeaves[key]?.trim().length).toBeGreaterThan(0);
        expect(idLeaves[key]?.trim().length).toBeGreaterThan(0);
      }
    });
  });

  describe('browser-preview stateful fallback', () => {
    it('exposes exact 33 built-in modules, 12 Phase 2 core, parallel MySQL/MariaDB, community badges, and unsupported FrankenPHP', async () => {
      expect(isTauriRuntime()).toBe(false);
      const res = await listServicesCatalog();
      expect(res.ok).toBe(true);
      if (!res.ok) return;

      expect(res.data).toHaveLength(33);
      expect(res.data.filter((s) => s.phase2Core)).toHaveLength(12);

      const mysql = res.data.find((s) => s.id === 'mysql');
      const mariadb = res.data.find((s) => s.id === 'mariadb');
      const redis = res.data.find((s) => s.id === 'redis');
      const memcached = res.data.find((s) => s.id === 'memcached');
      const frankenphp = res.data.find((s) => s.id === 'frankenphp');

      expect(mysql?.defaultPorts.tcp).toBe(3306);
      expect(mariadb?.defaultPorts.tcp).toBe(3307);
      expect(redis?.platformSupport.status).toBe('community_windows_build');
      expect(memcached?.platformSupport.status).toBe('community_windows_build');
      expect(frankenphp?.platformSupport.status).toBe('unsupported_native');
    });

    it('patches INI losslessly while preserving comments, blocks invalid saves, and reverts to last valid backup', async () => {
      const readRes = await readServiceConfig({ serviceId: 'php', version: '8.4.5' });
      expect(readRes.ok).toBe(true);
      if (!readRes.ok) return;

      const patchRes = await patchVisualConfig({
        serviceId: 'php',
        version: '8.4.5',
        rawContent: readRes.data.rawContent,
        patches: [{ key: 'memory_limit', value: '1G', section: 'PHP' }],
      });
      expect(patchRes.ok).toBe(true);
      if (!patchRes.ok) return;

      expect(patchRes.data.rawOnly).toBe(false);
      expect(patchRes.data.changedKeys).toContain('memory_limit');
      expect(patchRes.data.patchedContent).toContain(
        '; Custom developer comment: preserve this header verbatim on Visual Form saves!',
      );
      expect(patchRes.data.patchedContent).toContain(
        'memory_limit = 1G ; keep inline comment intact',
      );

      // Direct unit test for lossless patch helper
      const directPatch = patchIniLossless(
        '; header\r\nmemory_limit = 256M ; keep me\r\n',
        [{ key: 'memory_limit', value: '512M' }],
      );
      expect(directPatch.patchedContent).toBe(
        '; header\r\nmemory_limit = 512M ; keep me\r\n',
      );

      // Broken syntax refuses save with native-aligned ERR_CONFIG_SYNTAX_INVALID
      const brokenSave = await validateAndSaveConfig({
        serviceId: 'php',
        version: '8.4.5',
        rawContent: '[PHP\nmemory_limit 512MB\n',
        autoRestart: true,
      });
      expect(brokenSave.ok).toBe(false);
      if (brokenSave.ok) return;
      expect(brokenSave.error.code).toBe('ERR_CONFIG_SYNTAX_INVALID');
      expect(brokenSave.error.message).toMatch(/Refusing to save/i);
      expect(Array.isArray(brokenSave.error.details?.diagnostics)).toBe(true);
      expect(
        (brokenSave.error.details?.diagnostics as unknown[]).length,
      ).toBeGreaterThan(0);

      // Revert restores clean config
      const reverted = await revertLastValidConfig({ serviceId: 'php', version: '8.4.5' });
      expect(reverted.ok).toBe(true);
      if (!reverted.ok) return;
      expect(reverted.data.diagnostics).toEqual([]);
      expect(reverted.data.restoredContent).toContain('memory_limit = 512M');
    });

    it('validates PHP extension TS/NTS & VS16/VS17 compatibility and streams preview PTY output', async () => {
      const ntsRes = await listPhpExtensions({
        version: '8.4.5',
        threadSafety: 'NTS',
        compiler: 'VS17',
      });
      expect(ntsRes.ok).toBe(true);
      if (!ntsRes.ok) return;
      expect(ntsRes.data.extensions).toHaveLength(14);
      expect(ntsRes.data.fastcgiPort).toBe(9500);
      expect(ntsRes.data.xdebugPort).toBe(9600);

      const redisNts = ntsRes.data.extensions.find((e) => e.id === 'redis');
      const intlNts = ntsRes.data.extensions.find((e) => e.id === 'intl');
      const igbinaryNts = ntsRes.data.extensions.find((e) => e.id === 'igbinary');
      expect(redisNts?.compatible).toBe(true);
      expect(redisNts?.installed).toBe(false);
      expect(redisNts?.sha256Verified).toBe(false);
      expect(intlNts?.installed).toBe(true);
      expect(intlNts?.sha256Verified).toBe(true);
      expect(igbinaryNts?.installed).toBe(true);
      expect(igbinaryNts?.sha256Verified).toBe(false);

      const tsRes = await listPhpExtensions({
        version: '8.4.5',
        threadSafety: 'TS',
        compiler: 'VS17',
      });
      expect(tsRes.ok).toBe(true);
      if (!tsRes.ok) return;
      const redisTs = tsRes.data.extensions.find((e) => e.id === 'redis');
      expect(redisTs?.compatible).toBe(false);
      expect(redisTs?.incompatibilityReason).toMatch(/NTS/i);

      const events: PtyOutputEvent[] = [];
      const spawned = await ptySpawn({
        cols: 100,
        rows: 20,
        shell: 'pwsh',
        onEvent: (evt) => events.push(evt),
      });
      expect(spawned.ok).toBe(true);
      if (!spawned.ok) return;

      // Escape (\x1b) must not exit session
      await ptyWrite({ sessionId: spawned.data.sessionId, data: '\x1b' });
      await ptyWrite({ sessionId: spawned.data.sessionId, data: 'php -v\r' });
      await ptyResize({ sessionId: spawned.data.sessionId, cols: 120, rows: 30 });
      expect(events.some((e) => e.event === 'output' && e.data.includes('PHP 8.4.5'))).toBe(true);
      expect(events.some((e) => e.event === 'exit')).toBe(false);

      await ptyKill({ sessionId: spawned.data.sessionId });
    });

    it('accepts both git_bash and git-bash shell identifiers in preview ptySpawn and resolves shellLabel to Git Bash', async () => {
      const underscoreEvents: PtyOutputEvent[] = [];
      const underscoreRes = await ptySpawn({
        cols: 100,
        rows: 24,
        shell: 'git_bash',
        onEvent: (evt) => underscoreEvents.push(evt),
      });
      expect(underscoreRes.ok).toBe(true);
      if (!underscoreRes.ok) return;
      expect(underscoreRes.data.shellLabel).toBe('Git Bash');
      await ptyKill({ sessionId: underscoreRes.data.sessionId });

      const hyphenEvents: PtyOutputEvent[] = [];
      const hyphenRes = await ptySpawn({
        cols: 100,
        rows: 24,
        shell: 'git-bash',
        onEvent: (evt) => hyphenEvents.push(evt),
      });
      expect(hyphenRes.ok).toBe(true);
      if (!hyphenRes.ok) return;
      expect(hyphenRes.data.shellLabel).toBe('Git Bash');
      await ptyKill({ sessionId: hyphenRes.data.sessionId });
    });
  });

  describe('mocked Tauri desktop runtime', () => {
    beforeEach(() => {
      setTauriDesktopRuntime(true);
    });

    it('invokes all 16 exact Phase 2 Tauri command names with camelCase arguments and Channel streaming for pty_spawn', async () => {
      expect(isTauriRuntime()).toBe(true);

      const catalogPayload: ServiceCatalogItem[] = [];
      mockInvoke.mockResolvedValueOnce(catalogPayload);
      expect(await listServicesCatalog()).toEqual({ ok: true, data: catalogPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_list_catalog', undefined);

      const installedPayload: InstalledVersion[] = [
        {
          serviceId: 'php',
          version: '8.4.5',
          installPath: 'C:\\MyEnv\\services\\php\\8.4.5',
          binPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php-cgi.exe',
          port: 9500,
          sha256: 'a'.repeat(64),
        },
      ];
      mockInvoke.mockResolvedValueOnce(installedPayload);
      expect(await listInstalledVersions({ serviceId: 'php' })).toEqual({
        ok: true,
        data: installedPayload,
      });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_list_installed', {
        serviceId: 'php',
      });

      const lifecyclePayload: ServiceLifecycleResult = {
        serviceId: 'nginx',
        version: '1.27.4',
        runtimeState: 'running',
        pid: 9001,
        boundPorts: [8080, 8443],
        phpFastcgiPort: null,
        phpXdebugPort: null,
        rolledBackToBackup: false,
        message: 'Started',
      };
      mockInvoke.mockResolvedValueOnce(lifecyclePayload);
      expect(
        await startService({ serviceId: 'nginx', version: '1.27.4', portOverride: 8080 }),
      ).toEqual({ ok: true, data: lifecyclePayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_start', {
        serviceId: 'nginx',
        version: '1.27.4',
        portOverride: 8080,
      });

      mockInvoke.mockResolvedValueOnce({ ...lifecyclePayload, runtimeState: 'stopped' });
      await stopService({ serviceId: 'nginx', version: '1.27.4' });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_stop', {
        serviceId: 'nginx',
        version: '1.27.4',
      });

      mockInvoke.mockResolvedValueOnce(lifecyclePayload);
      await restartService({ serviceId: 'nginx', version: '1.27.4' });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_restart', {
        serviceId: 'nginx',
        version: '1.27.4',
      });

      const conflictsPayload: PortConflictDiagnosis[] = [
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
            httpSysSuspects: ['W3SVC (IIS)'],
          },
          remediationHint: 'Shift to :8080',
        },
      ];
      mockInvoke.mockResolvedValueOnce(conflictsPayload);
      expect(await diagnoseServiceConflicts({ serviceId: 'nginx' })).toEqual({
        ok: true,
        data: conflictsPayload,
      });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_diagnose_conflicts', {
        serviceId: 'nginx',
      });

      const configDocPayload: ServiceConfigDocument = {
        serviceId: 'php',
        version: '8.4.5',
        configPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini',
        format: 'ini',
        rawContent: 'memory_limit = 512M\n',
        visualFields: [],
        diagnostics: [],
        rawOnly: false,
        hasBackup: true,
        lastValidBackupAt: '2026-12-11T03:00:00Z',
      };
      mockInvoke.mockResolvedValueOnce(configDocPayload);
      expect(await readServiceConfig({ serviceId: 'php', version: '8.4.5' })).toEqual({
        ok: true,
        data: configDocPayload,
      });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_read_config', {
        serviceId: 'php',
        version: '8.4.5',
      });

      const patchPayload: ConfigPatchResult = {
        patchedContent: 'memory_limit = 1G\n',
        diagnostics: [],
        rawOnly: false,
        changedKeys: ['memory_limit'],
      };
      mockInvoke.mockResolvedValueOnce(patchPayload);
      expect(
        await patchVisualConfig({
          serviceId: 'php',
          version: '8.4.5',
          rawContent: 'memory_limit = 512M\n',
          patches: [{ key: 'memory_limit', value: '1G' }],
        }),
      ).toEqual({ ok: true, data: patchPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_patch_visual_config', {
        serviceId: 'php',
        version: '8.4.5',
        rawContent: 'memory_limit = 512M\n',
        patches: [{ key: 'memory_limit', value: '1G' }],
      });

      const savePayload: ConfigSaveResult = {
        saved: true,
        configPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini',
        backupPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini.bak',
        diagnostics: [],
        rawOnly: false,
        restarted: true,
        rolledBack: false,
        message: 'Saved',
      };
      mockInvoke.mockResolvedValueOnce(savePayload);
      expect(
        await validateAndSaveConfig({
          serviceId: 'php',
          version: '8.4.5',
          rawContent: 'memory_limit = 1G\n',
          autoRestart: true,
        }),
      ).toEqual({ ok: true, data: savePayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_validate_and_save_config', {
        serviceId: 'php',
        version: '8.4.5',
        rawContent: 'memory_limit = 1G\n',
        autoRestart: true,
      });

      const revertPayload: ConfigRevertResult = {
        restoredContent: 'memory_limit = 512M\n',
        configPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini',
        backupPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini.bak',
        linesChanged: 1,
        diagnostics: [],
      };
      mockInvoke.mockResolvedValueOnce(revertPayload);
      expect(await revertLastValidConfig({ serviceId: 'php', version: '8.4.5' })).toEqual({
        ok: true,
        data: revertPayload,
      });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_revert_last_valid_config', {
        serviceId: 'php',
        version: '8.4.5',
      });

      const extCatalogPayload: PhpExtensionCatalogResponse = {
        phpVersion: '8.4.5',
        phpMajorMinor: '8.4',
        threadSafety: 'NTS',
        compiler: 'VS17',
        arch: 'x64',
        fastcgiPort: 9500,
        xdebugPort: 9600,
        extensions: [],
      };
      mockInvoke.mockResolvedValueOnce(extCatalogPayload);
      expect(
        await listPhpExtensions({
          version: '8.4.5',
          threadSafety: 'NTS',
          compiler: 'VS17',
          arch: 'x64',
        }),
      ).toEqual({ ok: true, data: extCatalogPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_list_php_extensions', {
        version: '8.4.5',
        threadSafety: 'NTS',
        compiler: 'VS17',
        arch: 'x64',
      });

      const extTogglePayload: PhpExtensionToggleResult = {
        extensionId: 'xdebug',
        dllName: 'php_xdebug.dll',
        enabled: true,
        configPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini',
        patchedContent: 'zend_extension = php_xdebug.dll\n',
      };
      mockInvoke.mockResolvedValueOnce(extTogglePayload);
      expect(
        await togglePhpExtension({
          version: '8.4.5',
          extensionId: 'xdebug',
          enabled: true,
          threadSafety: 'NTS',
          compiler: 'VS17',
        }),
      ).toEqual({ ok: true, data: extTogglePayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('services_toggle_php_extension', {
        version: '8.4.5',
        extensionId: 'xdebug',
        enabled: true,
        threadSafety: 'NTS',
        compiler: 'VS17',
      });

      // pty_spawn with Tauri v2 Channel streaming
      const ptySessionPayload: PtySessionInfo = {
        sessionId: 'pty-1',
        shellLabel: 'PowerShell 7',
        cwd: 'C:\\Users\\dev\\Sites\\shop',
        cols: 120,
        rows: 30,
      };
      const receivedEvents: PtyOutputEvent[] = [];
      mockInvoke.mockResolvedValueOnce(ptySessionPayload);

      const spawnRes = await ptySpawn({
        cols: 120,
        rows: 30,
        cwd: 'C:\\Users\\dev\\Sites\\shop',
        shell: 'pwsh',
        onEvent: (evt) => receivedEvents.push(evt),
      });
      expect(spawnRes).toEqual({ ok: true, data: ptySessionPayload });
      expect(createdChannels).toHaveLength(1);
      const spawnedChannel = createdChannels[0]!;
      expect(mockInvoke).toHaveBeenLastCalledWith('pty_spawn', {
        cols: 120,
        rows: 30,
        cwd: 'C:\\Users\\dev\\Sites\\shop',
        shell: 'pwsh',
        onEvent: spawnedChannel,
      });

      // Simulate Rust Channel streaming output & exit events
      spawnedChannel.onmessage?.({ event: 'output', data: 'PHP 8.4.5\r\n' });
      spawnedChannel.onmessage?.({ event: 'exit', exitCode: 0 });
      expect(receivedEvents).toEqual([
        { event: 'output', data: 'PHP 8.4.5\r\n' },
        { event: 'exit', exitCode: 0 },
      ]);

      mockInvoke.mockResolvedValueOnce(undefined);
      await ptyWrite({ sessionId: 'pty-1', data: '\x1b' });
      expect(mockInvoke).toHaveBeenLastCalledWith('pty_write', {
        sessionId: 'pty-1',
        data: '\x1b',
      });

      mockInvoke.mockResolvedValueOnce(undefined);
      await ptyResize({ sessionId: 'pty-1', cols: 140, rows: 35 });
      expect(mockInvoke).toHaveBeenLastCalledWith('pty_resize', {
        sessionId: 'pty-1',
        cols: 140,
        rows: 35,
      });

      mockInvoke.mockResolvedValueOnce(undefined);
      await ptyKill({ sessionId: 'pty-1' });
      expect(mockInvoke).toHaveBeenLastCalledWith('pty_kill', {
        sessionId: 'pty-1',
      });

      expect(mockInvoke).toHaveBeenCalledTimes(16);
    });

    it('propagates structured MyEnvError on config syntax and PID 4 errors', async () => {
      const syntaxErr: MyEnvError = {
        code: 'ERR_CONFIG_SYNTAX_INVALID',
        message: 'Line 12: unclosed section header',
        remediation_hint: 'Revert to last valid .bak snapshot.',
      };
      mockInvoke.mockRejectedValueOnce(syntaxErr);
      expect(
        await validateAndSaveConfig({
          serviceId: 'php',
          version: '8.4.5',
          rawContent: '[PHP',
          autoRestart: false,
        }),
      ).toEqual({ ok: false, error: syntaxErr });
    });
  });
});
