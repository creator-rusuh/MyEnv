import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import enLocale from '../../public/locales/en.json';
import idLocale from '../../public/locales/id.json';
import * as ipcBarrel from '@/lib/ipc';
import { isTauriRuntime, type MyEnvError } from '@/lib/ipc';
import {
  BLOCKED_DATABASE_TUNNEL_PORTS,
  FORBIDDEN_SHELL_EXECUTABLES,
  PHASE4_IPC_COMMANDS,
  networkApplyHostsProfile,
  networkCheckSiteExposure,
  networkDeleteHostsProfile,
  networkDnsStatus,
  networkExportRootCa,
  networkFlushDns,
  networkGenerateQrSvg,
  networkGetProxyConfig,
  networkListHostsProfiles,
  networkListSiteCerts,
  networkListTunnels,
  networkReissueSiteCerts,
  networkRestoreNicDns,
  networkRetrustAllRuntimes,
  networkSaveHostsEntries,
  networkSaveHostsProfile,
  networkSaveProxyConfig,
  networkSaveTunnelToken,
  networkStartCloudflareTunnel,
  networkStopAllTunnels,
  networkStopTunnel,
  networkTestProxyLatency,
  networkToggleLocalDns,
  networkTunnelStreamSubscribe,
  resetPhase4PreviewState,
  servicesControlCustomModule,
  servicesDeleteCustomModule,
  servicesEmbeddedFtpControl,
  servicesEmbeddedFtpStatus,
  servicesEmbeddedHttpControl,
  servicesEmbeddedHttpStatus,
  servicesListBundledTools,
  servicesListCustomModules,
  servicesUpsertCustomModule,
  type BundledToolStatus,
  type CustomModuleControlResult,
  type CustomModuleRecord,
  type EmbeddedDnsStatus,
  type EmbeddedFtpStatus,
  type EmbeddedHttpStatus,
  type FlushDnsResult,
  type HostsProfileRecord,
  type HostsSaveResult,
  type ProxyConfigView,
  type ProxyLatencyResult,
  type QrSvgResult,
  type RenewAllCertsResult,
  type RetrustRuntimesResult,
  type RootCaExportResult,
  type SaveHostsProfileRequest,
  type SaveHostsRequest,
  type SaveProxyConfigRequest,
  type SavedTunnelTokenInfo,
  type SiteCertInventoryItem,
  type StartTunnelRequest,
  type TunnelExposureCheck,
  type TunnelLogEvent,
  type TunnelSessionRecord,
  type UpsertCustomModuleRequest,
} from '@/lib/phase4Ipc';

const mockInvoke = vi.fn();

