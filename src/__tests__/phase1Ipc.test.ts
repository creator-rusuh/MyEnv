import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as ipcBarrel from '@/lib/ipc';
import {
  isTauriRuntime,
  type MyEnvError,
} from '@/lib/ipc';
import {
  PHASE1_IPC_COMMANDS,
  ensureRootCa,
  getCaTrustMatrix,
  getHelperStatus,
  getPortRegistry,
  inspectLivePorts,
  issueSiteCert,
  listHostsDocument,
  listNicDnsAdapters,
  listSupervisedProcesses,
  verifyFileSha256,
  type CaRuntimeId,
  type CaTrustMatrix,
  type ChecksumReport,
  type HelperStatus,
  type HostsDocument,
  type LivePortOwner,
  type NicDnsAdapter,
  type PortAllocation,
  type RootCaInfo,
  type SiteCertInfo,
  type SupervisedProcessInfo,
} from '@/lib/phase1Ipc';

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

describe('Phase 1 Typed IPC Adapters', () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    setTauriDesktopRuntime(false);
  });

  afterEach(() => {
    setTauriDesktopRuntime(false);
  });

  describe('re-export barrel (src/lib/ipc.ts)', () => {
    it('re-exports all 10 Phase 1 typed IPC wrappers without dropping existing exports', () => {
      expect(ipcBarrel.getPortRegistry).toBe(getPortRegistry);
      expect(ipcBarrel.inspectLivePorts).toBe(inspectLivePorts);
      expect(ipcBarrel.getHelperStatus).toBe(getHelperStatus);
      expect(ipcBarrel.listHostsDocument).toBe(listHostsDocument);
      expect(ipcBarrel.getCaTrustMatrix).toBe(getCaTrustMatrix);
      expect(ipcBarrel.ensureRootCa).toBe(ensureRootCa);
      expect(ipcBarrel.issueSiteCert).toBe(issueSiteCert);
      expect(ipcBarrel.listNicDnsAdapters).toBe(listNicDnsAdapters);
      expect(ipcBarrel.listSupervisedProcesses).toBe(listSupervisedProcesses);
      expect(ipcBarrel.verifyFileSha256).toBe(verifyFileSha256);

      // Existing Phase 0 exports remain intact
      expect(typeof ipcBarrel.invokeCommand).toBe('function');
      expect(typeof ipcBarrel.isTauriRuntime).toBe('function');
      expect(typeof ipcBarrel.isMyEnvError).toBe('function');
      expect(typeof ipcBarrel.normalizeMyEnvError).toBe('function');
      expect(typeof ipcBarrel.minimizeWindow).toBe('function');
      expect(typeof ipcBarrel.toggleMaximizeWindow).toBe('function');
      expect(typeof ipcBarrel.closeWindowToTray).toBe('function');
    });
  });

  describe('browser-preview fallback mode', () => {
    it('returns deterministic port registry aligned with Rust v1 defaults and PHP Xdebug band', async () => {
      expect(isTauriRuntime()).toBe(false);

      const result = await getPortRegistry();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      const mysql = result.data.find((entry) => entry.port === 3306);
      const mariadb = result.data.find((entry) => entry.port === 3307);
      const mcpServer = result.data.find((entry) => entry.port === 7685);
      const mailpitSmtp = result.data.find((entry) => entry.port === 1025);
      const mailpitUi = result.data.find((entry) => entry.port === 8025);
      const phpXdebug = result.data.find((entry) => entry.ownerId === 'php-8.4-xdebug');

      expect(mysql).toMatchObject({
        port: 3306,
        protocol: 'tcp',
        ownerKind: 'builtin_service',
        ownerId: 'mysql',
        bandTag: 'core',
        isLocked: false,
      });
      expect(mariadb).toMatchObject({
        port: 3307,
        protocol: 'tcp',
        ownerKind: 'builtin_service',
        ownerId: 'mariadb',
        bandTag: 'core',
        isLocked: false,
      });
      expect(mcpServer).toMatchObject({
        port: 7685,
        protocol: 'tcp',
        ownerKind: 'internal_daemon',
        ownerId: 'mcp_server',
        bandTag: 'core',
        isLocked: true,
      });
      expect(mailpitSmtp).toMatchObject({
        port: 1025,
        protocol: 'tcp',
        ownerKind: 'builtin_service',
        ownerId: 'mailpit',
        bandTag: 'core',
        isLocked: true,
      });
      expect(mailpitUi).toMatchObject({
        port: 8025,
        protocol: 'tcp',
        ownerKind: 'builtin_service',
        ownerId: 'mailpit',
        bandTag: 'core',
        isLocked: true,
      });
      expect(phpXdebug).toMatchObject({
        port: 9600,
        protocol: 'tcp',
        ownerKind: 'php_xdebug_pool',
        ownerId: 'php-8.4-xdebug',
        bandTag: 'php_xdebug',
        isLocked: false,
      });
      expect(phpXdebug?.port).toBeGreaterThanOrEqual(9600);
      expect(phpXdebug?.port).toBeLessThanOrEqual(9699);
      expect(result.data.some((entry) => entry.port === 9003)).toBe(false);

      for (const allocation of result.data) {
        expect(allocation.port).toBeGreaterThan(0);
        expect(allocation.updatedAt).toMatch(/^\d{4}-\d{2}-\d{2}T/);
      }

      // Mutating returned array does not pollute subsequent preview calls
      result.data.pop();
      const second = await getPortRegistry();
      expect(second.ok).toBe(true);
      if (second.ok) {
        expect(second.data.length).toBeGreaterThan(result.data.length);
      }
      expect(mockInvoke).not.toHaveBeenCalled();
    });

    it('inspects live ports with 64-bit decimal string startTimeNs and PID 4 HTTP.sys metadata in preview mode', async () => {
      const result = await inspectLivePorts();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data.length).toBeGreaterThan(0);
      const port80 = result.data.find((item) => item.port === 80);
      expect(port80).toBeDefined();
      expect(port80).toMatchObject({
        port: 80,
        protocol: 'tcp',
        localAddr: '127.0.0.1',
        startTimeNs: '13440000000123456789',
        isPid4HttpSys: false,
        httpSysSuspects: [],
      });
      expect(typeof port80?.startTimeNs).toBe('string');
      expect(port80?.startTimeNs).toMatch(/^\d+$/);
      expect(BigInt(port80!.startTimeNs)).toBeGreaterThan(BigInt(Number.MAX_SAFE_INTEGER));
      expect(port80?.pid).toBeGreaterThan(0);

      const pid4 = result.data.find((item) => item.pid === 4);
      expect(pid4).toMatchObject({
        pid: 4,
        processName: 'System (HTTP.sys)',
        startTimeNs: '0',
        exePath: null,
        isPid4HttpSys: true,
      });
    });

    it('returns HelperStatus with named pipe, SID, secret, and mode summary', async () => {
      const result = await getHelperStatus();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data).toMatchObject({
        daemonRunning: true,
        secretConfigured: true,
      });
      expect(result.data.pipeName).toContain('myenv-helper');
      expect(result.data.currentSid).toMatch(/^S-1-5-/);
      expect(result.data.modeSummary.length).toBeGreaterThan(0);
    });

    it('returns HostsDocument with managed .test entries, custom entries, and rawLineCount', async () => {
      const result = await listHostsDocument();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data.managedEntries.some((e) => e.hostname === 'shop.test')).toBe(true);
      expect(result.data.customEntries.some((e) => e.hostname === 'localhost')).toBe(true);
      expect(result.data.rawLineCount).toBeGreaterThanOrEqual(
        result.data.managedEntries.length + result.data.customEntries.length,
      );
    });

    it('returns CaTrustMatrix covering all 6 expected runtimes', async () => {
      const result = await getCaTrustMatrix();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data.rootCaExists).toBe(true);
      expect(result.data.rootCaPath).toMatch(/[\\/]ca[\\/]MyEnv-Root-CA\.crt$/);
      expect(result.data.rootCaSha256).toMatch(/^[0-9a-f]{64}$/);
      expect(result.data.checkedAtUtc).toMatch(/^\d{4}-\d{2}-\d{2}T/);
      expect(result.data.runtimes).toHaveLength(6);

      const expectedRuntimes: CaRuntimeId[] = [
        'windows_root',
        'firefox_enterprise_roots',
        'node_extra_ca_certs',
        'php_openssl_cafile',
        'git_ssl_cainfo',
        'python_ssl_cert_file',
      ];
      expect(result.data.runtimes.map((r) => r.runtime)).toEqual(expectedRuntimes);
    });

    it('returns RootCaInfo with ca/MyEnv-Root-CA.{crt,key}, thumbprint, CN, and expiry', async () => {
      const result = await ensureRootCa();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data.certPath).toMatch(/[\\/]ca[\\/]MyEnv-Root-CA\.crt$/);
      expect(result.data.keyPath).toMatch(/[\\/]ca[\\/]MyEnv-Root-CA\.key$/);
      expect(result.data.sha256Thumbprint).toMatch(/^[0-9a-f]{64}$/);
      expect(result.data.subjectCn).toContain('MyEnv');
      expect(result.data.notAfterUtc).toMatch(/^\d{4}-\d{2}-\d{2}T/);
    });

    it('issues deterministic SiteCertInfo with .crt/.key paths, auto-added *.domain wildcard SAN, and rejects empty domain', async () => {
      const first = await issueSiteCert({
        domain: 'shop.test',
        extraSans: ['www.shop.test', 'shop.test', '*.shop.test', 'api.shop.test'],
      });
      const second = await issueSiteCert({
        domain: 'SHOP.TEST',
        extraSans: ['www.shop.test', 'api.shop.test'],
      });

      expect(first.ok).toBe(true);
      expect(second.ok).toBe(true);
      if (!first.ok || !second.ok) return;

      expect(first.data.domain).toBe('shop.test');
      expect(first.data.sans).toEqual([
        'shop.test',
        '*.shop.test',
        'www.shop.test',
        'api.shop.test',
      ]);
      expect(first.data.sha256Thumbprint).toMatch(/^[0-9a-f]{64}$/);
      expect(first.data.sha256Thumbprint).toBe(second.data.sha256Thumbprint);
      expect(first.data.certPath).toMatch(/[\\/]sites[\\/]shop\.test\.crt$/);
      expect(first.data.keyPath).toMatch(/[\\/]sites[\\/]shop\.test\.key$/);

      const minimal = await issueSiteCert({ domain: 'docs.test' });
      expect(minimal.ok).toBe(true);
      if (minimal.ok) {
        expect(minimal.data.sans).toEqual(['docs.test', '*.docs.test']);
        expect(minimal.data.certPath).toMatch(/[\\/]sites[\\/]docs\.test\.crt$/);
      }

      const ipLiteral = await issueSiteCert({ domain: '127.0.0.1' });
      expect(ipLiteral.ok).toBe(true);
      if (ipLiteral.ok) {
        expect(ipLiteral.data.sans).toEqual(['127.0.0.1']);
      }

      const invalid = await issueSiteCert({ domain: '   ' });
      expect(invalid.ok).toBe(false);
      if (!invalid.ok) {
        expect(invalid.error.code).toBe('ERR_VHOST_INVALID');
      }
    });

    it('lists NicDnsAdapter entries with IPv4 servers and DHCP flags', async () => {
      const result = await listNicDnsAdapters();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data.length).toBeGreaterThan(0);
      for (const adapter of result.data) {
        expect(adapter.interfaceAlias.length).toBeGreaterThan(0);
        expect(Array.isArray(adapter.ipv4Servers)).toBe(true);
        expect(typeof adapter.dhcpEnabled).toBe('boolean');
      }
    });

    it('lists SupervisedProcessInfo entries for core supervised runtimes', async () => {
      const result = await listSupervisedProcesses();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      expect(result.data.length).toBeGreaterThan(0);
      expect(result.data.some((proc) => proc.id === 'mysql' && proc.running)).toBe(true);
      expect(result.data.some((proc) => proc.id === 'mariadb' && proc.running)).toBe(true);
      for (const proc of result.data) {
        expect(proc.pid).toBeGreaterThan(0);
        expect(proc.executable).toMatch(/\.exe$/i);
        expect(proc.memoryBytes).toBeGreaterThan(0);
        expect(proc.startedAtUtc).toMatch(/^\d{4}-\d{2}-\d{2}T/);
      }
    });

    it('validates 64-char hex digests in verifyFileSha256 and rejects invalid checksum strings with ERR_CHECKSUM_MISMATCH', async () => {
      const validHexUpper = 'A1B2C3D4'.repeat(8);
      const okResult = await verifyFileSha256({
        filePath: 'C:\\MyEnv\\downloads\\php-8.4.5.zip',
        expectedSha256: validHexUpper,
      });

      expect(okResult.ok).toBe(true);
      if (okResult.ok) {
        expect(okResult.data).toEqual({
          verified: true,
          actualSha256: validHexUpper.toLowerCase(),
          bytesRead: 4_194_304,
        });
      }

      const invalidChecksums = [
        '',
        'not-a-sha256',
        'a'.repeat(63),
        'a'.repeat(65),
        'g'.repeat(64),
        `sha256:${'a'.repeat(64)}`,
      ];

      for (const expectedSha256 of invalidChecksums) {
        const failed = await verifyFileSha256({
          filePath: 'C:\\MyEnv\\downloads\\php-8.4.5.zip',
          expectedSha256,
        });
        expect(failed.ok).toBe(false);
        if (!failed.ok) {
          expect(failed.error.code).toBe('ERR_CHECKSUM_MISMATCH');
          expect(failed.error.remediation_hint).toBeTruthy();
        }
      }
    });
  });

  describe('mocked Tauri desktop runtime', () => {
    beforeEach(() => {
      setTauriDesktopRuntime(true);
    });

    it('invokes all 10 exact Phase 1 Tauri command names with camelCase arguments', async () => {
      expect(isTauriRuntime()).toBe(true);

      const portRegistryPayload: PortAllocation[] = [
        {
          port: 3306,
          protocol: 'tcp',
          ownerKind: 'builtin_service',
          ownerId: 'mysql',
          bandTag: 'core',
          isLocked: false,
          updatedAt: '2026-12-09T08:30:00Z',
        },
      ];
      mockInvoke.mockResolvedValueOnce(portRegistryPayload);
      const r1 = await getPortRegistry();
      expect(r1).toEqual({ ok: true, data: portRegistryPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith(
        PHASE1_IPC_COMMANDS.dashboardGetPortRegistry,
        undefined,
      );

      const livePortsPayload: LivePortOwner[] = [
        {
          port: 80,
          protocol: 'tcp',
          localAddr: '0.0.0.0',
          pid: 4,
          processName: 'System (HTTP.sys)',
          startTimeNs: '0',
          exePath: null,
          isPid4HttpSys: true,
          httpSysSuspects: ['W3SVC'],
        },
      ];
      mockInvoke.mockResolvedValueOnce(livePortsPayload);
      const r2 = await inspectLivePorts();
      expect(r2).toEqual({ ok: true, data: livePortsPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith(
        'dashboard_inspect_live_ports',
        undefined,
      );

      const helperPayload: HelperStatus = {
        daemonRunning: true,
        pipeName: '\\\\.\\pipe\\myenv-helper-v1',
        currentSid: 'S-1-5-21-123-456-789-1001',
        secretConfigured: true,
        modeSummary: 'Helper daemon connected',
      };
      mockInvoke.mockResolvedValueOnce(helperPayload);
      const r3 = await getHelperStatus();
      expect(r3).toEqual({ ok: true, data: helperPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('helper_get_status', undefined);

      const hostsPayload: HostsDocument = {
        managedEntries: [{ ip: '127.0.0.1', hostname: 'shop.test' }],
        customEntries: [],
        rawLineCount: 12,
      };
      mockInvoke.mockResolvedValueOnce(hostsPayload);
      const r4 = await listHostsDocument();
      expect(r4).toEqual({ ok: true, data: hostsPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('network_list_hosts', undefined);

      const caMatrixPayload: CaTrustMatrix = {
        rootCaExists: true,
        rootCaPath: 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.crt',
        rootCaSha256: 'b'.repeat(64),
        checkedAtUtc: '2026-12-09T08:30:00Z',
        runtimes: [
          {
            runtime: 'windows_root',
            displayName: 'Windows Root',
            state: 'trusted',
            detail: 'OK',
          },
        ],
      };
      mockInvoke.mockResolvedValueOnce(caMatrixPayload);
      const r5 = await getCaTrustMatrix();
      expect(r5).toEqual({ ok: true, data: caMatrixPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith(
        'network_get_ca_trust_matrix',
        undefined,
      );

      const rootCaPayload: RootCaInfo = {
        certPath: 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.crt',
        keyPath: 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.key',
        sha256Thumbprint: 'c'.repeat(64),
        subjectCn: 'MyEnv Local Development Root CA',
        notAfterUtc: '2036-12-09T08:30:00Z',
      };
      mockInvoke.mockResolvedValueOnce(rootCaPayload);
      const r6 = await ensureRootCa();
      expect(r6).toEqual({ ok: true, data: rootCaPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('network_ensure_root_ca', undefined);

      const siteCertPayload: SiteCertInfo = {
        domain: 'api.test',
        certPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\api.test.crt',
        keyPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\api.test.key',
        sans: ['api.test', '*.api.test', 'v1.api.test'],
        sha256Thumbprint: 'd'.repeat(64),
        notAfterUtc: '2028-12-09T08:30:00Z',
      };
      mockInvoke.mockResolvedValueOnce(siteCertPayload);
      const r7 = await issueSiteCert({
        domain: 'api.test',
        extraSans: ['v1.api.test'],
      });
      expect(r7).toEqual({ ok: true, data: siteCertPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('network_issue_site_cert', {
        domain: 'api.test',
        extraSans: ['v1.api.test'],
      });

      const nicDnsPayload: NicDnsAdapter[] = [
        {
          interfaceAlias: 'Ethernet',
          ipv4Servers: ['127.0.0.1'],
          dhcpEnabled: false,
        },
      ];
      mockInvoke.mockResolvedValueOnce(nicDnsPayload);
      const r8 = await listNicDnsAdapters();
      expect(r8).toEqual({ ok: true, data: nicDnsPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('network_list_nic_dns', undefined);

      const processesPayload: SupervisedProcessInfo[] = [
        {
          id: 'nginx',
          pid: 5100,
          executable: 'C:\\MyEnv\\bin\\nginx\\nginx.exe',
          running: true,
          cpuPercent: 0.3,
          memoryBytes: 15_000_000,
          startedAtUtc: '2026-12-09T08:30:00Z',
        },
      ];
      mockInvoke.mockResolvedValueOnce(processesPayload);
      const r9 = await listSupervisedProcesses();
      expect(r9).toEqual({ ok: true, data: processesPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith(
        'supervisor_list_processes',
        undefined,
      );

      const checksumPayload: ChecksumReport = {
        verified: true,
        actualSha256: 'e'.repeat(64),
        bytesRead: 1024,
      };
      mockInvoke.mockResolvedValueOnce(checksumPayload);
      const r10 = await verifyFileSha256({
        filePath: 'C:\\MyEnv\\downloads\\nginx.zip',
        expectedSha256: 'e'.repeat(64),
      });
      expect(r10).toEqual({ ok: true, data: checksumPayload });
      expect(mockInvoke).toHaveBeenLastCalledWith('downloads_verify_file_sha256', {
        filePath: 'C:\\MyEnv\\downloads\\nginx.zip',
        expectedSha256: 'e'.repeat(64),
      });

      expect(mockInvoke).toHaveBeenCalledTimes(10);
    });

    it('preserves full 64-bit startTimeNs precision above Number.MAX_SAFE_INTEGER through mocked Tauri JSON IPC', async () => {
      const exactU64StartTimeNs = '13440000000123456789';
      expect(BigInt(exactU64StartTimeNs)).toBeGreaterThan(BigInt(Number.MAX_SAFE_INTEGER));
      // Confirm IEEE-754 float64 would corrupt this value if passed as a JSON number
      expect(String(Number(exactU64StartTimeNs))).not.toBe(exactU64StartTimeNs);

      const rawJsonFromRust = JSON.stringify([
        {
          port: 3306,
          protocol: 'tcp',
          localAddr: '127.0.0.1',
          pid: 4384,
          processName: 'mysqld.exe',
          startTimeNs: exactU64StartTimeNs,
          exePath: 'C:\\MyEnv\\bin\\mysql\\mysqld.exe',
          isPid4HttpSys: false,
          httpSysSuspects: [],
        },
        {
          port: 80,
          protocol: 'tcp',
          localAddr: '0.0.0.0',
          pid: 4,
          processName: 'System (HTTP.sys)',
          startTimeNs: '0',
          exePath: null,
          isPid4HttpSys: true,
          httpSysSuspects: ['W3SVC'],
        },
      ]);
      const parsedPayload = JSON.parse(rawJsonFromRust) as LivePortOwner[];
      mockInvoke.mockResolvedValueOnce(parsedPayload);

      const result = await inspectLivePorts();
      expect(result.ok).toBe(true);
      if (!result.ok) return;

      const [mysqlOwner, pid4Owner] = result.data;
      expect(mysqlOwner).toBeDefined();
      expect(pid4Owner).toBeDefined();
      if (!mysqlOwner || !pid4Owner) return;

      expect(mysqlOwner.startTimeNs).toBe(exactU64StartTimeNs);
      expect(typeof mysqlOwner.startTimeNs).toBe('string');
      expect(BigInt(mysqlOwner.startTimeNs)).toBe(13440000000123456789n);
      expect(pid4Owner.startTimeNs).toBe('0');
      expect(mockInvoke).toHaveBeenCalledWith(
        PHASE1_IPC_COMMANDS.dashboardInspectLivePorts,
        undefined,
      );
    });

    it('omits extraSans key in network_issue_site_cert args when not provided', async () => {
      const payload: SiteCertInfo = {
        domain: 'shop.test',
        certPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\shop.test.crt',
        keyPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\shop.test.key',
        sans: ['shop.test', '*.shop.test'],
        sha256Thumbprint: 'f'.repeat(64),
        notAfterUtc: '2028-12-09T08:30:00Z',
      };
      mockInvoke.mockResolvedValueOnce(payload);

      const result = await issueSiteCert({ domain: 'shop.test' });
      expect(result).toEqual({ ok: true, data: payload });
      expect(mockInvoke).toHaveBeenCalledWith('network_issue_site_cert', {
        domain: 'shop.test',
      });
    });

    it('propagates structured MyEnvError for ERR_PID4_SYSTEM_PROTECTED, ERR_CHECKSUM_MISMATCH, and ERR_HELPER_REQUIRED', async () => {
      const pid4Error: MyEnvError = {
        code: 'ERR_PID4_SYSTEM_PROTECTED',
        message: 'Port 80 is held by Windows System (PID 4 / HTTP.sys) and cannot be terminated.',
        remediation_hint: 'Inspect IIS/W3SVC or SQL Server Reporting Services bindings.',
        details: { port: 80, pid: 4, suspects: ['W3SVC'] },
      };
      mockInvoke.mockRejectedValueOnce(pid4Error);
      const pid4Result = await inspectLivePorts();
      expect(pid4Result).toEqual({ ok: false, error: pid4Error });

      const checksumError: MyEnvError = {
        code: 'ERR_CHECKSUM_MISMATCH',
        message: 'Downloaded archive SHA-256 does not match manifest digest.',
        remediation_hint: 'Delete the partial download and retry from the verified mirror.',
        details: {
          expectedSha256: 'a'.repeat(64),
          actualSha256: 'b'.repeat(64),
        },
      };
      mockInvoke.mockRejectedValueOnce(checksumError);
      const checksumResult = await verifyFileSha256({
        filePath: 'C:\\MyEnv\\downloads\\mysql.zip',
        expectedSha256: 'a'.repeat(64),
      });
      expect(checksumResult).toEqual({ ok: false, error: checksumError });

      const helperError: MyEnvError = {
        code: 'ERR_HELPER_REQUIRED',
        message: 'Elevated helper daemon is unavailable for privileged hosts/CA operations.',
        remediation_hint: 'Install the MyEnv Helper service or approve the on-demand UAC prompt.',
        details: { pipeName: '\\\\.\\pipe\\myenv-helper-v1' },
      };
      mockInvoke.mockRejectedValueOnce(helperError);
      const helperResult = await listHostsDocument();
      expect(helperResult).toEqual({ ok: false, error: helperError });
    });
  });
});
