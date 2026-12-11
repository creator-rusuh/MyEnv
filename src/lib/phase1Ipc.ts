import { invokeCommand, type IpcResult, type MyEnvError } from './ipc';

export const PHASE1_IPC_COMMANDS = {
  dashboardGetPortRegistry: 'dashboard_get_port_registry',
  dashboardInspectLivePorts: 'dashboard_inspect_live_ports',
  helperGetStatus: 'helper_get_status',
  networkListHosts: 'network_list_hosts',
  networkGetCaTrustMatrix: 'network_get_ca_trust_matrix',
  networkEnsureRootCa: 'network_ensure_root_ca',
  networkIssueSiteCert: 'network_issue_site_cert',
  networkListNicDns: 'network_list_nic_dns',
  supervisorListProcesses: 'supervisor_list_processes',
  downloadsVerifyFileSha256: 'downloads_verify_file_sha256',
} as const;

export type PortProtocol = 'tcp' | 'udp';

export type PortOwnerKind =
  | 'builtin_service'
  | 'php_fpm_pool'
  | 'php_xdebug_pool'
  | 'site_dev'
  | 'custom_module'
  | 'internal_daemon';

export type PortBandTag = 'core' | 'php_fpm' | 'php_xdebug' | 'reserved_v2';

export interface PortAllocation {
  port: number;
  protocol: PortProtocol;
  ownerKind: PortOwnerKind;
  ownerId: string;
  bandTag: PortBandTag;
  isLocked: boolean;
  updatedAt: string;
}

export interface LivePortOwner {
  port: number;
  protocol: PortProtocol;
  localAddr: string;
  pid: number;
  processName: string;
  /** Unsigned 64-bit process start timestamp in nanoseconds serialized as a decimal string to preserve full precision across JSON IPC. */
  startTimeNs: string;
  exePath?: string | null;
  isPid4HttpSys: boolean;
  httpSysSuspects: string[];
}

export interface HelperStatus {
  daemonRunning: boolean;
  pipeName: string;
  currentSid: string;
  secretConfigured: boolean;
  modeSummary: string;
}

export interface ManagedHostEntry {
  ip: string;
  hostname: string;
}

export interface HostsDocument {
  managedEntries: ManagedHostEntry[];
  customEntries: ManagedHostEntry[];
  rawLineCount: number;
}

export type CaRuntimeId =
  | 'windows_root'
  | 'firefox_enterprise_roots'
  | 'node_extra_ca_certs'
  | 'php_openssl_cafile'
  | 'git_ssl_cainfo'
  | 'python_ssl_cert_file';

export type CaTrustState = 'trusted' | 'not_trusted' | 'not_installed' | 'unknown';

export interface CaRuntimeStatus {
  runtime: CaRuntimeId;
  displayName: string;
  state: CaTrustState;
  detail: string;
  remediationHint?: string;
}

export interface CaTrustMatrix {
  rootCaExists: boolean;
  rootCaPath: string;
  rootCaSha256?: string;
  checkedAtUtc: string;
  runtimes: CaRuntimeStatus[];
}

export interface RootCaInfo {
  certPath: string;
  keyPath: string;
  sha256Thumbprint: string;
  subjectCn: string;
  notAfterUtc: string;
}

export interface IssueSiteCertArgs {
  domain: string;
  extraSans?: string[];
}

export interface SiteCertInfo {
  domain: string;
  certPath: string;
  keyPath: string;
  sans: string[];
  sha256Thumbprint: string;
  notAfterUtc: string;
}

export interface NicDnsAdapter {
  interfaceAlias: string;
  ipv4Servers: string[];
  dhcpEnabled: boolean;
}

export interface SupervisedProcessInfo {
  id: string;
  pid: number;
  executable: string;
  running: boolean;
  cpuPercent: number;
  memoryBytes: number;
  startedAtUtc: string;
}

export interface VerifyFileSha256Args {
  filePath: string;
  expectedSha256: string;
}

export interface ChecksumReport {
  verified: boolean;
  actualSha256: string;
  bytesRead: number;
}