class MockChannel<T = unknown> {
  onmessage: ((message: T) => void) | null = null;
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

describe('Phase 4 Typed IPC Adapters, 33-Command Parity, Stateful Previews & EN/ID Locale Parity', () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    setTauriDesktopRuntime(false);
    resetPhase4PreviewState();
  });

  afterEach(() => {
    setTauriDesktopRuntime(false);
  });

  describe('PHASE4_IPC_COMMANDS registry & barrel re-exports', () => {
    it('defines all 33 unique Phase 4 IPC command names matching Rust generate_handler![]', () => {
      const entries = Object.entries(PHASE4_IPC_COMMANDS);
      const values = Object.values(PHASE4_IPC_COMMANDS);
      const uniqueValues = new Set(values);

      expect(entries).toHaveLength(33);
      expect(uniqueValues.size).toBe(33);

      const expectedCommands = [
        // Domain A — Bundled Tools, Custom Modules & Embedded HTTP/FTP (9)
        'services_list_bundled_tools',
        'services_list_custom_modules',
        'services_upsert_custom_module',
        'services_delete_custom_module',
        'services_control_custom_module',
        'services_embedded_http_status',
        'services_embedded_http_control',
        'services_embedded_ftp_status',
        'services_embedded_ftp_control',
        // Domain B — Cloudflared Tunnels & Print-Safe QR (8)
        'network_list_tunnels',
        'network_check_site_exposure',
        'network_start_cloudflare_tunnel',
        'network_stop_tunnel',
        'network_stop_all_tunnels',
        'network_generate_qr_svg',
        'network_tunnel_stream_subscribe',
        'network_save_tunnel_token',
        // Domain C — Visual Hosts & Local Wildcard DNS :53 (9)
        'network_save_hosts_entries',
        'network_list_hosts_profiles',
        'network_save_hosts_profile',
        'network_apply_hosts_profile',
        'network_delete_hosts_profile',
        'network_flush_dns',
        'network_dns_status',
        'network_toggle_local_dns',
        'network_restore_nic_dns',
        // Domain D — DPAPI Proxy & Multi-Runtime Local CA (7)
        'network_get_proxy_config',
        'network_save_proxy_config',
        'network_test_proxy_latency',
        'network_list_site_certs',
        'network_reissue_site_certs',
        'network_export_root_ca',
        'network_retrust_all_runtimes',
      ];

      expect([...values].sort()).toEqual([...expectedCommands].sort());
    });

    it('re-exports Phase 4 registry, security sets, and wrappers from src/lib/ipc.ts barrel', () => {
      expect(ipcBarrel.PHASE4_IPC_COMMANDS).toBe(PHASE4_IPC_COMMANDS);
      expect(ipcBarrel.FORBIDDEN_SHELL_EXECUTABLES).toBe(FORBIDDEN_SHELL_EXECUTABLES);
      expect(ipcBarrel.BLOCKED_DATABASE_TUNNEL_PORTS).toBe(BLOCKED_DATABASE_TUNNEL_PORTS);
      expect(ipcBarrel.resetPhase4PreviewState).toBe(resetPhase4PreviewState);
      expect(ipcBarrel.servicesListBundledTools).toBe(servicesListBundledTools);
      expect(ipcBarrel.servicesUpsertCustomModule).toBe(servicesUpsertCustomModule);
      expect(ipcBarrel.servicesEmbeddedHttpControl).toBe(servicesEmbeddedHttpControl);
      expect(ipcBarrel.networkStartCloudflareTunnel).toBe(networkStartCloudflareTunnel);
      expect(ipcBarrel.networkSaveHostsEntries).toBe(networkSaveHostsEntries);
      expect(ipcBarrel.networkSaveProxyConfig).toBe(networkSaveProxyConfig);
      expect(ipcBarrel.networkRetrustAllRuntimes).toBe(networkRetrustAllRuntimes);
    });
  });

  describe('Phase 4 EN/ID i18n locale parity (public/locales/en.json vs public/locales/id.json)', () => {
    it('enforces 100% key-tree, non-empty value, and placeholder parity including all Phase 4 namespaces', () => {
      const enTree = collectNestedStructure(enLocale as Record<string, unknown>);
      const idTree = collectNestedStructure(idLocale as Record<string, unknown>);

      expect([...enTree.branches].sort()).toEqual([...idTree.branches].sort());

      const enKeys = Object.keys(enTree.leaves).sort();
      const idKeys = Object.keys(idTree.leaves).sort();
      expect(enKeys).toEqual(idKeys);

      // Verify all Phase 4 namespaces exist in both locales
      const requiredPhase4Prefixes = [
        'customModules.',
        'customModules.modal.',
        'bundledTools.',
        'embeddedServers.',
        'network.tabs.',
        'network.tunnels.',
        'network.hostsDns.',
        'network.proxyCa.',
      ];
      for (const prefix of requiredPhase4Prefixes) {
        expect(
          enKeys.some((k) => k.startsWith(prefix)),
          `Expected Phase 4 locale prefix "${prefix}" in en.json`,
        ).toBe(true);
        expect(
          idKeys.some((k) => k.startsWith(prefix)),
          `Expected Phase 4 locale prefix "${prefix}" in id.json`,
        ).toBe(true);
      }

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

  describe('Domain A — 9 Bundled Tools, Custom User Modules (43), Embedded HTTP (:8080) & FTP (:2121)', () => {
    it('lists exact 9 bundled developer tools matching SERVICE_MANIFEST.md v1.3', async () => {
      expect(isTauriRuntime()).toBe(false);

      const res = await servicesListBundledTools();
      expect(res.ok).toBe(true);
      if (!res.ok) return;

      expect(res.data).toHaveLength(9);
      const ids = res.data.map((tool) => tool.id).sort();
      expect(ids).toEqual([
        'adminer',
        'cloudflared',
        'dbgate',
        'git-gh',
        'mkcert',
        'mongo-ui',
        'pgadmin-ui',
        'phpmyadmin',
        'tableplus',
      ]);
    });

    it('rejects shell interpreters (ERR_SHELL_INVOCATION_FORBIDDEN) and invalid SHA-256 (ERR_CHECKSUM_MISMATCH) on Custom Module (43), then CRUDs & controls valid modules', async () => {
      // Block shell wrappers (direct name and full path)
      for (const forbidden of [
        'cmd.exe',
        'C:\\Windows\\System32\\cmd.exe',
        'powershell.exe',
        'C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe',
        'pwsh.exe',
        'bash',
        'sh.exe',
      ]) {
        const res = await servicesUpsertCustomModule({
          label: 'Blocked shell',
          category: 'custom',
          runMode: 'daemon',
          isTray: false,
          executable: forbidden,
          args: ['/c', 'echo nope'],
        });
        expect(res.ok).toBe(false);
        if (!res.ok) {
          expect(res.error.code).toBe('ERR_SHELL_INVOCATION_FORBIDDEN');
        }
      }

      // Reject malformed SHA-256 digests with ERR_CHECKSUM_MISMATCH
      for (const badSha of ['short-hex', 'z'.repeat(64), 'a'.repeat(63)]) {
        const res = await servicesUpsertCustomModule({
          label: 'Bad hash tool',
          category: 'custom',
          runMode: 'daemon',
          isTray: false,
          executable: 'C:\\MyEnv\\tools\\worker\\worker.exe',
          args: ['--serve'],
          sha256Expected: badSha,
        });
        expect(res.ok).toBe(false);
        if (!res.ok) {
          expect(res.error.code).toBe('ERR_CHECKSUM_MISMATCH');
        }
      }

      // Reject reserved core port collision
      const portCollision = await servicesUpsertCustomModule({
        label: 'Port collider',
        category: 'custom',
        runMode: 'daemon',
        isTray: false,
        executable: 'C:\\MyEnv\\tools\\worker\\worker.exe',
        args: [],
        declaredPort: 3306,
      });
      expect(portCollision.ok).toBe(false);
      if (!portCollision.ok) {
        expect(portCollision.error.code).toBe('ERR_PORT_IN_USE');
      }

      // Create valid custom daemon module with valid 64-hex SHA-256 & separate args[]
      const validSha = 'a1b2c3d4'.repeat(8);
      const created = await servicesUpsertCustomModule({
        label: 'QA Webhook Relay',
        category: 'network',
        runMode: 'daemon',
        isTray: true,
        executable: 'C:\\MyEnv\\tools\\relay\\relay.exe',
        args: ['listen', '--port', '4343'],
        workingDir: 'C:\\Users\\dev\\Sites\\shop',
        declaredPort: 4343,
        healthcheckUrl: 'http://127.0.0.1:4343/health',
        sha256Expected: validSha.toUpperCase(),
      });
      expect(created.ok).toBe(true);
      if (!created.ok) return;
      expect(created.data.label).toBe('QA Webhook Relay');
      expect(created.data.args).toEqual(['listen', '--port', '4343']);
      expect(created.data.sha256Expected).toBe(validSha);
      expect(created.data.runtimeState).toBe('stopped');

      // Update existing module in place
      const updated = await servicesUpsertCustomModule({
        id: created.data.id,
        label: 'QA Webhook Relay v2',
        category: 'network',
        runMode: 'daemon',
        isTray: true,
        executable: 'C:\\MyEnv\\tools\\relay\\relay.exe',
        args: ['listen', '--port', '4344'],
        declaredPort: 4344,
        healthcheckUrl: 'http://127.0.0.1:4344/health',
      });
      expect(updated.ok).toBe(true);
      if (updated.ok) {
        expect(updated.data.id).toBe(created.data.id);
        expect(updated.data.label).toBe('QA Webhook Relay v2');
        expect(updated.data.declaredPort).toBe(4344);
      }

      // Control start -> restart -> stop
      const started = await servicesControlCustomModule(created.data.id, 'start');
      expect(started.ok).toBe(true);
      if (started.ok) {
        expect(started.data.module.runtimeState).toBe('running');
        expect(started.data.module.runningPid).toBeTypeOf('number');
      }

      const restarted = await servicesControlCustomModule(created.data.id, 'restart');
      expect(restarted.ok).toBe(true);
      if (restarted.ok) {
        expect(restarted.data.module.runtimeState).toBe('running');
      }

      const stopped = await servicesControlCustomModule(created.data.id, 'stop');
      expect(stopped.ok).toBe(true);
      if (stopped.ok) {
        expect(stopped.data.module.runtimeState).toBe('stopped');
        expect(stopped.data.module.runningPid).toBeNull();
      }

      // Delete cleanly
      const deleted = await servicesDeleteCustomModule(created.data.id);
      expect(deleted).toEqual({ ok: true, data: true });

      const afterList = await servicesListCustomModules();
      expect(afterList.ok).toBe(true);
      if (afterList.ok) {
        expect(afterList.data.some((m) => m.id === created.data.id)).toBe(false);
      }
    });

    it('controls Embedded HTTP (:8080) and Embedded FTP (:2121) start -> status -> stop cleanly', async () => {
      const httpBefore = await servicesEmbeddedHttpStatus();
      expect(httpBefore.ok).toBe(true);
      if (!httpBefore.ok) return;
      expect(httpBefore.data.running).toBe(false);
      expect(httpBefore.data.port).toBe(8080);

      const httpStarted = await servicesEmbeddedHttpControl(
        'start',
        'C:\\Users\\dev\\Sites\\docs\\public',
        8088,
        false,
      );
      expect(httpStarted.ok).toBe(true);
      if (httpStarted.ok) {
        expect(httpStarted.data.running).toBe(true);
        expect(httpStarted.data.port).toBe(8088);
        expect(httpStarted.data.url).toBe('http://127.0.0.1:8088');
        expect(httpStarted.data.directoryListing).toBe(false);
        expect(httpStarted.data.recentLogs.length).toBeGreaterThan(0);
      }

      const httpStatusRunning = await servicesEmbeddedHttpStatus();
      expect(httpStatusRunning.ok).toBe(true);
      if (httpStatusRunning.ok) {
        expect(httpStatusRunning.data.running).toBe(true);
      }

      const httpStopped = await servicesEmbeddedHttpControl('stop');
      expect(httpStopped.ok).toBe(true);
      if (httpStopped.ok) {
        expect(httpStopped.data.running).toBe(false);
      }

      // Embedded FTP (:2121)
      const ftpBefore = await servicesEmbeddedFtpStatus();
      expect(ftpBefore.ok).toBe(true);
      if (!ftpBefore.ok) return;
      expect(ftpBefore.data.running).toBe(false);
      expect(ftpBefore.data.port).toBe(2121);
      expect(ftpBefore.data.readOnly).toBe(true);

      const ftpStarted = await servicesEmbeddedFtpControl(
        'start',
        'C:\\Users\\dev\\Sites\\shop\\storage',
        2121,
        true,
      );
      expect(ftpStarted.ok).toBe(true);
      if (ftpStarted.ok) {
        expect(ftpStarted.data.running).toBe(true);
        expect(ftpStarted.data.url).toBe('ftp://127.0.0.1:2121');
        expect(ftpStarted.data.recentLogs.length).toBeGreaterThan(0);
      }

      const ftpStopped = await servicesEmbeddedFtpControl('stop');
      expect(ftpStopped.ok).toBe(true);
      if (ftpStopped.ok) {
        expect(ftpStopped.data.running).toBe(false);
      }
    });
  });

  describe('Domain B — Cloudflared Tunnels (33), APP_DEBUG Guard, DB Port Block, DPAPI Tokens & Print-Safe QR', () => {
    it('detects APP_DEBUG=true on shop.test, requires acknowledgeAppDebug, hard-blocks DB ports, protects DPAPI token, generates #0F1729/#FFFFFF SVG QR, and clears active sessions via Stop all tunnels', async () => {
      // 1. APP_DEBUG=true detected on shop.test
      const exposure = await networkCheckSiteExposure('http://shop.test', 'site-shop');
      expect(exposure.ok).toBe(true);
      if (!exposure.ok) return;
      expect(exposure.data.appDebugEnabled).toBe(true);
      expect(exposure.data.blockedDatabasePort).toBe(false);
      expect(exposure.data.recommendedExpiryMinutes).toBe(30);

      // Starting without acknowledgeAppDebug fails
      const unacked = await networkStartCloudflareTunnel({
        mode: 'quick',
        localUrl: 'http://shop.test',
        siteId: 'site-shop',
        siteDomain: 'shop.test',
        expiryMinutes: 120,
        acknowledgeAppDebug: false,
      });
      expect(unacked.ok).toBe(false);

      // 2. Hard-block database ports (3306, 5432, 27017, 6379)
      for (const dbPort of [3306, 5432, 27017, 6379]) {
        const dbCheck = await networkCheckSiteExposure(`http://127.0.0.1:${dbPort}`, null);
        expect(dbCheck.ok).toBe(true);
        if (dbCheck.ok) {
          expect(dbCheck.data.blockedDatabasePort).toBe(true);
          expect(dbCheck.data.blockedReason).toBeTruthy();
        }

        const blockedStart = await networkStartCloudflareTunnel({
          mode: 'quick',
          localUrl: `http://127.0.0.1:${dbPort}`,
          acknowledgeAppDebug: true,
        });
        expect(blockedStart.ok).toBe(false);
      }

      // 3. Save DPAPI Named Tunnel token without ever returning plaintext
      const secretToken = 'cf_zero_trust_secret_token_do_not_echo_99';
      const savedToken = await networkSaveTunnelToken('qa-named-profile', secretToken);
      expect(savedToken.ok).toBe(true);
      if (!savedToken.ok) return;
      expect(savedToken.data.profileName).toBe('qa-named-profile');
      expect(savedToken.data.storedViaDpapi).toBe(true);
      expect(JSON.stringify(savedToken.data)).not.toContain(secretToken);

      // 4. Start acknowledged Quick Tunnel on shop.test + Named Tunnel
      const quick = await networkStartCloudflareTunnel({
        mode: 'quick',
        localUrl: 'http://shop.test',
        siteId: 'site-shop',
        siteDomain: 'shop.test',
        expiryMinutes: 120,
        acknowledgeAppDebug: true,
      });
      expect(quick.ok).toBe(true);
      if (!quick.ok) return;
      expect(quick.data.state).toBe('active');
      expect(quick.data.appDebugWarning).toBe(true);
      expect(quick.data.publicUrl).toMatch(/^https:\/\/.+\.trycloudflare\.com$/);

      const named = await networkStartCloudflareTunnel({
        mode: 'named',
        localUrl: 'http://docs.test',
        siteId: 'site-docs',
        siteDomain: 'docs.test',
        tokenProfileName: 'qa-named-profile',
      });
      expect(named.ok).toBe(true);
      if (!named.ok) return;
      expect(named.data.state).toBe('active');
      expect(named.data.expiryMinutes).toBeNull();

      // 5. Generate print-safe monochrome SVG QR (#0F1729 on #FFFFFF, quiet zone >= 4)
      const qr = await networkGenerateQrSvg(quick.data.publicUrl!);
      expect(qr.ok).toBe(true);
      if (qr.ok) {
        expect(qr.data.svgMarkup).toContain('#0F1729');
        expect(qr.data.svgMarkup).toContain('#FFFFFF');
        expect(qr.data.quietZoneModules).toBeGreaterThanOrEqual(4);
        expect(qr.data.svgMarkup).not.toMatch(/<script/i);
      }

      // 6. Stream subscription + Stop all tunnels kill-switch clears all active sessions
      const receivedEvents: TunnelLogEvent[] = [];
      const sub = await networkTunnelStreamSubscribe(quick.data.id, (ev) => {
        receivedEvents.push(ev);
      });
      expect(sub.ok).toBe(true);

      const stoppedAll = await networkStopAllTunnels();
      expect(stoppedAll).toEqual({ ok: true, data: 2 });
      expect(receivedEvents.some((ev) => ev.state === 'stopped')).toBe(true);

      if (sub.ok) sub.data();

      const afterList = await networkListTunnels();
      expect(afterList.ok).toBe(true);
      if (afterList.ok) {
        const activeSessions = afterList.data.filter(
          (t) => t.state === 'active' || t.state === 'starting',
        );
        expect(activeSessions).toHaveLength(0);
      }
    });
  });

  describe('Domain C — Visual Hosts Separation, IPv6, Profiles CRUD, Flush DNS & Local DNS :53 NIC Snapshot (34)', () => {
    it('separates managed vs custom entries, toggles IPv6, manages Hosts Profiles, flushes DNS, and arms/restores Local DNS :53 NIC snapshot', async () => {
      // Managed vs Custom separation + IPv6 (::1) loopback expansion
      const saved = await networkSaveHostsEntries({
        managedEntries: [
          { ip: '127.0.0.1', hostname: 'shop.test' },
          { ip: '127.0.0.1', hostname: 'api.test' },
        ],
        customEntries: [{ ip: '127.0.0.1', hostname: 'localhost' }],
        includeIpv6Loopback: true,
        writeHostsEnabled: true,
      });
      expect(saved.ok).toBe(true);
      if (!saved.ok) return;
      expect(saved.data.applied).toBe(true);
      expect(saved.data.managedCount).toBe(4); // 2 IPv4 + 2 IPv6 ::1
      expect(saved.data.customCount).toBe(1);
      expect(
        saved.data.document.managedEntries.some(
          (e) => e.ip === '::1' && e.hostname === 'shop.test',
        ),
      ).toBe(true);
      expect(saved.data.document.customEntries).toEqual([
        { ip: '127.0.0.1', hostname: 'localhost' },
      ]);

      // Hosts Profiles CRUD + Apply
      const initialProfiles = await networkListHostsProfiles();
      expect(initialProfiles.ok).toBe(true);
      if (!initialProfiles.ok) return;
      const beforeCount = initialProfiles.data.length;

      const createdProfile = await networkSaveHostsProfile({
        name: 'QA Client Profile',
        description: 'Isolated checkout hosts',
        managedEntries: [{ ip: '127.0.0.1', hostname: 'checkout.test' }],
        customEntries: [{ ip: '127.0.0.1', hostname: 'localhost' }],
      });
      expect(createdProfile.ok).toBe(true);
      if (!createdProfile.ok) return;

      const applied = await networkApplyHostsProfile(createdProfile.data.id);
      expect(applied.ok).toBe(true);
      if (applied.ok) {
        expect(applied.data.applied).toBe(true);
        expect(applied.data.document.managedEntries).toEqual([
          { ip: '127.0.0.1', hostname: 'checkout.test' },
        ]);
      }

      const deleted = await networkDeleteHostsProfile(createdProfile.data.id);
      expect(deleted).toEqual({ ok: true, data: true });

      const afterDeleteProfiles = await networkListHostsProfiles();
      expect(afterDeleteProfiles.ok).toBe(true);
      if (afterDeleteProfiles.ok) {
        expect(afterDeleteProfiles.data).toHaveLength(beforeCount);
      }

      // Flush DNS
      const flushed = await networkFlushDns();
      expect(flushed.ok).toBe(true);
      if (flushed.ok) {
        expect(flushed.data.flushed).toBe(true);
      }

      // Local DNS :53 toggle arms NIC snapshot -> networkRestoreNicDns restores original adapters
      const dnsBefore = await networkDnsStatus();
      expect(dnsBefore.ok).toBe(true);
      if (!dnsBefore.ok) return;
      expect(dnsBefore.data.running).toBe(false);
      expect(dnsBefore.data.nicSnapshotArmed).toBe(false);

      const dnsEnabled = await networkToggleLocalDns(true, 'test', 53);
      expect(dnsEnabled.ok).toBe(true);
      if (!dnsEnabled.ok) return;
      expect(dnsEnabled.data.running).toBe(true);
      expect(dnsEnabled.data.nicSnapshotArmed).toBe(true);
      expect(dnsEnabled.data.nicSnapshotCapturedAt).toBeTruthy();
      expect(dnsEnabled.data.adapters[0]?.ipv4Servers[0]).toBe('127.0.0.1');

      const restored = await networkRestoreNicDns();
      expect(restored.ok).toBe(true);
      if (restored.ok) {
        expect(restored.data.running).toBe(false);
        expect(restored.data.nicSnapshotArmed).toBe(false);
        expect(restored.data.adapters[0]?.ipv4Servers).not.toContain('127.0.0.1');
      }
    });
  });

  describe('Domain D — DPAPI Proxy Secrets, Latency Probe, Site Certs, Root CA Export & 6-Runtime Trust Matrix (35)', () => {
    it('saves DPAPI proxy emitting <YOUR_PROXY_PASSWORD> placeholder (zero plaintext), preserves secret when omitted, clears when clearCredentials=true, probes latency, renews certs, exports .crt only, and re-trusts 6 runtimes', async () => {
      const secretPassword = 'SuperSecretCorpProxyPass!42';

      // 1. Save authenticated proxy -> MUST emit <YOUR_PROXY_PASSWORD> and NEVER plaintext
      const saved = await networkSaveProxyConfig({
        httpProxyUrl: 'http://proxy.corp.local:8080',
        socks5ProxyUrl: 'socks5://127.0.0.1:1080',
        noProxy: 'localhost,127.0.0.1,::1,.test',
        proxyAuthEnabled: true,
        username: 'corp-dev',
        password: secretPassword,
        clearCredentials: false,
      });
      expect(saved.ok).toBe(true);
      if (!saved.ok) return;
      expect(saved.data.hasStoredCredentials).toBe(true);
      expect(saved.data.storedViaDpapi).toBe(true);
      expect(JSON.stringify(saved.data)).not.toContain(secretPassword);
      expect(saved.data.powershellSnippet).toContain('<YOUR_PROXY_PASSWORD>');
      expect(saved.data.powershellSnippet).not.toContain(secretPassword);

      // 2. Saving again with password omitted preserves existing DPAPI secret
      const preserved = await networkSaveProxyConfig({
        httpProxyUrl: 'http://proxy.corp.local:8080',
        socks5ProxyUrl: 'socks5://127.0.0.1:1080',
        noProxy: 'localhost,127.0.0.1,::1,.test,.internal',
        proxyAuthEnabled: true,
        username: 'corp-dev',
        password: null,
        clearCredentials: false,
      });
      expect(preserved.ok).toBe(true);
      if (preserved.ok) {
        expect(preserved.data.hasStoredCredentials).toBe(true);
        expect(preserved.data.storedViaDpapi).toBe(true);
        expect(preserved.data.noProxy).toContain('.internal');
      }

      // 3. Test proxy latency
      const latency = await networkTestProxyLatency('https://cloudflare.com/cdn-cgi/trace');
      expect(latency.ok).toBe(true);
      if (latency.ok) {
        expect(latency.data.reachable).toBe(true);
        expect(latency.data.latencyMs).toBeGreaterThan(0);
        expect(latency.data.statusCode).toBe(200);
        expect(latency.data.proxySummary).toContain('http://proxy.corp.local:8080');
      }

      // 4. Clear stored credentials cleanly
      const cleared = await networkSaveProxyConfig({
        httpProxyUrl: 'http://proxy.corp.local:8080',
        socks5ProxyUrl: '',
        noProxy: 'localhost,127.0.0.1,::1,.test',
        proxyAuthEnabled: false,
        username: null,
        password: null,
        clearCredentials: true,
      });
      expect(cleared.ok).toBe(true);
      if (cleared.ok) {
        expect(cleared.data.hasStoredCredentials).toBe(false);
        expect(cleared.data.storedViaDpapi).toBe(false);
        expect(cleared.data.username).toBe('');
      }

      const reloadedProxy = await networkGetProxyConfig();
      expect(reloadedProxy.ok).toBe(true);
      if (reloadedProxy.ok) {
        expect(reloadedProxy.data.hasStoredCredentials).toBe(false);
      }

      // 5. List site certs & batch renew all
      const certsBefore = await networkListSiteCerts();
      expect(certsBefore.ok).toBe(true);
      if (!certsBefore.ok) return;
      expect(certsBefore.data.length).toBeGreaterThanOrEqual(4);
      expect(certsBefore.data.some((c) => c.isExpiringSoon)).toBe(true);

      const renewed = await networkReissueSiteCerts();
      expect(renewed.ok).toBe(true);
      if (renewed.ok) {
        expect(renewed.data.renewedCount).toBe(certsBefore.data.length);
        expect(renewed.data.failedDomains).toEqual([]);
        expect(renewed.data.certs.every((c) => !c.isExpiringSoon)).toBe(true);
      }

      // 6. Export Root CA exports .crt ONLY (NEVER .key)
      const exported = await networkExportRootCa('C:\\Users\\dev\\Downloads');
      expect(exported.ok).toBe(true);
      if (exported.ok) {
        expect(exported.data.exportedPath).toMatch(/MyEnv-Root-CA\.crt$/);
        expect(exported.data.exportedPath).not.toMatch(/\.key$/i);
        expect(exported.data.sourcePath).toMatch(/\.crt$/);
        expect(exported.data.sha256Thumbprint).toMatch(/^[0-9a-f]{64}$/);
      }

      // 7. Re-trust all runtimes returns exact 6-runtime matrix
      const retrust = await networkRetrustAllRuntimes();
      expect(retrust.ok).toBe(true);
      if (retrust.ok) {
        expect(retrust.data.matrix.rootCaExists).toBe(true);
        expect(retrust.data.matrix.runtimes).toHaveLength(6);
        const runtimeIds = retrust.data.matrix.runtimes.map((r) => r.runtime).sort();
        expect(runtimeIds).toEqual([
          'firefox_enterprise_roots',
          'git_ssl_cainfo',
          'node_extra_ca_certs',
          'php_openssl_cafile',
          'python_ssl_cert_file',
          'windows_root',
        ]);
        expect(retrust.data.matrix.runtimes.every((r) => r.state === 'trusted')).toBe(true);
      }
    });
  });

  describe('Mocked Tauri Desktop Runtime — Full 33-Command Invocation & Parameter Casing Parity', () => {
    beforeEach(() => {
      setTauriDesktopRuntime(true);
    });

    it('invokes all 33 Phase 4 commands with exact Rust command names and camelCase argument keys', async () => {
      expect(isTauriRuntime()).toBe(true);

      const mockTool = { id: 'cloudflared', name: 'Cloudflare Tunnel' } as BundledToolStatus;
      const mockMod = { id: 'custom-1', label: 'Relay' } as CustomModuleRecord;
      const mockModCtrl = {
        module: mockMod,
        action: 'start',
        message: 'ok',
      } as CustomModuleControlResult;
      const mockHttp = { running: true, port: 8080 } as EmbeddedHttpStatus;
      const mockFtp = { running: true, port: 2121 } as EmbeddedFtpStatus;
      const mockTunnel = { id: 'tun-1', mode: 'quick', state: 'active' } as TunnelSessionRecord;
      const mockExposure = {
        localUrl: 'http://127.0.0.1:80',
        targetPort: 80,
      } as TunnelExposureCheck;
      const mockQr = {
        content: 'https://a.trycloudflare.com',
        svgMarkup: '<svg/>',
        moduleCount: 21,
        quietZoneModules: 4,
      } as QrSvgResult;
      const mockToken = {
        profileName: 'prod',
        storedViaDpapi: true,
        updatedAtUtc: '2026-12-11T00:00:00Z',
      } as SavedTunnelTokenInfo;
      const mockHostsSave = { applied: true, pendingElevation: false } as HostsSaveResult;
      const mockHostsProfile = { id: 'prof-1', name: 'Default' } as HostsProfileRecord;
      const mockFlush = {
        flushed: true,
        method: 'ipconfig.exe /flushdns',
        message: 'ok',
      } as FlushDnsResult;
      const mockDns = { running: true, port: 53, tld: 'test' } as EmbeddedDnsStatus;
      const mockProxy = { httpProxyUrl: 'http://127.0.0.1:8888' } as ProxyConfigView;
      const mockLatency = { reachable: true, latencyMs: 22 } as ProxyLatencyResult;
      const mockCert = { domain: 'shop.test' } as SiteCertInventoryItem;
      const mockRenew = {
        renewedCount: 1,
        failedDomains: [],
        certs: [mockCert],
        message: 'ok',
      } as RenewAllCertsResult;
      const mockExport = {
        sourcePath: 'a.crt',
        exportedPath: 'b.crt',
        sha256Thumbprint: 'a'.repeat(64),
        message: 'ok',
      } as RootCaExportResult;
      const mockRetrust = {
        updatedRuntimes: [],
        pendingElevationRuntimes: [],
      } as unknown as RetrustRuntimesResult;

      const upsertModReq: UpsertCustomModuleRequest = {
        label: 'Relay',
        category: 'custom',
        runMode: 'daemon',
        isTray: true,
        executable: 'C:\\MyEnv\\tools\\relay.exe',
        args: ['--port', '4242'],
      };
      const startTunnelReq: StartTunnelRequest = {
        mode: 'quick',
        localUrl: 'http://127.0.0.1:8080',
        expiryMinutes: 120,
        acknowledgeAppDebug: true,
      };
      const saveHostsReq: SaveHostsRequest = {
        managedEntries: [{ ip: '127.0.0.1', hostname: 'shop.test' }],
        customEntries: [{ ip: '127.0.0.1', hostname: 'localhost' }],
        includeIpv6Loopback: true,
        writeHostsEnabled: true,
      };
      const saveProfileReq: SaveHostsProfileRequest = {
        name: 'Default',
        description: 'Dev',
        managedEntries: [{ ip: '127.0.0.1', hostname: 'shop.test' }],
        customEntries: [],
      };
      const saveProxyReq: SaveProxyConfigRequest = {
        httpProxyUrl: 'http://127.0.0.1:8888',
        socks5ProxyUrl: '',
        noProxy: 'localhost,127.0.0.1,.test',
        proxyAuthEnabled: true,
        username: 'dev',
        password: 'pw',
        clearCredentials: false,
      };

      // 32 standard invokeCommand wrappers
      const standardInvocations: Array<{
        run: () => Promise<unknown>;
        cmd: string;
        args: Record<string, unknown> | undefined;
        result: unknown;
      }> = [
        // Domain A (9)
        {
          run: () => servicesListBundledTools(),
          cmd: 'services_list_bundled_tools',
          args: undefined,
          result: [mockTool],
        },
        {
          run: () => servicesListCustomModules(),
          cmd: 'services_list_custom_modules',
          args: undefined,
          result: [mockMod],
        },
        {
          run: () => servicesUpsertCustomModule(upsertModReq),
          cmd: 'services_upsert_custom_module',
          args: { request: upsertModReq },
          result: mockMod,
        },
        {
          run: () => servicesDeleteCustomModule('custom-1'),
          cmd: 'services_delete_custom_module',
          args: { moduleId: 'custom-1' },
          result: true,
        },
        {
          run: () => servicesControlCustomModule('custom-1', 'start'),
          cmd: 'services_control_custom_module',
          args: { moduleId: 'custom-1', action: 'start' },
          result: mockModCtrl,
        },
        {
          run: () => servicesEmbeddedHttpStatus(),
          cmd: 'services_embedded_http_status',
          args: undefined,
          result: mockHttp,
        },
        {
          run: () => servicesEmbeddedHttpControl('start', 'C:\\Sites', 8080, true),
          cmd: 'services_embedded_http_control',
          args: { action: 'start', rootDir: 'C:\\Sites', port: 8080, directoryListing: true },
          result: mockHttp,
        },
        {
          run: () => servicesEmbeddedFtpStatus(),
          cmd: 'services_embedded_ftp_status',
          args: undefined,
          result: mockFtp,
        },
        {
          run: () => servicesEmbeddedFtpControl('start', 'C:\\Sites', 2121, true),
          cmd: 'services_embedded_ftp_control',
          args: { action: 'start', rootDir: 'C:\\Sites', port: 2121, readOnly: true },
          result: mockFtp,
        },
        // Domain B (7 standard + 1 Channel below = 8)
        {
          run: () => networkListTunnels(),
          cmd: 'network_list_tunnels',
          args: undefined,
          result: [mockTunnel],
        },
        {
          run: () => networkCheckSiteExposure('http://127.0.0.1:80', 'site-shop'),
          cmd: 'network_check_site_exposure',
          args: { siteId: 'site-shop', localUrl: 'http://127.0.0.1:80' },
          result: mockExposure,
        },
        {
          run: () => networkStartCloudflareTunnel(startTunnelReq),
          cmd: 'network_start_cloudflare_tunnel',
          args: { request: startTunnelReq },
          result: mockTunnel,
        },
        {
          run: () => networkStopTunnel('tun-1'),
          cmd: 'network_stop_tunnel',
          args: { sessionId: 'tun-1' },
          result: mockTunnel,
        },
        {
          run: () => networkStopAllTunnels(),
          cmd: 'network_stop_all_tunnels',
          args: undefined,
          result: 1,
        },
        {
          run: () => networkGenerateQrSvg('https://a.trycloudflare.com'),
          cmd: 'network_generate_qr_svg',
          args: { content: 'https://a.trycloudflare.com' },
          result: mockQr,
        },
        {
          run: () => networkSaveTunnelToken('prod', 'tok-123'),
          cmd: 'network_save_tunnel_token',
          args: { profileName: 'prod', token: 'tok-123' },
          result: mockToken,
        },
        // Domain C (9)
        {
          run: () => networkSaveHostsEntries(saveHostsReq),
          cmd: 'network_save_hosts_entries',
          args: { request: saveHostsReq },
          result: mockHostsSave,
        },
        {
          run: () => networkListHostsProfiles(),
          cmd: 'network_list_hosts_profiles',
          args: undefined,
          result: [mockHostsProfile],
        },
        {
          run: () => networkSaveHostsProfile(saveProfileReq),
          cmd: 'network_save_hosts_profile',
          args: { request: saveProfileReq },
          result: mockHostsProfile,
        },
        {
          run: () => networkApplyHostsProfile('prof-1'),
          cmd: 'network_apply_hosts_profile',
          args: { profileId: 'prof-1' },
          result: mockHostsSave,
        },
        {
          run: () => networkDeleteHostsProfile('prof-1'),
          cmd: 'network_delete_hosts_profile',
          args: { profileId: 'prof-1' },
          result: true,
        },
        {
          run: () => networkFlushDns(),
          cmd: 'network_flush_dns',
          args: undefined,
          result: mockFlush,
        },
        {
          run: () => networkDnsStatus(),
          cmd: 'network_dns_status',
          args: undefined,
          result: mockDns,
        },
        {
          run: () => networkToggleLocalDns(true, 'test', 53),
          cmd: 'network_toggle_local_dns',
          args: { enabled: true, tld: 'test', port: 53 },
          result: mockDns,
        },
        {
          run: () => networkRestoreNicDns(),
          cmd: 'network_restore_nic_dns',
          args: undefined,
          result: mockDns,
        },
        // Domain D (7)
        {
          run: () => networkGetProxyConfig(),
          cmd: 'network_get_proxy_config',
          args: undefined,
          result: mockProxy,
        },
        {
          run: () => networkSaveProxyConfig(saveProxyReq),
          cmd: 'network_save_proxy_config',
          args: { request: saveProxyReq },
          result: mockProxy,
        },
        {
          run: () => networkTestProxyLatency('https://cloudflare.com/cdn-cgi/trace'),
          cmd: 'network_test_proxy_latency',
          args: { targetUrl: 'https://cloudflare.com/cdn-cgi/trace' },
          result: mockLatency,
        },
        {
          run: () => networkListSiteCerts(),
          cmd: 'network_list_site_certs',
          args: undefined,
          result: [mockCert],
        },
        {
          run: () => networkReissueSiteCerts(['shop.test']),
          cmd: 'network_reissue_site_certs',
          args: { domains: ['shop.test'] },
          result: mockRenew,
        },
        {
          run: () => networkExportRootCa('C:\\Exports'),
          cmd: 'network_export_root_ca',
          args: { destinationDir: 'C:\\Exports' },
          result: mockExport,
        },
        {
          run: () => networkRetrustAllRuntimes(),
          cmd: 'network_retrust_all_runtimes',
          args: undefined,
          result: mockRetrust,
        },
      ];

      expect(standardInvocations).toHaveLength(32);

      for (const spec of standardInvocations) {
        mockInvoke.mockResolvedValueOnce(spec.result);
        const res = await spec.run();
        expect(res).toEqual({ ok: true, data: spec.result });
        expect(mockInvoke).toHaveBeenLastCalledWith(spec.cmd, spec.args);
      }

      // 33rd command: network_tunnel_stream_subscribe using Tauri v2 Channel
      let capturedChannel: MockChannel<TunnelLogEvent> | null = null;
      mockInvoke.mockImplementationOnce(
        (_cmd: string, args: { sessionId: string; onEvent: MockChannel<TunnelLogEvent> }) => {
          capturedChannel = args.onEvent;
          return Promise.resolve(undefined);
        },
      );

      const received: TunnelLogEvent[] = [];
      const subRes = await networkTunnelStreamSubscribe('tun-1', (event) => {
        received.push(event);
      });
      expect(subRes.ok).toBe(true);
      expect(mockInvoke).toHaveBeenLastCalledWith('network_tunnel_stream_subscribe', {
        sessionId: 'tun-1',
        onEvent: expect.any(MockChannel),
      });

      const sampleEvent: TunnelLogEvent = {
        sessionId: 'tun-1',
        timestampUtc: '2026-12-11T00:00:00Z',
        stream: 'stdout',
        line: 'Connected https://amber.trycloudflare.com',
        publicUrl: 'https://amber.trycloudflare.com',
        state: 'active',
      };
      capturedChannel!.onmessage?.(sampleEvent);
      expect(received).toEqual([sampleEvent]);

      if (subRes.ok) subRes.data();
      capturedChannel!.onmessage?.({ ...sampleEvent, line: 'after-unsub' });
      expect(received).toHaveLength(1);

      expect(mockInvoke).toHaveBeenCalledTimes(33);
    });

    it('propagates structured MyEnvError from Rust Phase 4 commands without losing error codes', async () => {
      const shellErr: MyEnvError = {
        code: 'ERR_SHELL_INVOCATION_FORBIDDEN',
        message: 'Shell wrapper cmd.exe is strictly forbidden.',
        remediation_hint: 'Pass direct executable binary and args[].',
      };
      mockInvoke.mockRejectedValueOnce(shellErr);

      const res = await servicesUpsertCustomModule({
        label: 'Bad',
        category: 'custom',
        runMode: 'oneshot',
        isTray: false,
        executable: 'cmd.exe',
        args: ['/c', 'dir'],
      });
      expect(res).toEqual({ ok: false, error: shellErr });
    });
  });
});