const PREVIEW_UPDATED_AT_UTC = '2026-12-09T08:00:00Z';
const PREVIEW_ROOT_CA_PATH = 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.crt';
const PREVIEW_ROOT_CA_KEY_PATH = 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.key';
const PREVIEW_ROOT_CA_SHA256 =
  '4f9a2c8e1d7b6053a4f8c2e19b0d7a36c5e8f1a2b4d6c8e0f1a3b5c7d9e1f2a4';
const SHA256_HEX_REGEX = /^[0-9a-f]{64}$/;

const PREVIEW_PORT_REGISTRY: readonly PortAllocation[] = [
  {
    port: 53,
    protocol: 'udp',
    ownerKind: 'internal_daemon',
    ownerId: 'myenv-dns',
    bandTag: 'core',
    isLocked: true,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 80,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'nginx',
    bandTag: 'core',
    isLocked: true,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 443,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'nginx-https',
    bandTag: 'core',
    isLocked: true,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 1025,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'mailpit',
    bandTag: 'core',
    isLocked: true,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 3306,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'mysql',
    bandTag: 'core',
    isLocked: false,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 3307,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'mariadb',
    bandTag: 'core',
    isLocked: false,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 5432,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'postgresql',
    bandTag: 'core',
    isLocked: false,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 6379,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'redis',
    bandTag: 'core',
    isLocked: false,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 7685,
    protocol: 'tcp',
    ownerKind: 'internal_daemon',
    ownerId: 'mcp_server',
    bandTag: 'core',
    isLocked: true,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 8025,
    protocol: 'tcp',
    ownerKind: 'builtin_service',
    ownerId: 'mailpit',
    bandTag: 'core',
    isLocked: true,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 9500,
    protocol: 'tcp',
    ownerKind: 'php_fpm_pool',
    ownerId: 'php-8.4',
    bandTag: 'php_fpm',
    isLocked: false,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
  {
    port: 9600,
    protocol: 'tcp',
    ownerKind: 'php_xdebug_pool',
    ownerId: 'php-8.4-xdebug',
    bandTag: 'php_xdebug',
    isLocked: false,
    updatedAt: PREVIEW_UPDATED_AT_UTC,
  },
];

const PREVIEW_LIVE_PORTS: readonly LivePortOwner[] = [
  {
    port: 80,
    protocol: 'tcp',
    localAddr: '127.0.0.1',
    pid: 4120,
    processName: 'nginx.exe',
    startTimeNs: '13440000000123456789',
    exePath: 'C:\\MyEnv\\bin\\nginx\\nginx.exe',
    isPid4HttpSys: false,
    httpSysSuspects: [],
  },
  {
    port: 443,
    protocol: 'tcp',
    localAddr: '127.0.0.1',
    pid: 4120,
    processName: 'nginx.exe',
    startTimeNs: '13440000000123456789',
    exePath: 'C:\\MyEnv\\bin\\nginx\\nginx.exe',
    isPid4HttpSys: false,
    httpSysSuspects: [],
  },
  {
    port: 3306,
    protocol: 'tcp',
    localAddr: '127.0.0.1',
    pid: 4384,
    processName: 'mysqld.exe',
    startTimeNs: '13440000001123456789',
    exePath: 'C:\\MyEnv\\bin\\mysql\\mysqld.exe',
    isPid4HttpSys: false,
    httpSysSuspects: [],
  },
  {
    port: 3307,
    protocol: 'tcp',
    localAddr: '127.0.0.1',
    pid: 4512,
    processName: 'mariadbd.exe',
    startTimeNs: '13440000002123456789',
    exePath: 'C:\\MyEnv\\bin\\mariadb\\mariadbd.exe',
    isPid4HttpSys: false,
    httpSysSuspects: [],
  },
  {
    port: 5985,
    protocol: 'tcp',
    localAddr: '0.0.0.0',
    pid: 4,
    processName: 'System (HTTP.sys)',
    startTimeNs: '0',
    exePath: null,
    isPid4HttpSys: true,
    httpSysSuspects: ['WinRM'],
  },
  {
    port: 7685,
    protocol: 'tcp',
    localAddr: '127.0.0.1',
    pid: 3904,
    processName: 'myenv.exe',
    startTimeNs: '13440000000023456789',
    exePath: 'C:\\MyEnv\\myenv.exe',
    isPid4HttpSys: false,
    httpSysSuspects: [],
  },
];

const PREVIEW_CA_RUNTIMES: readonly CaRuntimeStatus[] = [
  {
    runtime: 'windows_root',
    displayName: 'Windows Trusted Root CA',
    state: 'trusted',
    detail: 'Installed in LocalMachine\\Root certificate store.',
  },
  {
    runtime: 'firefox_enterprise_roots',
    displayName: 'Firefox Enterprise Roots',
    state: 'trusted',
    detail: 'ImportEnterpriseRoots policy enabled for Mozilla NSS.',
  },
  {
    runtime: 'node_extra_ca_certs',
    displayName: 'Node.js (NODE_EXTRA_CA_CERTS)',
    state: 'trusted',
    detail: `NODE_EXTRA_CA_CERTS points to ${PREVIEW_ROOT_CA_PATH}.`,
  },
  {
    runtime: 'php_openssl_cafile',
    displayName: 'PHP (openssl.cafile)',
    state: 'trusted',
    detail: 'php.ini openssl.cafile references the MyEnv Root CA bundle.',
  },
  {
    runtime: 'git_ssl_cainfo',
    displayName: 'Git (http.sslCAInfo)',
    state: 'not_trusted',
    detail: 'Global Git http.sslCAInfo is not yet linked to MyEnv Root CA.',
    remediationHint: 'Apply CA trust sync to update Git http.sslCAInfo.',
  },
  {
    runtime: 'python_ssl_cert_file',
    displayName: 'Python (SSL_CERT_FILE)',
    state: 'not_installed',
    detail: 'Python runtime was not detected on PATH.',
    remediationHint: 'Install Python or set SSL_CERT_FILE to the MyEnv Root CA path.',
  },
];

const PREVIEW_NIC_DNS_ADAPTERS: readonly NicDnsAdapter[] = [
  {
    interfaceAlias: 'Ethernet',
    ipv4Servers: ['127.0.0.1', '1.1.1.1'],
    dhcpEnabled: true,
  },
  {
    interfaceAlias: 'Wi-Fi',
    ipv4Servers: ['1.1.1.1', '8.8.8.8'],
    dhcpEnabled: true,
  },
];

const PREVIEW_SUPERVISED_PROCESSES: readonly SupervisedProcessInfo[] = [
  {
    id: 'nginx',
    pid: 4120,
    executable: 'C:\\MyEnv\\bin\\nginx\\nginx.exe',
    running: true,
    cpuPercent: 0.2,
    memoryBytes: 14_680_064,
    startedAtUtc: PREVIEW_UPDATED_AT_UTC,
  },
  {
    id: 'mysql',
    pid: 4384,
    executable: 'C:\\MyEnv\\bin\\mysql\\mysqld.exe',
    running: true,
    cpuPercent: 0.8,
    memoryBytes: 169_869_312,
    startedAtUtc: '2026-12-09T08:00:01Z',
  },
  {
    id: 'mariadb',
    pid: 4512,
    executable: 'C:\\MyEnv\\bin\\mariadb\\mariadbd.exe',
    running: true,
    cpuPercent: 0.5,
    memoryBytes: 123_731_968,
    startedAtUtc: '2026-12-09T08:00:02Z',
  },
  {
    id: 'redis',
    pid: 4640,
    executable: 'C:\\MyEnv\\bin\\redis\\redis-server.exe',
    running: true,
    cpuPercent: 0.1,
    memoryBytes: 9_437_184,
    startedAtUtc: '2026-12-09T08:00:02Z',
  },
];

function deterministicHex64(seed: string): string {
  const words: string[] = [];
  for (let block = 0; block < 8; block += 1) {
    let hash = (0x811c9dc5 ^ (block * 0x9e3779b9)) >>> 0;
    for (let i = 0; i < seed.length; i += 1) {
      hash ^= seed.charCodeAt(i);
      hash = Math.imul(hash, 0x01000193) >>> 0;
    }
    hash ^= hash >>> 16;
    hash = Math.imul(hash, 0x85ebca6b) >>> 0;
    hash = (hash ^ (hash >>> 13)) >>> 0;
    words.push(hash.toString(16).padStart(8, '0'));
  }
  return words.join('');
}

function sanitizeCertFilename(domain: string): string {
  return domain.replace(/[^a-zA-Z0-9.-]/g, '_');
}

export async function getPortRegistry(): Promise<IpcResult<PortAllocation[]>> {
  return invokeCommand<PortAllocation[]>(
    PHASE1_IPC_COMMANDS.dashboardGetPortRegistry,
    undefined,
    () => PREVIEW_PORT_REGISTRY.map((entry) => ({ ...entry })),
  );
}

export async function inspectLivePorts(): Promise<IpcResult<LivePortOwner[]>> {
  return invokeCommand<LivePortOwner[]>(
    PHASE1_IPC_COMMANDS.dashboardInspectLivePorts,
    undefined,
    () =>
      PREVIEW_LIVE_PORTS.map((owner) => ({
        ...owner,
        httpSysSuspects: [...owner.httpSysSuspects],
      })),
  );
}

export async function getHelperStatus(): Promise<IpcResult<HelperStatus>> {
  return invokeCommand<HelperStatus>(
    PHASE1_IPC_COMMANDS.helperGetStatus,
    undefined,
    () => ({
      daemonRunning: true,
      pipeName: '\\\\.\\pipe\\myenv-helper-v1',
      currentSid: 'S-1-5-21-0000000000-0000000000-0000000000-1001',
      secretConfigured: true,
      modeSummary: 'Browser preview fallback (helper daemon simulated)',
    }),
  );
}

export async function listHostsDocument(): Promise<IpcResult<HostsDocument>> {
  return invokeCommand<HostsDocument>(
    PHASE1_IPC_COMMANDS.networkListHosts,
    undefined,
    () => ({
      managedEntries: [
        { ip: '127.0.0.1', hostname: 'shop.test' },
        { ip: '127.0.0.1', hostname: 'docs.test' },
        { ip: '127.0.0.1', hostname: 'storefront.test' },
        { ip: '127.0.0.1', hostname: 'portal.test' },
      ],
      customEntries: [{ ip: '127.0.0.1', hostname: 'localhost' }],
      rawLineCount: 24,
    }),
  );
}

export async function getCaTrustMatrix(): Promise<IpcResult<CaTrustMatrix>> {
  return invokeCommand<CaTrustMatrix>(
    PHASE1_IPC_COMMANDS.networkGetCaTrustMatrix,
    undefined,
    () => ({
      rootCaExists: true,
      rootCaPath: PREVIEW_ROOT_CA_PATH,
      rootCaSha256: PREVIEW_ROOT_CA_SHA256,
      checkedAtUtc: PREVIEW_UPDATED_AT_UTC,
      runtimes: PREVIEW_CA_RUNTIMES.map((runtime) => ({ ...runtime })),
    }),
  );
}

export async function ensureRootCa(): Promise<IpcResult<RootCaInfo>> {
  return invokeCommand<RootCaInfo>(
    PHASE1_IPC_COMMANDS.networkEnsureRootCa,
    undefined,
    () => ({
      certPath: PREVIEW_ROOT_CA_PATH,
      keyPath: PREVIEW_ROOT_CA_KEY_PATH,
      sha256Thumbprint: PREVIEW_ROOT_CA_SHA256,
      subjectCn: 'MyEnv Local Development Root CA',
      notAfterUtc: '2036-12-09T08:00:00Z',
    }),
  );
}

export async function issueSiteCert(
  args: IssueSiteCertArgs,
): Promise<IpcResult<SiteCertInfo>> {
  const invokeArgs: Record<string, unknown> =
    args.extraSans !== undefined
      ? { domain: args.domain, extraSans: args.extraSans }
      : { domain: args.domain };

  return invokeCommand<SiteCertInfo>(
    PHASE1_IPC_COMMANDS.networkIssueSiteCert,
    invokeArgs,
    () => {
      const normalizedDomain = args.domain.trim().toLowerCase();
      if (!normalizedDomain) {
        const err: MyEnvError = {
          code: 'ERR_VHOST_INVALID',
          message: 'Site domain cannot be empty when issuing a local TLS certificate.',
          remediation_hint: 'Provide a valid local hostname such as shop.test.',
        };
        throw err;
      }

      const isIpLiteral =
        /^(?:\d{1,3}\.){3}\d{1,3}$/.test(normalizedDomain) ||
        normalizedDomain.includes(':');
      const candidateSans: string[] = [normalizedDomain];
      if (!isIpLiteral && !normalizedDomain.startsWith('*.')) {
        candidateSans.push(`*.${normalizedDomain}`);
      }
      for (const extra of args.extraSans ?? []) {
        const trimmed = extra.trim().toLowerCase();
        if (trimmed) {
          candidateSans.push(trimmed);
        }
      }
      const sans = Array.from(new Set(candidateSans));
      const fileStem = sanitizeCertFilename(normalizedDomain);

      return {
        domain: normalizedDomain,
        certPath: `C:\\ProgramData\\MyEnv\\certs\\sites\\${fileStem}.crt`,
        keyPath: `C:\\ProgramData\\MyEnv\\certs\\sites\\${fileStem}.key`,
        sans,
        sha256Thumbprint: deterministicHex64(`myenv-site-cert:${sans.join(',')}`),
        notAfterUtc: '2028-12-09T08:00:00Z',
      };
    },
  );
}

export async function listNicDnsAdapters(): Promise<IpcResult<NicDnsAdapter[]>> {
  return invokeCommand<NicDnsAdapter[]>(
    PHASE1_IPC_COMMANDS.networkListNicDns,
    undefined,
    () =>
      PREVIEW_NIC_DNS_ADAPTERS.map((adapter) => ({
        ...adapter,
        ipv4Servers: [...adapter.ipv4Servers],
      })),
  );
}

export async function listSupervisedProcesses(): Promise<
  IpcResult<SupervisedProcessInfo[]>
> {
  return invokeCommand<SupervisedProcessInfo[]>(
    PHASE1_IPC_COMMANDS.supervisorListProcesses,
    undefined,
    () => PREVIEW_SUPERVISED_PROCESSES.map((proc) => ({ ...proc })),
  );
}

export async function verifyFileSha256(
  args: VerifyFileSha256Args,
): Promise<IpcResult<ChecksumReport>> {
  return invokeCommand<ChecksumReport>(
    PHASE1_IPC_COMMANDS.downloadsVerifyFileSha256,
    {
      filePath: args.filePath,
      expectedSha256: args.expectedSha256,
    },
    () => {
      const normalizedExpected = args.expectedSha256.trim().toLowerCase();
      if (!SHA256_HEX_REGEX.test(normalizedExpected)) {
        const err: MyEnvError = {
          code: 'ERR_CHECKSUM_MISMATCH',
          message: `Invalid SHA-256 checksum format for "${args.filePath}": expected 64 hexadecimal characters.`,
          remediation_hint:
            'Provide a valid 64-character hexadecimal SHA-256 digest and retry verification.',
          details: {
            filePath: args.filePath,
            expectedSha256: args.expectedSha256,
          },
        };
        throw err;
      }

      if (!args.filePath.trim()) {
        const err: MyEnvError = {
          code: 'ERR_PATH_OUTSIDE_ALLOWLIST',
          message: 'File path cannot be empty during SHA-256 verification.',
          remediation_hint: 'Pass an absolute path inside the MyEnv downloads directory.',
        };
        throw err;
      }

      return {
        verified: true,
        actualSha256: normalizedExpected,
        bytesRead: 4_194_304,
      };
    },
  );
}
