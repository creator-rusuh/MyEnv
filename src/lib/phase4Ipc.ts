import {
  invokeCommand,
  isTauriRuntime,
  normalizeMyEnvError,
  type IpcResult,
  type MyEnvError,
} from './ipc';

// ============================================================================
// Phase 4 Frozen IPC Command Registry (All 33 Commands across Domains A-D)
// ============================================================================

export const PHASE4_IPC_COMMANDS = {
  // Domain A — Bundled Tools, Custom User Modules & Embedded HTTP/FTP (9)
  servicesListBundledTools: 'services_list_bundled_tools',
  servicesListCustomModules: 'services_list_custom_modules',
  servicesUpsertCustomModule: 'services_upsert_custom_module',
  servicesDeleteCustomModule: 'services_delete_custom_module',
  servicesControlCustomModule: 'services_control_custom_module',
  servicesEmbeddedHttpStatus: 'services_embedded_http_status',
  servicesEmbeddedHttpControl: 'services_embedded_http_control',
  servicesEmbeddedFtpStatus: 'services_embedded_ftp_status',
  servicesEmbeddedFtpControl: 'services_embedded_ftp_control',

  // Domain B — Network Hub Tab 1: Cloudflared Tunnels & Print-Safe QR (8)
  networkListTunnels: 'network_list_tunnels',
  networkCheckSiteExposure: 'network_check_site_exposure',
  networkStartCloudflareTunnel: 'network_start_cloudflare_tunnel',
  networkStopTunnel: 'network_stop_tunnel',
  networkStopAllTunnels: 'network_stop_all_tunnels',
  networkGenerateQrSvg: 'network_generate_qr_svg',
  networkTunnelStreamSubscribe: 'network_tunnel_stream_subscribe',
  networkSaveTunnelToken: 'network_save_tunnel_token',

  // Domain C — Network Hub Tab 2: Visual Hosts & Local Wildcard DNS :53 (9)
  networkSaveHostsEntries: 'network_save_hosts_entries',
  networkListHostsProfiles: 'network_list_hosts_profiles',
  networkSaveHostsProfile: 'network_save_hosts_profile',
  networkApplyHostsProfile: 'network_apply_hosts_profile',
  networkDeleteHostsProfile: 'network_delete_hosts_profile',
  networkFlushDns: 'network_flush_dns',
  networkDnsStatus: 'network_dns_status',
  networkToggleLocalDns: 'network_toggle_local_dns',
  networkRestoreNicDns: 'network_restore_nic_dns',

  // Domain D — Network Hub Tab 3: DPAPI Proxy & Multi-Runtime Local CA (7)
  networkGetProxyConfig: 'network_get_proxy_config',
  networkSaveProxyConfig: 'network_save_proxy_config',
  networkTestProxyLatency: 'network_test_proxy_latency',
  networkListSiteCerts: 'network_list_site_certs',
  networkReissueSiteCerts: 'network_reissue_site_certs',
  networkExportRootCa: 'network_export_root_ca',
  networkRetrustAllRuntimes: 'network_retrust_all_runtimes',
} as const;

// ============================================================================
// Domain A DTOs — Bundled Tools, Custom Modules & Embedded Servers (11, 22, 43)
// ============================================================================

export interface BundledToolStatus {
  id: string;
  name: string;
  category: string;
  dependencies: string[];
  binRelPath: string;
  resolvedPath: string;
  installed: boolean;
  archiveType: string;
  windowsNotes: string;
}

export type CustomModuleRunMode = 'daemon' | 'oneshot';
export type CustomModuleAction = 'start' | 'stop' | 'restart';
export type EmbeddedServerAction = 'start' | 'stop' | 'restart';

export interface CustomModuleRecord {
  id: string;
  label: string;
  category: string;
  runMode: CustomModuleRunMode;
  isTray: boolean;
  executable: string;
  args: string[];
  workingDir?: string | null;
  declaredPort?: number | null;
  healthcheckUrl?: string | null;
  sha256Expected?: string | null;
  pidFilePath?: string | null;
  configPaths: string[];
  logPaths: string[];
  runtimeState: 'running' | 'stopped' | 'error';
  runningPid?: number | null;
  createdAt: string;
}

export interface UpsertCustomModuleRequest {
  id?: string | null;
  label: string;
  category: string;
  runMode: CustomModuleRunMode;
  isTray: boolean;
  executable: string;
  args: string[];
  workingDir?: string | null;
  declaredPort?: number | null;
  healthcheckUrl?: string | null;
  sha256Expected?: string | null;
  configPaths?: string[];
  logPaths?: string[];
}

export interface CustomModuleControlResult {
  module: CustomModuleRecord;
  action: CustomModuleAction;
  exitCode?: number | null;
  stdoutPreview?: string | null;
  stderrPreview?: string | null;
  message: string;
}

export interface EmbeddedHttpLogEntry {
  timestampUtc: string;
  method: string;
  path: string;
  status: number;
  bytesSent: number;
}

export interface EmbeddedHttpStatus {
  running: boolean;
  bindAddr: string;
  port: number;
  url: string;
  rootDir: string;
  directoryListing: boolean;
  requestCount: number;
  recentLogs: EmbeddedHttpLogEntry[];
}

export interface EmbeddedFtpStatus {
  running: boolean;
  bindAddr: string;
  port: number;
  url: string;
  rootDir: string;
  readOnly: boolean;
  activeConnections: number;
  recentLogs: string[];
}

// ============================================================================
// Domain B DTOs — Cloudflared Tunnels & Print-Safe QR (33)
// ============================================================================

export type TunnelMode = 'quick' | 'named';
export type TunnelState =
  | 'starting'
  | 'active'
  | 'stopping'
  | 'stopped'
  | 'expired'
  | 'error';

export interface TunnelExposureCheck {
  localUrl: string;
  targetPort: number;
  siteId?: string | null;
  siteDomain?: string | null;
  appDebugEnabled: boolean;
  blockedDatabasePort: boolean;
  blockedReason?: string | null;
  warnings: string[];
  recommendedExpiryMinutes: number;
}

export interface StartTunnelRequest {
  mode: TunnelMode;
  localUrl: string;
  siteId?: string | null;
  siteDomain?: string | null;
  /** Quick tunnel expiry in minutes (30, 120 default, or null for manual). */
  expiryMinutes?: number | null;
  /** Named tunnel DPAPI profile name (required when mode === 'named'). */
  tokenProfileName?: string | null;
  /** User acknowledges APP_DEBUG=true public exposure risk when detected. */
  acknowledgeAppDebug?: boolean;
}

export interface TunnelSessionRecord {
  id: string;
  mode: TunnelMode;
  siteId?: string | null;
  siteDomain?: string | null;
  localUrl: string;
  publicUrl?: string | null;
  state: TunnelState;
  pid?: number | null;
  appDebugWarning: boolean;
  expiryMinutes?: number | null;
  expiresAtUtc?: string | null;
  startedAtUtc: string;
  recentLogs: string[];
  errorMessage?: string | null;
}

export interface TunnelLogEvent {
  sessionId: string;
  timestampUtc: string;
  stream: 'stdout' | 'stderr' | 'system';
  line: string;
  publicUrl?: string | null;
  state?: TunnelState | null;
}

export interface QrSvgResult {
  content: string;
  svgMarkup: string;
  moduleCount: number;
  quietZoneModules: number;
}

export interface SavedTunnelTokenInfo {
  profileName: string;
  storedViaDpapi: boolean;
  updatedAtUtc: string;
}

// ============================================================================
// Domain C DTOs — Visual Hosts & Local Wildcard DNS :53 (34)
// ============================================================================

export interface HostsEntryPair {
  ip: string;
  hostname: string;
}

export interface SaveHostsRequest {
  managedEntries: HostsEntryPair[];
  customEntries?: HostsEntryPair[] | null;
  includeIpv6Loopback: boolean;
  writeHostsEnabled: boolean;
}

export interface HostsSaveResult {
  applied: boolean;
  pendingElevation: boolean;
  managedCount: number;
  customCount: number;
  message: string;
  document: {
    managedEntries: HostsEntryPair[];
    customEntries: HostsEntryPair[];
    rawLineCount: number;
  };
}

export interface HostsProfileRecord {
  id: string;
  name: string;
  description: string;
  managedEntries: HostsEntryPair[];
  customEntries: HostsEntryPair[];
  updatedAtUtc: string;
}

export interface SaveHostsProfileRequest {
  id?: string | null;
  name: string;
  description: string;
  managedEntries: HostsEntryPair[];
  customEntries: HostsEntryPair[];
}

export interface FlushDnsResult {
  flushed: boolean;
  method: string;
  message: string;
}

export interface DnsQueryLogEntry {
  timestampUtc: string;
  queryName: string;
  recordType: string;
  resolvedIp?: string | null;
  source: 'wildcard_local' | 'nxdomain' | 'refused';
}

export interface EmbeddedDnsStatus {
  running: boolean;
  bindAddr: string;
  port: number;
  tld: string;
  precedenceRule: string;
  nicSnapshotArmed: boolean;
  nicSnapshotCapturedAt?: string | null;
  adapters: Array<{
    interfaceAlias: string;
    ipv4Servers: string[];
    dhcpEnabled: boolean;
  }>;
  queriesHandled: number;
  recentQueries: DnsQueryLogEntry[];
}

// ============================================================================
// Domain D DTOs — DPAPI Proxy & Multi-Runtime Local CA (35)
// ============================================================================

export interface ProxyConfigView {
  httpProxyUrl: string;
  socks5ProxyUrl: string;
  noProxy: string;
  proxyAuthEnabled: boolean;
  username: string;
  hasStoredCredentials: boolean;
  storedViaDpapi: boolean;
  powershellSnippet: string;
}

export interface SaveProxyConfigRequest {
  httpProxyUrl: string;
  socks5ProxyUrl: string;
  noProxy: string;
  proxyAuthEnabled: boolean;
  username?: string | null;
  /** Optional new password; if omitted/empty and clearCredentials is false, preserves existing DPAPI secret. */
  password?: string | null;
  clearCredentials?: boolean;
}

export interface ProxyLatencyResult {
  reachable: boolean;
  targetUrl: string;
  proxySummary: string;
  latencyMs: number;
  statusCode?: number | null;
  message: string;
}

export interface SiteCertInventoryItem {
  domain: string;
  certPath: string;
  keyPath: string;
  sans: string[];
  sha256Thumbprint: string;
  notAfterUtc: string;
  daysRemaining: number;
  isExpiringSoon: boolean;
}

export interface RenewAllCertsResult {
  renewedCount: number;
  failedDomains: string[];
  certs: SiteCertInventoryItem[];
  message: string;
}

export interface RootCaExportResult {
  sourcePath: string;
  exportedPath: string;
  sha256Thumbprint: string;
  message: string;
}

export interface RetrustRuntimesResult {
  updatedRuntimes: string[];
  pendingElevationRuntimes: string[];
  combinedBundlePath: string;
  matrix: {
    rootCaExists: boolean;
    rootCaPath: string;
    rootCaSha256?: string | null;
    checkedAtUtc: string;
    runtimes: Array<{
      runtime: string;
      displayName: string;
      state: 'trusted' | 'not_trusted' | 'not_installed' | 'unknown';
      detail: string;
      remediationHint?: string | null;
    }>;
  };
  message: string;
}

// ============================================================================
// Security & Validation Constants (Shared with UI & Preview Fallbacks)
// ============================================================================

export const FORBIDDEN_SHELL_EXECUTABLES = new Set([
  'cmd',
  'cmd.exe',
  'powershell',
  'powershell.exe',
  'pwsh',
  'pwsh.exe',
  'bash',
  'bash.exe',
  'sh',
  'sh.exe',
  'wsl',
  'wsl.exe',
  'wscript',
  'wscript.exe',
  'cscript',
  'cscript.exe',
]);

export const BLOCKED_DATABASE_TUNNEL_PORTS = new Set([
  3306, // MySQL
  3307, // MariaDB
  5432, // PostgreSQL
  27017, // MongoDB
  6379, // Redis
  11211, // Memcached
  6333, // Qdrant HTTP
  6334, // Qdrant gRPC
  9200, // Elasticsearch HTTP
  9300, // Elasticsearch Transport
  1433, // SQL Server
  5672, // RabbitMQ AMQP
]);

const CORE_RESERVED_PORTS = new Set([
  53, 80, 443, 1025, 3306, 3307, 5432, 6379, 7685, 8025,
]);

const SHA256_HEX_RE = /^[0-9a-fA-F]{64}$/;

export function extractExecutableBasename(executable: string): string {
  const normalized = executable.trim().replace(/^["']|["']$/g, '');
  const segments = normalized.split(/[\\/]/);
  return (segments[segments.length - 1] ?? '').toLowerCase();
}

export function isForbiddenShellExecutable(executable: string): boolean {
  const base = extractExecutableBasename(executable);
  return base.length > 0 && FORBIDDEN_SHELL_EXECUTABLES.has(base);
}

// ============================================================================
// Stateful Browser-Preview Fallback Engine (Strict Security & Contract Fidelity)
// ============================================================================

interface Phase4PreviewStore {
  bundledTools: BundledToolStatus[];
  customModules: CustomModuleRecord[];
  customModuleCounter: number;
  pidCounter: number;
  embeddedHttp: EmbeddedHttpStatus;
  embeddedFtp: EmbeddedFtpStatus;
  tunnels: TunnelSessionRecord[];
  tunnelCounter: number;
  tunnelTokens: Map<string, SavedTunnelTokenInfo>;
  tunnelStreamListeners: Map<string, Set<(event: TunnelLogEvent) => void>>;
  hostsDocument: {
    managedEntries: HostsEntryPair[];
    customEntries: HostsEntryPair[];
    rawLineCount: number;
  };
  hostsProfiles: HostsProfileRecord[];
  hostsProfileCounter: number;
  dnsStatus: EmbeddedDnsStatus;
  originalAdapters: Array<{
    interfaceAlias: string;
    ipv4Servers: string[];
    dhcpEnabled: boolean;
  }>;
  proxyConfig: {
    httpProxyUrl: string;
    socks5ProxyUrl: string;
    noProxy: string;
    proxyAuthEnabled: boolean;
    username: string;
    hasStoredCredentials: boolean;
    storedViaDpapi: boolean;
  };
  siteCerts: SiteCertInventoryItem[];
  caRuntimes: RetrustRuntimesResult['matrix']['runtimes'];
}

const PREVIEW_ROOT_CA_PATH = 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.crt';
const PREVIEW_COMBINED_BUNDLE_PATH =
  'C:\\ProgramData\\MyEnv\\certs\\ca\\myenv-combined-ca-bundle.pem';
const PREVIEW_ROOT_CA_SHA256 =
  '4f9a2c8e1d7b6053a4f8c2e19b0d7a36c5e8f1a2b4d6c8e0f1a3b5c7d9e1f2a4';

const PREVIEW_QUICK_SLUGS = [
  'amber-cedar',
  'cobalt-ridge',
  'harbor-pine',
  'quartz-delta',
  'silver-brook',
  'velvet-crest',
];

function makeError(
  code: MyEnvError['code'],
  message: string,
  remediation_hint?: string,
): MyEnvError {
  return { code, message, remediation_hint };
}

function nowIso(): string {
  return new Date().toISOString();
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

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

function isLoopbackUrl(rawUrl: string): boolean {
  try {
    const parsed = new URL(rawUrl);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
      return false;
    }
    const host = parsed.hostname.toLowerCase();
    return host === '127.0.0.1' || host === 'localhost' || host === '::1' || host === '[::1]';
  } catch {
    return false;
  }
}

function parseTunnelTargetUrl(rawUrl: string): {
  normalizedUrl: string;
  hostname: string;
  port: number;
} {
  const trimmed = rawUrl.trim();
  if (!trimmed) {
    throw makeError(
      'ERR_VHOST_INVALID',
      'Local target URL is required before starting a Cloudflare Tunnel.',
      'Enter a local site or loopback URL such as http://127.0.0.1:80 or http://shop.test.',
    );
  }
  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    throw makeError(
      'ERR_VHOST_INVALID',
      `Invalid target URL "${trimmed}".`,
      'Use a valid http:// or https:// loopback or local .test URL.',
    );
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
    throw makeError(
      'ERR_VHOST_INVALID',
      `Unsupported protocol "${parsed.protocol}". Only http:// and https:// local origins are supported.`,
      'Use http://127.0.0.1:<port> or https://<site>.test.',
    );
  }

  const port = parsed.port
    ? Number.parseInt(parsed.port, 10)
    : parsed.protocol === 'https:'
      ? 443
      : 80;

  return {
    normalizedUrl: parsed.toString().replace(/\/$/, ''),
    hostname: parsed.hostname.toLowerCase(),
    port,
  };
}

function buildPowershellProxySnippet(cfg: Phase4PreviewStore['proxyConfig']): string {
  const lines: string[] = [];
  if (cfg.httpProxyUrl.trim()) {
    let displayHttp = cfg.httpProxyUrl.trim();
    if (cfg.proxyAuthEnabled && cfg.hasStoredCredentials) {
      try {
        const u = new URL(displayHttp);
        const safeUser = encodeURIComponent(cfg.username.trim() || 'proxy-user');
        displayHttp = `${u.protocol}//${safeUser}:<DPAPI_SECRET>@${u.host}${u.pathname === '/' ? '' : u.pathname}`;
      } catch {
        displayHttp = `${displayHttp} # authenticated via Windows DPAPI`;
      }
    }
    lines.push(`$env:HTTP_PROXY = "${displayHttp}"`);
    lines.push(`$env:HTTPS_PROXY = "${displayHttp}"`);
  }
  if (cfg.socks5ProxyUrl.trim()) {
    let displaySocks = cfg.socks5ProxyUrl.trim();
    if (cfg.proxyAuthEnabled && cfg.hasStoredCredentials) {
      try {
        const u = new URL(displaySocks);
        const safeUser = encodeURIComponent(cfg.username.trim() || 'proxy-user');
        displaySocks = `${u.protocol}//${safeUser}:<DPAPI_SECRET>@${u.host}`;
      } catch {
        displaySocks = `${displaySocks} # authenticated via Windows DPAPI`;
      }
    }
    lines.push(`$env:ALL_PROXY = "${displaySocks}"`);
  }
  if (cfg.noProxy.trim()) {
    lines.push(`$env:NO_PROXY = "${cfg.noProxy.trim()}"`);
  }
  if (lines.length === 0) {
    return '# Direct connection active (no global proxy configured)';
  }
  return lines.join('\n');
}

function buildMonochromeQrSvg(content: string): QrSvgResult {
  const size = 21;
  const quiet = 4;
  const total = size + quiet * 2;
  const matrix: boolean[][] = Array.from({ length: size }, () =>
    Array.from({ length: size }, () => false),
  );

  const setFinder = (ox: number, oy: number) => {
    for (let dy = 0; dy < 7; dy += 1) {
      for (let dx = 0; dx < 7; dx += 1) {
        const isBorder = dx === 0 || dx === 6 || dy === 0 || dy === 6;
        const isCenter = dx >= 2 && dx <= 4 && dy >= 2 && dy <= 4;
        const row = matrix[oy + dy];
        if (row) {
          row[ox + dx] = isBorder || isCenter;
        }
      }
    }
  };

  setFinder(0, 0);
  setFinder(size - 7, 0);
  setFinder(0, size - 7);

  // Timing patterns
  for (let i = 8; i < size - 8; i += 1) {
    const bit = i % 2 === 0;
    const row6 = matrix[6];
    if (row6) row6[i] = bit;
    const rowI = matrix[i];
    if (rowI) rowI[6] = bit;
  }

  // Deterministic payload pattern derived from content hash
  const hashA = deterministicHex64(`qr-a:${content}`);
  const hashB = deterministicHex64(`qr-b:${content}`);
  const bitsHex = `${hashA}${hashB}`;

  let bitIdx = 0;
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const inTopLeft = x < 8 && y < 8;
      const inTopRight = x >= size - 8 && y < 8;
      const inBottomLeft = x < 8 && y >= size - 8;
      if (inTopLeft || inTopRight || inBottomLeft || x === 6 || y === 6) {
        continue;
      }
      const hexChar = bitsHex[bitIdx % bitsHex.length] ?? '0';
      const nibble = Number.parseInt(hexChar, 16);
      const bit = ((nibble >> (bitIdx % 4)) & 1) === 1;
      const row = matrix[y];
      if (row) row[x] = bit;
      bitIdx += 1;
    }
  }

  const rects: string[] = [];
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      if (matrix[y]?.[x]) {
        rects.push(`<rect x="${x + quiet}" y="${y + quiet}" width="1" height="1"/>`);
      }
    }
  }

  const svgMarkup = [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${total} ${total}" width="180" height="180" shape-rendering="crispEdges" role="img">`,
    `<rect width="${total}" height="${total}" fill="#FFFFFF"/>`,
    `<g fill="#0F1729">${rects.join('')}</g>`,
    `</svg>`,
  ].join('');

  return {
    content,
    svgMarkup,
    moduleCount: size,
    quietZoneModules: quiet,
  };
}

function createInitialPhase4PreviewStore(): Phase4PreviewStore {
  const originalAdapters = [
    {
      interfaceAlias: 'Ethernet',
      ipv4Servers: ['1.1.1.1', '8.8.8.8'],
      dhcpEnabled: true,
    },
    {
      interfaceAlias: 'Wi-Fi',
      ipv4Servers: ['1.1.1.1', '9.9.9.9'],
      dhcpEnabled: true,
    },
  ];

  const bundledTools: BundledToolStatus[] = [
    {
      id: 'dbgate',
      name: 'DbGate (Universal Hybrid Launcher)',
      category: 'db_admin',
      dependencies: ['node'],
      binRelPath: 'tools/dbgate/run.js',
      resolvedPath: 'C:\\MyEnv\\tools\\dbgate\\run.js',
      installed: true,
      archiveType: 'zip',
      windowsNotes:
        'Universal web client across all 6 v1.0 portable DB engines; Adminer acts as lightweight fallback.',
    },
    {
      id: 'phpmyadmin',
      name: 'phpMyAdmin',
      category: 'db_admin',
      dependencies: ['php'],
      binRelPath: 'tools/phpmyadmin/index.php',
      resolvedPath: 'C:\\MyEnv\\tools\\phpmyadmin\\index.php',
      installed: true,
      archiveType: 'zip',
      windowsNotes:
        'Served locally via active PHP + web server, pre-configured for MySQL :3306 and MariaDB :3307.',
    },
    {
      id: 'adminer',
      name: 'Adminer',
      category: 'db_admin',
      dependencies: ['php'],
      binRelPath: 'tools/adminer/adminer.php',
      resolvedPath: 'C:\\MyEnv\\tools\\adminer\\adminer.php',
      installed: true,
      archiveType: 'exe',
      windowsNotes:
        'Single PHP file admin UI for instant MySQL, MariaDB, and PostgreSQL access.',
    },
    {
      id: 'pgadmin-ui',
      name: 'PostgreSQL Web Admin / pgAdmin Launcher',
      category: 'db_admin',
      dependencies: [],
      binRelPath: 'tools/pgadmin-ui/launcher.json',
      resolvedPath: 'C:\\MyEnv\\tools\\pgadmin-ui\\launcher.json',
      installed: false,
      archiveType: 'zip',
      windowsNotes:
        'Launches installed pgAdmin or lightweight local PostgreSQL UI pointing to 127.0.0.1:5432.',
    },
    {
      id: 'mongo-ui',
      name: 'Mongo Web UI',
      category: 'db_admin',
      dependencies: ['node'],
      binRelPath: 'tools/mongo-ui/server.js',
      resolvedPath: 'C:\\MyEnv\\tools\\mongo-ui\\server.js',
      installed: false,
      archiveType: 'zip',
      windowsNotes:
        'Local web UI for MongoDB :27017 supporting standalone and 1-node rs0 replica sets.',
    },
    {
      id: 'tableplus',
      name: 'TablePlus / External DB Client Launcher',
      category: 'db_admin',
      dependencies: [],
      binRelPath: 'external://tableplus',
      resolvedPath: 'external://tableplus',
      installed: true,
      archiveType: 'exe',
      windowsNotes:
        'Detects TablePlus, DBeaver, or DataGrip on Windows and triggers 1-click connection URIs.',
    },
    {
      id: 'git-gh',
      name: 'Portable Git & GitHub CLI (gh)',
      category: 'dev_cli',
      dependencies: [],
      binRelPath: 'tools/git-gh/cmd/git.exe',
      resolvedPath: 'C:\\MyEnv\\tools\\git-gh\\cmd\\git.exe',
      installed: true,
      archiveType: 'zip',
      windowsNotes:
        'Portable MinGit + gh.exe powering Per-Site Git Panel without requiring global Git installation.',
    },
    {
      id: 'cloudflared',
      name: 'Cloudflare Tunnel (cloudflared)',
      category: 'network_tunnel',
      dependencies: [],
      binRelPath: 'tools/cloudflared/cloudflared.exe',
      resolvedPath: 'C:\\MyEnv\\tools\\cloudflared\\cloudflared.exe',
      installed: true,
      archiveType: 'exe',
      windowsNotes:
        'Quick Tunnel (2h auto-expire + quit cleanup) and Named Zero Trust Tunnel with APP_DEBUG guard.',
    },
    {
      id: 'mkcert',
      name: 'mkcert',
      category: 'security_ca',
      dependencies: [],
      binRelPath: 'tools/mkcert/mkcert.exe',
      resolvedPath: 'C:\\MyEnv\\tools\\mkcert\\mkcert.exe',
      installed: false,
      archiveType: 'exe',
      windowsNotes:
        'Optional companion utility alongside MyEnv native Rust rcgen Root CA and Multi-Runtime Trust Matrix.',
    },
  ];

  const customModules: CustomModuleRecord[] = [
    {
      id: 'custom-stripe-webhook',
      label: 'Stripe webhook relay',
      category: 'custom',
      runMode: 'daemon',
      isTray: true,
      executable: 'C:\\MyEnv\\tools\\stripe\\stripe.exe',
      args: ['listen', '--forward-to', 'http://127.0.0.1:80/api/webhooks/stripe'],
      workingDir: 'C:\\Users\\dev\\Sites\\shop',
      declaredPort: 4242,
      healthcheckUrl: 'http://127.0.0.1:4242/health',
      sha256Expected: deterministicHex64('stripe-cli-1.21'),
      pidFilePath: 'C:\\MyEnv\\run\\custom-stripe-webhook.pid',
      configPaths: [],
      logPaths: ['C:\\MyEnv\\logs\\custom\\custom-stripe-webhook.log'],
      runtimeState: 'stopped',
      runningPid: null,
      createdAt: '2026-12-09T09:00:00Z',
    },
  ];

  const tunnelTokens = new Map<string, SavedTunnelTokenInfo>([
    [
      'staging-zero-trust',
      {
        profileName: 'staging-zero-trust',
        storedViaDpapi: true,
        updatedAtUtc: '2026-12-10T08:30:00Z',
      },
    ],
  ]);

  const managedEntries: HostsEntryPair[] = [
    { ip: '127.0.0.1', hostname: 'shop.test' },
    { ip: '127.0.0.1', hostname: 'docs.test' },
    { ip: '127.0.0.1', hostname: 'storefront.test' },
    { ip: '127.0.0.1', hostname: 'portal.test' },
  ];
  const customEntries: HostsEntryPair[] = [{ ip: '127.0.0.1', hostname: 'localhost' }];

  const hostsProfiles: HostsProfileRecord[] = [
    {
      id: 'profile-default-stack',
      name: 'Default local stack',
      description: 'All active .test sites routed to IPv4 loopback.',
      managedEntries: clone(managedEntries),
      customEntries: clone(customEntries),
      updatedAtUtc: '2026-12-10T08:00:00Z',
    },
    {
      id: 'profile-minimal-shop',
      name: 'Shop focus',
      description: 'Routes only shop.test for isolated checkout testing.',
      managedEntries: [{ ip: '127.0.0.1', hostname: 'shop.test' }],
      customEntries: clone(customEntries),
      updatedAtUtc: '2026-12-10T08:15:00Z',
    },
  ];

  const siteCerts: SiteCertInventoryItem[] = [
    {
      domain: 'shop.test',
      certPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\shop.test.crt',
      keyPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\shop.test.key',
      sans: ['shop.test', '*.shop.test'],
      sha256Thumbprint: deterministicHex64('cert:shop.test'),
      notAfterUtc: '2028-12-09T08:00:00Z',
      daysRemaining: 728,
      isExpiringSoon: false,
    },
    {
      domain: 'docs.test',
      certPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\docs.test.crt',
      keyPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\docs.test.key',
      sans: ['docs.test', '*.docs.test'],
      sha256Thumbprint: deterministicHex64('cert:docs.test'),
      notAfterUtc: '2028-12-09T08:00:00Z',
      daysRemaining: 728,
      isExpiringSoon: false,
    },
    {
      domain: 'storefront.test',
      certPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\storefront.test.crt',
      keyPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\storefront.test.key',
      sans: ['storefront.test', '*.storefront.test'],
      sha256Thumbprint: deterministicHex64('cert:storefront.test'),
      notAfterUtc: '2026-12-28T08:00:00Z',
      daysRemaining: 17,
      isExpiringSoon: true,
    },
    {
      domain: 'portal.test',
      certPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\portal.test.crt',
      keyPath: 'C:\\ProgramData\\MyEnv\\certs\\sites\\portal.test.key',
      sans: ['portal.test', '*.portal.test'],
      sha256Thumbprint: deterministicHex64('cert:portal.test'),
      notAfterUtc: '2028-12-09T08:00:00Z',
      daysRemaining: 728,
      isExpiringSoon: false,
    },
  ];

  const caRuntimes: RetrustRuntimesResult['matrix']['runtimes'] = [
    {
      runtime: 'windows_root',
      displayName: 'Windows Trusted Root CA',
      state: 'trusted',
      detail: 'Installed in LocalMachine\\Root certificate store.',
      remediationHint: null,
    },
    {
      runtime: 'firefox_enterprise_roots',
      displayName: 'Firefox Enterprise Roots',
      state: 'trusted',
      detail: 'ImportEnterpriseRoots policy active for Mozilla NSS.',
      remediationHint: null,
    },
    {
      runtime: 'node_extra_ca_certs',
      displayName: 'Node.js (NODE_EXTRA_CA_CERTS)',
      state: 'trusted',
      detail: `NODE_EXTRA_CA_CERTS points to ${PREVIEW_COMBINED_BUNDLE_PATH}.`,
      remediationHint: null,
    },
    {
      runtime: 'php_openssl_cafile',
      displayName: 'PHP (curl.cainfo / openssl.cafile)',
      state: 'trusted',
      detail: 'Managed php.ini files point to combined CA bundle.',
      remediationHint: null,
    },
    {
      runtime: 'git_ssl_cainfo',
      displayName: 'Git (http.sslCAInfo)',
      state: 'not_trusted',
      detail: 'Global Git http.sslCAInfo is not yet linked to MyEnv Root CA.',
      remediationHint: 'Run Re-trust all runtimes to update Git http.sslCAInfo.',
    },
    {
      runtime: 'python_ssl_cert_file',
      displayName: 'Python (REQUESTS_CA_BUNDLE)',
      state: 'not_trusted',
      detail: 'REQUESTS_CA_BUNDLE is not set for the current user.',
      remediationHint: 'Run Re-trust all runtimes to register REQUESTS_CA_BUNDLE.',
    },
  ];

  return {
    bundledTools,
    customModules,
    customModuleCounter: 1,
    pidCounter: 12400,
    embeddedHttp: {
      running: false,
      bindAddr: '127.0.0.1',
      port: 8080,
      url: 'http://127.0.0.1:8080',
      rootDir: 'C:\\Users\\dev\\Sites\\shop\\public',
      directoryListing: true,
      requestCount: 0,
      recentLogs: [],
    },
    embeddedFtp: {
      running: false,
      bindAddr: '127.0.0.1',
      port: 2121,
      url: 'ftp://127.0.0.1:2121',
      rootDir: 'C:\\Users\\dev\\Sites\\shop\\storage',
      readOnly: true,
      activeConnections: 0,
      recentLogs: [],
    },
    tunnels: [],
    tunnelCounter: 0,
    tunnelTokens,
    tunnelStreamListeners: new Map(),
    hostsDocument: {
      managedEntries,
      customEntries,
      rawLineCount: 24,
    },
    hostsProfiles,
    hostsProfileCounter: 2,
    dnsStatus: {
      running: false,
      bindAddr: '127.0.0.1',
      port: 53,
      tld: 'test',
      precedenceRule:
        'Windows hosts file entries take precedence over wildcard *.test local DNS responses.',
      nicSnapshotArmed: false,
      nicSnapshotCapturedAt: null,
      adapters: clone(originalAdapters),
      queriesHandled: 0,
      recentQueries: [],
    },
    originalAdapters,
    proxyConfig: {
      httpProxyUrl: '',
      socks5ProxyUrl: '',
      noProxy: 'localhost,127.0.0.1,::1,.test',
      proxyAuthEnabled: false,
      username: '',
      hasStoredCredentials: false,
      storedViaDpapi: false,
    },
    siteCerts,
    caRuntimes,
  };
}

let previewStore: Phase4PreviewStore = createInitialPhase4PreviewStore();

export function resetPhase4PreviewState(): void {
  previewStore = createInitialPhase4PreviewStore();
}

function emitTunnelLogEvent(sessionId: string, event: TunnelLogEvent): void {
  const listeners = previewStore.tunnelStreamListeners.get(sessionId);
  if (!listeners) return;
  for (const listener of listeners) {
    listener(event);
  }
}

function evaluateExposurePreview(
  localUrl: string,
  siteId?: string | null,
  siteDomain?: string | null,
): TunnelExposureCheck {
  const parsed = parseTunnelTargetUrl(localUrl);
  const resolvedDomain =
    siteDomain?.trim() ||
    (parsed.hostname.endsWith('.test')
      ? parsed.hostname
      : siteId === 'site-shop'
        ? 'shop.test'
        : siteId === 'site-docs'
          ? 'docs.test'
          : siteId === 'site-storefront'
            ? 'storefront.test'
            : null);

  const blockedDatabasePort = BLOCKED_DATABASE_TUNNEL_PORTS.has(parsed.port);
  const blockedReason = blockedDatabasePort
    ? `Public exposure of database or cache port :${parsed.port} is blocked in MyEnv v1.0 to protect local data.`
    : null;

  const isShopTarget =
    siteId === 'site-shop' ||
    resolvedDomain === 'shop.test' ||
    parsed.hostname === 'shop.test' ||
    parsed.port === 5174 ||
    parsed.port === 8000;

  const appDebugEnabled = isShopTarget;
  const warnings: string[] = [];

  if (blockedDatabasePort && blockedReason) {
    warnings.push(blockedReason);
  }
  if (appDebugEnabled) {
    warnings.push(
      'APP_DEBUG=true is active in .env for shop.test. Public visitors may see stack traces and environment variables.',
    );
  }

  return {
    localUrl: parsed.normalizedUrl,
    targetPort: parsed.port,
    siteId: siteId ?? (isShopTarget ? 'site-shop' : null),
    siteDomain: resolvedDomain,
    appDebugEnabled,
    blockedDatabasePort,
    blockedReason,
    warnings,
    recommendedExpiryMinutes: appDebugEnabled ? 30 : 120,
  };
}

// ============================================================================
// Domain A IPC Wrappers (9 Commands)
// ============================================================================

export async function servicesListBundledTools(): Promise<
  IpcResult<BundledToolStatus[]>
> {
  return invokeCommand<BundledToolStatus[]>(
    PHASE4_IPC_COMMANDS.servicesListBundledTools,
    undefined,
    () => clone(previewStore.bundledTools),
  );
}

export async function servicesListCustomModules(): Promise<
  IpcResult<CustomModuleRecord[]>
> {
  return invokeCommand<CustomModuleRecord[]>(
    PHASE4_IPC_COMMANDS.servicesListCustomModules,
    undefined,
    () => clone(previewStore.customModules),
  );
}

export async function servicesUpsertCustomModule(
  request: UpsertCustomModuleRequest,
): Promise<IpcResult<CustomModuleRecord>> {
  return invokeCommand<CustomModuleRecord>(
    PHASE4_IPC_COMMANDS.servicesUpsertCustomModule,
    { request },
    () => {
      const label = request.label.trim();
      const executable = request.executable.trim();

      if (!label) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'Custom module label is required.',
          'Provide a clear display label such as "Stripe webhook relay".',
        );
      }
      if (!executable) {
        throw makeError(
          'ERR_PROCESS_START_FAILED',
          'Executable path is required.',
          'Select a direct binary path executed via CreateProcessW without shell wrappers.',
        );
      }
      if (/[\r\n\0]/.test(executable)) {
        throw makeError(
          'ERR_SHELL_INVOCATION_FORBIDDEN',
          'Executable path cannot contain control or newline characters.',
        );
      }
      if (isForbiddenShellExecutable(executable)) {
        const base = extractExecutableBasename(executable);
        throw makeError(
          'ERR_SHELL_INVOCATION_FORBIDDEN',
          `Shell interpreter "${base}" is forbidden for custom modules.`,
          'Specify the direct executable binary and pass each CLI argument separately in Arguments[].',
        );
      }

      const cleanedArgs = (request.args ?? [])
        .map((arg) => arg.trim())
        .filter((arg) => arg.length > 0);
      if (cleanedArgs.some((arg) => /[\r\n\0]/.test(arg))) {
        throw makeError(
          'ERR_SHELL_INVOCATION_FORBIDDEN',
          'Arguments cannot contain newline or NUL control characters.',
        );
      }

      const sha256Expected = request.sha256Expected?.trim().toLowerCase() || null;
      if (sha256Expected && !SHA256_HEX_RE.test(sha256Expected)) {
        throw makeError(
          'ERR_CHECKSUM_MISMATCH',
          `Invalid SHA-256 checksum "${request.sha256Expected}": expected 64 hexadecimal characters.`,
          'Leave SHA-256 blank or enter a 64-character lowercase/uppercase hex digest.',
        );
      }

      const declaredPort =
        typeof request.declaredPort === 'number' && Number.isFinite(request.declaredPort)
          ? Math.trunc(request.declaredPort)
          : null;
      if (declaredPort !== null) {
        if (declaredPort < 1 || declaredPort > 65535) {
          throw makeError(
            'ERR_PORT_IN_USE',
            `Declared port ${declaredPort} must be between 1 and 65535.`,
          );
        }
        const ownedByOtherCustom = previewStore.customModules.some(
          (m) => m.id !== request.id && m.declaredPort === declaredPort,
        );
        if (CORE_RESERVED_PORTS.has(declaredPort) || ownedByOtherCustom) {
          throw makeError(
            'ERR_PORT_IN_USE',
            `Port :${declaredPort} is already allocated in the Global Port Registry.`,
            'Choose an available non-conflicting local port (for example 4242 or 8787).',
          );
        }
      }

      const healthcheckUrl = request.healthcheckUrl?.trim() || null;
      if (healthcheckUrl && !isLoopbackUrl(healthcheckUrl)) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'Healthcheck URL must target loopback (127.0.0.1, localhost, or [::1]).',
          'Example: http://127.0.0.1:4242/health',
        );
      }

      const existingIdx = request.id
        ? previewStore.customModules.findIndex((m) => m.id === request.id)
        : -1;

      if (existingIdx >= 0) {
        const current = previewStore.customModules[existingIdx]!;
        const updated: CustomModuleRecord = {
          ...current,
          label,
          category: request.category.trim() || 'custom',
          runMode: request.runMode,
          isTray: Boolean(request.isTray),
          executable,
          args: cleanedArgs,
          workingDir: request.workingDir?.trim() || null,
          declaredPort,
          healthcheckUrl,
          sha256Expected,
          configPaths: request.configPaths ?? current.configPaths,
          logPaths: request.logPaths ?? current.logPaths,
        };
        previewStore.customModules[existingIdx] = updated;
        return clone(updated);
      }

      previewStore.customModuleCounter += 1;
      const slug = label
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '')
        .slice(0, 24);
      const id = `custom-${slug || 'mod'}-${previewStore.customModuleCounter}`;
      const created: CustomModuleRecord = {
        id,
        label,
        category: request.category.trim() || 'custom',
        runMode: request.runMode,
        isTray: Boolean(request.isTray),
        executable,
        args: cleanedArgs,
        workingDir: request.workingDir?.trim() || null,
        declaredPort,
        healthcheckUrl,
        sha256Expected,
        pidFilePath: `C:\\MyEnv\\run\\${id}.pid`,
        configPaths: request.configPaths ?? [],
        logPaths: request.logPaths ?? [`C:\\MyEnv\\logs\\custom\\${id}.log`],
        runtimeState: 'stopped',
        runningPid: null,
        createdAt: nowIso(),
      };
      previewStore.customModules.unshift(created);
      return clone(created);
    },
  );
}

export async function servicesDeleteCustomModule(
  moduleId: string,
): Promise<IpcResult<boolean>> {
  return invokeCommand<boolean>(
    PHASE4_IPC_COMMANDS.servicesDeleteCustomModule,
    { moduleId },
    () => {
      const before = previewStore.customModules.length;
      previewStore.customModules = previewStore.customModules.filter(
        (m) => m.id !== moduleId,
      );
      return previewStore.customModules.length < before;
    },
  );
}

export async function servicesControlCustomModule(
  moduleId: string,
  action: CustomModuleAction,
): Promise<IpcResult<CustomModuleControlResult>> {
  return invokeCommand<CustomModuleControlResult>(
    PHASE4_IPC_COMMANDS.servicesControlCustomModule,
    { moduleId, action },
    () => {
      const mod = previewStore.customModules.find((m) => m.id === moduleId);
      if (!mod) {
        throw makeError(
          'ERR_PROCESS_START_FAILED',
          `Custom module "${moduleId}" was not found.`,
        );
      }

      if (action === 'stop') {
        mod.runtimeState = 'stopped';
        mod.runningPid = null;
        return {
          module: clone(mod),
          action,
          exitCode: 0,
          stdoutPreview: null,
          stderrPreview: null,
          message: `Stopped custom module "${mod.label}" cleanly via Job Object.`,
        };
      }

      if (mod.runMode === 'oneshot') {
        mod.runtimeState = 'stopped';
        mod.runningPid = null;
        return {
          module: clone(mod),
          action,
          exitCode: 0,
          stdoutPreview: `[oneshot] Executed ${extractExecutableBasename(mod.executable)} (${mod.args.length} args) -> exit 0`,
          stderrPreview: null,
          message: `Completed one-shot module "${mod.label}" with exit code 0.`,
        };
      }

      previewStore.pidCounter += 1;
      mod.runtimeState = 'running';
      mod.runningPid = previewStore.pidCounter;
      return {
        module: clone(mod),
        action,
        exitCode: null,
        stdoutPreview: `[daemon] Spawned ${extractExecutableBasename(mod.executable)} (PID ${mod.runningPid}) via CreateProcessW argv array.`,
        stderrPreview: null,
        message:
          action === 'restart'
            ? `Restarted custom module "${mod.label}" (PID ${mod.runningPid}).`
            : `Started custom module "${mod.label}" (PID ${mod.runningPid}).`,
      };
    },
  );
}

export async function servicesEmbeddedHttpStatus(): Promise<
  IpcResult<EmbeddedHttpStatus>
> {
  return invokeCommand<EmbeddedHttpStatus>(
    PHASE4_IPC_COMMANDS.servicesEmbeddedHttpStatus,
    undefined,
    () => clone(previewStore.embeddedHttp),
  );
}

export async function servicesEmbeddedHttpControl(
  action: EmbeddedServerAction,
  rootDir?: string | null,
  port?: number | null,
  directoryListing?: boolean | null,
): Promise<IpcResult<EmbeddedHttpStatus>> {
  return invokeCommand<EmbeddedHttpStatus>(
    PHASE4_IPC_COMMANDS.servicesEmbeddedHttpControl,
    {
      action,
      rootDir: rootDir ?? null,
      port: port ?? null,
      directoryListing: directoryListing ?? null,
    },
    () => {
      const nextPort =
        typeof port === 'number' && Number.isFinite(port)
          ? Math.trunc(port)
          : previewStore.embeddedHttp.port;
      if (nextPort < 1 || nextPort > 65535) {
        throw makeError('ERR_PORT_IN_USE', `Invalid HTTP server port ${nextPort}.`);
      }

      const nextRoot = rootDir?.trim() || previewStore.embeddedHttp.rootDir;
      const nextListing =
        typeof directoryListing === 'boolean'
          ? directoryListing
          : previewStore.embeddedHttp.directoryListing;

      previewStore.embeddedHttp.rootDir = nextRoot;
      previewStore.embeddedHttp.port = nextPort;
      previewStore.embeddedHttp.url = `http://127.0.0.1:${nextPort}`;
      previewStore.embeddedHttp.directoryListing = nextListing;

      if (action === 'stop') {
        previewStore.embeddedHttp.running = false;
      } else {
        previewStore.embeddedHttp.running = true;
        previewStore.embeddedHttp.requestCount += 1;
        previewStore.embeddedHttp.recentLogs = [
          {
            timestampUtc: nowIso(),
            method: 'GET',
            path: '/',
            status: 200,
            bytesSent: 2048,
          },
          ...previewStore.embeddedHttp.recentLogs.slice(0, 19),
        ];
      }

      return clone(previewStore.embeddedHttp);
    },
  );
}

export async function servicesEmbeddedFtpStatus(): Promise<
  IpcResult<EmbeddedFtpStatus>
> {
  return invokeCommand<EmbeddedFtpStatus>(
    PHASE4_IPC_COMMANDS.servicesEmbeddedFtpStatus,
    undefined,
    () => clone(previewStore.embeddedFtp),
  );
}

export async function servicesEmbeddedFtpControl(
  action: EmbeddedServerAction,
  rootDir?: string | null,
  port?: number | null,
  readOnly?: boolean | null,
): Promise<IpcResult<EmbeddedFtpStatus>> {
  return invokeCommand<EmbeddedFtpStatus>(
    PHASE4_IPC_COMMANDS.servicesEmbeddedFtpControl,
    {
      action,
      rootDir: rootDir ?? null,
      port: port ?? null,
      readOnly: readOnly ?? null,
    },
    () => {
      const nextPort =
        typeof port === 'number' && Number.isFinite(port)
          ? Math.trunc(port)
          : previewStore.embeddedFtp.port;
      if (nextPort < 1 || nextPort > 65535) {
        throw makeError('ERR_PORT_IN_USE', `Invalid FTP server port ${nextPort}.`);
      }

      const nextRoot = rootDir?.trim() || previewStore.embeddedFtp.rootDir;
      const nextReadOnly =
        typeof readOnly === 'boolean' ? readOnly : previewStore.embeddedFtp.readOnly;

      previewStore.embeddedFtp.rootDir = nextRoot;
      previewStore.embeddedFtp.port = nextPort;
      previewStore.embeddedFtp.url = `ftp://127.0.0.1:${nextPort}`;
      previewStore.embeddedFtp.readOnly = nextReadOnly;

      if (action === 'stop') {
        previewStore.embeddedFtp.running = false;
        previewStore.embeddedFtp.activeConnections = 0;
        previewStore.embeddedFtp.recentLogs = [
          `[${nowIso()}] Embedded FTP server stopped on 127.0.0.1:${nextPort}.`,
          ...previewStore.embeddedFtp.recentLogs.slice(0, 19),
        ];
      } else {
        previewStore.embeddedFtp.running = true;
        previewStore.embeddedFtp.recentLogs = [
          `[${nowIso()}] Listening on ftp://127.0.0.1:${nextPort} (${nextReadOnly ? 'read-only' : 'read-write'}) serving ${nextRoot}.`,
          ...previewStore.embeddedFtp.recentLogs.slice(0, 19),
        ];
      }

      return clone(previewStore.embeddedFtp);
    },
  );
}

// ============================================================================
// Domain B IPC Wrappers — Cloudflared Tunnels & Print-Safe QR (8 Commands)
// ============================================================================

export async function networkListTunnels(): Promise<
  IpcResult<TunnelSessionRecord[]>
> {
  return invokeCommand<TunnelSessionRecord[]>(
    PHASE4_IPC_COMMANDS.networkListTunnels,
    undefined,
    () => clone(previewStore.tunnels),
  );
}

export async function networkCheckSiteExposure(
  localUrl: string,
  siteId?: string | null,
): Promise<IpcResult<TunnelExposureCheck>> {
  return invokeCommand<TunnelExposureCheck>(
    PHASE4_IPC_COMMANDS.networkCheckSiteExposure,
    { siteId: siteId ?? null, localUrl },
    () => evaluateExposurePreview(localUrl, siteId),
  );
}

export async function networkStartCloudflareTunnel(
  request: StartTunnelRequest,
): Promise<IpcResult<TunnelSessionRecord>> {
  return invokeCommand<TunnelSessionRecord>(
    PHASE4_IPC_COMMANDS.networkStartCloudflareTunnel,
    { request },
    () => {
      const exposure = evaluateExposurePreview(
        request.localUrl,
        request.siteId,
        request.siteDomain,
      );

      if (exposure.blockedDatabasePort) {
        throw makeError(
          'ERR_VHOST_INVALID',
          exposure.blockedReason ??
            `Public exposure of database port :${exposure.targetPort} is blocked.`,
          'Only HTTP/HTTPS web application endpoints may be shared through Cloudflare Tunnels in v1.0.',
        );
      }

      if (exposure.appDebugEnabled && !request.acknowledgeAppDebug) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'APP_DEBUG=true is active on the target site. Acknowledge the public exposure risk before starting the tunnel.',
          'Disable APP_DEBUG in .env or explicitly confirm the exposure guard checkbox.',
        );
      }

      if (request.mode === 'named') {
        const profileName = request.tokenProfileName?.trim();
        if (!profileName) {
          throw makeError(
            'ERR_VHOST_INVALID',
            'Select or save a DPAPI Zero Trust token profile before starting a Named Tunnel.',
          );
        }
        if (!previewStore.tunnelTokens.has(profileName)) {
          throw makeError(
            'ERR_VHOST_INVALID',
            `Zero Trust token profile "${profileName}" was not found in Windows DPAPI storage.`,
            'Save the tunnel token profile first.',
          );
        }
      }

      previewStore.tunnelCounter += 1;
      previewStore.pidCounter += 1;
      const num = previewStore.tunnelCounter;
      const slug = PREVIEW_QUICK_SLUGS[(num - 1) % PREVIEW_QUICK_SLUGS.length]!;
      const sessionId = `tun-${num}-${slug}`;
      const startedAt = nowIso();

      const expiryMinutes =
        request.mode === 'named'
          ? null
          : request.expiryMinutes === undefined
            ? 120
            : request.expiryMinutes;
      const expiresAtUtc =
        expiryMinutes !== null && expiryMinutes > 0
          ? new Date(Date.now() + expiryMinutes * 60_000).toISOString()
          : null;

      const publicUrl =
        request.mode === 'named'
          ? `https://${(request.tokenProfileName ?? 'app').trim().toLowerCase().replace(/[^a-z0-9-]/g, '-')}.cfargotunnel.com`
          : `https://${slug}-${100 + num}.trycloudflare.com`;

      const initialLogs = [
        `[${startedAt}] Starting cloudflared (${request.mode === 'quick' ? 'Quick Tunnel' : `Named Tunnel: ${request.tokenProfileName}`}) for ${exposure.localUrl}`,
        `[${startedAt}] Connected to Cloudflare edge (protocol=quic, job_object=armed)`,
        `[${startedAt}] Public URL ready: ${publicUrl}`,
      ];
      if (exposure.appDebugEnabled) {
        initialLogs.push(
          `[${startedAt}] WARN APP_DEBUG=true acknowledged by user (auto-expire: ${expiryMinutes ? `${expiryMinutes}m` : 'manual'})`,
        );
      }

      const session: TunnelSessionRecord = {
        id: sessionId,
        mode: request.mode,
        siteId: exposure.siteId ?? null,
        siteDomain: exposure.siteDomain ?? null,
        localUrl: exposure.localUrl,
        publicUrl,
        state: 'active',
        pid: previewStore.pidCounter,
        appDebugWarning: exposure.appDebugEnabled,
        expiryMinutes,
        expiresAtUtc,
        startedAtUtc: startedAt,
        recentLogs: initialLogs,
        errorMessage: null,
      };

      previewStore.tunnels.unshift(session);
      return clone(session);
    },
  );
}

export async function networkStopTunnel(
  sessionId: string,
): Promise<IpcResult<TunnelSessionRecord>> {
  return invokeCommand<TunnelSessionRecord>(
    PHASE4_IPC_COMMANDS.networkStopTunnel,
    { sessionId },
    () => {
      const session = previewStore.tunnels.find((t) => t.id === sessionId);
      if (!session) {
        throw makeError(
          'ERR_PROCESS_START_FAILED',
          `Tunnel session "${sessionId}" was not found.`,
        );
      }

      const ts = nowIso();
      const line = `[${ts}] Tunnel stopped cleanly and child cloudflared process terminated.`;
      session.state = 'stopped';
      session.pid = null;
      session.recentLogs = [...session.recentLogs, line];

      emitTunnelLogEvent(session.id, {
        sessionId: session.id,
        timestampUtc: ts,
        stream: 'system',
        line,
        publicUrl: session.publicUrl ?? null,
        state: 'stopped',
      });

      return clone(session);
    },
  );
}

export async function networkStopAllTunnels(): Promise<IpcResult<number>> {
  return invokeCommand<number>(
    PHASE4_IPC_COMMANDS.networkStopAllTunnels,
    undefined,
    () => {
      let stoppedCount = 0;
      const ts = nowIso();
      for (const session of previewStore.tunnels) {
        if (session.state === 'active' || session.state === 'starting') {
          session.state = 'stopped';
          session.pid = null;
          const line = `[${ts}] Global kill-switch executed: tunnel stopped cleanly.`;
          session.recentLogs = [...session.recentLogs, line];
          emitTunnelLogEvent(session.id, {
            sessionId: session.id,
            timestampUtc: ts,
            stream: 'system',
            line,
            publicUrl: session.publicUrl ?? null,
            state: 'stopped',
          });
          stoppedCount += 1;
        }
      }
      return stoppedCount;
    },
  );
}

export async function networkGenerateQrSvg(
  content: string,
): Promise<IpcResult<QrSvgResult>> {
  return invokeCommand<QrSvgResult>(
    PHASE4_IPC_COMMANDS.networkGenerateQrSvg,
    { content },
    () => {
      const trimmed = content.trim();
      if (!trimmed) {
        throw makeError('ERR_VHOST_INVALID', 'QR content cannot be empty.');
      }
      return buildMonochromeQrSvg(trimmed);
    },
  );
}

export async function networkTunnelStreamSubscribe(
  sessionId: string,
  onEvent: (event: TunnelLogEvent) => void,
): Promise<IpcResult<() => void>> {
  if (!isTauriRuntime()) {
    const session = previewStore.tunnels.find((t) => t.id === sessionId);
    if (!session) {
      return {
        ok: false,
        error: makeError(
          'ERR_PROCESS_START_FAILED',
          `Tunnel session "${sessionId}" was not found.`,
        ),
      };
    }

    let listeners = previewStore.tunnelStreamListeners.get(sessionId);
    if (!listeners) {
      listeners = new Set();
      previewStore.tunnelStreamListeners.set(sessionId, listeners);
    }
    listeners.add(onEvent);

    let active = true;
    queueMicrotask(() => {
      if (!active) return;
      const current = previewStore.tunnels.find((t) => t.id === sessionId);
      if (!current) return;
      for (const line of current.recentLogs) {
        if (!active) return;
        onEvent({
          sessionId: current.id,
          timestampUtc: current.startedAtUtc,
          stream: line.includes('WARN') ? 'stderr' : 'stdout',
          line,
          publicUrl: current.publicUrl ?? null,
          state: current.state,
        });
      }
    });

    const unsubscribe = () => {
      active = false;
      previewStore.tunnelStreamListeners.get(sessionId)?.delete(onEvent);
    };

    return { ok: true, data: unsubscribe };
  }

  try {
    const { Channel, invoke } = await import('@tauri-apps/api/core');
    let active = true;
    const channel = new Channel<TunnelLogEvent>();
    channel.onmessage = (message) => {
      if (active) {
        onEvent(message);
      }
    };

    await invoke<void>(PHASE4_IPC_COMMANDS.networkTunnelStreamSubscribe, {
      sessionId,
      onEvent: channel,
    });

    return {
      ok: true,
      data: () => {
        active = false;
      },
    };
  } catch (err) {
    return { ok: false, error: normalizeMyEnvError(err) };
  }
}

export async function networkSaveTunnelToken(
  profileName: string,
  token: string,
): Promise<IpcResult<SavedTunnelTokenInfo>> {
  return invokeCommand<SavedTunnelTokenInfo>(
    PHASE4_IPC_COMMANDS.networkSaveTunnelToken,
    { profileName, token },
    () => {
      const cleanName = profileName.trim();
      const cleanToken = token.trim();
      if (!cleanName) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'Token profile name is required.',
          'Provide a profile name such as "staging-zero-trust".',
        );
      }
      if (!cleanToken) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'Cloudflare Zero Trust tunnel token cannot be empty.',
        );
      }

      // Security invariant: store only metadata in preview store, never echo plaintext token.
      const info: SavedTunnelTokenInfo = {
        profileName: cleanName,
        storedViaDpapi: true,
        updatedAtUtc: nowIso(),
      };
      previewStore.tunnelTokens.set(cleanName, info);
      return clone(info);
    },
  );
}

// ============================================================================
// Domain C IPC Wrappers — Visual Hosts & Local Wildcard DNS :53 (9 Commands)
// ============================================================================

export async function networkSaveHostsEntries(
  request: SaveHostsRequest,
): Promise<IpcResult<HostsSaveResult>> {
  return invokeCommand<HostsSaveResult>(
    PHASE4_IPC_COMMANDS.networkSaveHostsEntries,
    { request },
    () => {
      const managedEntries = request.managedEntries
        .map((e) => ({ ip: e.ip.trim(), hostname: e.hostname.trim().toLowerCase() }))
        .filter((e) => e.ip.length > 0 && e.hostname.length > 0);
      const customEntries =
        request.customEntries !== undefined && request.customEntries !== null
          ? request.customEntries
              .map((e) => ({ ip: e.ip.trim(), hostname: e.hostname.trim().toLowerCase() }))
              .filter((e) => e.ip.length > 0 && e.hostname.length > 0)
          : previewStore.hostsDocument.customEntries;

      if (request.includeIpv6Loopback) {
        for (const entry of [...managedEntries]) {
          if (
            entry.ip === '127.0.0.1' &&
            !managedEntries.some((m) => m.ip === '::1' && m.hostname === entry.hostname)
          ) {
            managedEntries.push({ ip: '::1', hostname: entry.hostname });
          }
        }
      }

      previewStore.hostsDocument = {
        managedEntries,
        customEntries,
        rawLineCount: 16 + managedEntries.length + customEntries.length,
      };

      return {
        applied: request.writeHostsEnabled,
        pendingElevation: false,
        managedCount: managedEntries.length,
        customCount: customEntries.length,
        message: request.writeHostsEnabled
          ? `Updated MyEnv Managed Block (${managedEntries.length} entries) cleanly.`
          : 'Saved hosts preferences with Write hosts disabled.',
        document: clone(previewStore.hostsDocument),
      };
    },
  );
}

export async function networkListHostsProfiles(): Promise<
  IpcResult<HostsProfileRecord[]>
> {
  return invokeCommand<HostsProfileRecord[]>(
    PHASE4_IPC_COMMANDS.networkListHostsProfiles,
    undefined,
    () => clone(previewStore.hostsProfiles),
  );
}

export async function networkSaveHostsProfile(
  request: SaveHostsProfileRequest,
): Promise<IpcResult<HostsProfileRecord>> {
  return invokeCommand<HostsProfileRecord>(
    PHASE4_IPC_COMMANDS.networkSaveHostsProfile,
    { request },
    () => {
      const name = request.name.trim();
      if (!name) {
        throw makeError('ERR_VHOST_INVALID', 'Hosts profile name is required.');
      }

      const existingIdx = request.id
        ? previewStore.hostsProfiles.findIndex((p) => p.id === request.id)
        : -1;

      if (existingIdx >= 0) {
        const updated: HostsProfileRecord = {
          id: previewStore.hostsProfiles[existingIdx]!.id,
          name,
          description: request.description.trim(),
          managedEntries: clone(request.managedEntries),
          customEntries: clone(request.customEntries),
          updatedAtUtc: nowIso(),
        };
        previewStore.hostsProfiles[existingIdx] = updated;
        return clone(updated);
      }

      previewStore.hostsProfileCounter += 1;
      const created: HostsProfileRecord = {
        id: `profile-${previewStore.hostsProfileCounter}`,
        name,
        description: request.description.trim(),
        managedEntries: clone(request.managedEntries),
        customEntries: clone(request.customEntries),
        updatedAtUtc: nowIso(),
      };
      previewStore.hostsProfiles.unshift(created);
      return clone(created);
    },
  );
}

export async function networkApplyHostsProfile(
  profileId: string,
): Promise<IpcResult<HostsSaveResult>> {
  return invokeCommand<HostsSaveResult>(
    PHASE4_IPC_COMMANDS.networkApplyHostsProfile,
    { profileId },
    () => {
      const profile = previewStore.hostsProfiles.find((p) => p.id === profileId);
      if (!profile) {
        throw makeError('ERR_INTERNAL', `Hosts profile "${profileId}" was not found.`);
      }

      previewStore.hostsDocument = {
        managedEntries: clone(profile.managedEntries),
        customEntries: clone(profile.customEntries),
        rawLineCount: 16 + profile.managedEntries.length + profile.customEntries.length,
      };

      return {
        applied: true,
        pendingElevation: false,
        managedCount: profile.managedEntries.length,
        customCount: profile.customEntries.length,
        message: `Applied hosts profile "${profile.name}".`,
        document: clone(previewStore.hostsDocument),
      };
    },
  );
}

export async function networkDeleteHostsProfile(
  profileId: string,
): Promise<IpcResult<boolean>> {
  return invokeCommand<boolean>(
    PHASE4_IPC_COMMANDS.networkDeleteHostsProfile,
    { profileId },
    () => {
      const before = previewStore.hostsProfiles.length;
      previewStore.hostsProfiles = previewStore.hostsProfiles.filter(
        (p) => p.id !== profileId,
      );
      return previewStore.hostsProfiles.length < before;
    },
  );
}

export async function networkFlushDns(): Promise<IpcResult<FlushDnsResult>> {
  return invokeCommand<FlushDnsResult>(
    PHASE4_IPC_COMMANDS.networkFlushDns,
    undefined,
    () => ({
      flushed: true,
      method: 'ipconfig /flushdns',
      message: 'Flushed Windows DNS resolver cache cleanly.',
    }),
  );
}

export async function networkDnsStatus(): Promise<IpcResult<EmbeddedDnsStatus>> {
  return invokeCommand<EmbeddedDnsStatus>(
    PHASE4_IPC_COMMANDS.networkDnsStatus,
    undefined,
    () => clone(previewStore.dnsStatus),
  );
}

export async function networkToggleLocalDns(
  enabled: boolean,
  tld?: string | null,
  port?: number | null,
): Promise<IpcResult<EmbeddedDnsStatus>> {
  return invokeCommand<EmbeddedDnsStatus>(
    PHASE4_IPC_COMMANDS.networkToggleLocalDns,
    {
      enabled,
      tld: tld ?? null,
      port: port ?? null,
    },
    () => {
      const cleanTld = (tld?.trim() || previewStore.dnsStatus.tld).replace(/^\.+/, '');
      const nextPort =
        typeof port === 'number' && Number.isFinite(port)
          ? Math.trunc(port)
          : previewStore.dnsStatus.port;

      previewStore.dnsStatus.tld = cleanTld || 'test';
      previewStore.dnsStatus.port = nextPort;
      previewStore.dnsStatus.running = enabled;

      if (enabled) {
        const ts = nowIso();
        previewStore.dnsStatus.nicSnapshotArmed = true;
        previewStore.dnsStatus.nicSnapshotCapturedAt = ts;
        previewStore.dnsStatus.adapters = previewStore.originalAdapters.map((adapter, idx) =>
          idx === 0
            ? {
                ...adapter,
                ipv4Servers: ['127.0.0.1', ...adapter.ipv4Servers.filter((s) => s !== '127.0.0.1')],
              }
            : clone(adapter),
        );
        previewStore.dnsStatus.queriesHandled += 2;
        previewStore.dnsStatus.recentQueries = [
          {
            timestampUtc: ts,
            queryName: `api.shop.${previewStore.dnsStatus.tld}`,
            recordType: 'A',
            resolvedIp: '127.0.0.1',
            source: 'wildcard_local',
          },
          {
            timestampUtc: ts,
            queryName: `preview.docs.${previewStore.dnsStatus.tld}`,
            recordType: 'A',
            resolvedIp: '127.0.0.1',
            source: 'wildcard_local',
          },
          ...previewStore.dnsStatus.recentQueries.slice(0, 18),
        ];
      } else {
        // Automatic NIC DNS restore on stop
        previewStore.dnsStatus.adapters = clone(previewStore.originalAdapters);
        previewStore.dnsStatus.nicSnapshotArmed = false;
      }

      return clone(previewStore.dnsStatus);
    },
  );
}

export async function networkRestoreNicDns(): Promise<
  IpcResult<EmbeddedDnsStatus>
> {
  return invokeCommand<EmbeddedDnsStatus>(
    PHASE4_IPC_COMMANDS.networkRestoreNicDns,
    undefined,
    () => {
      previewStore.dnsStatus.running = false;
      previewStore.dnsStatus.nicSnapshotArmed = false;
      previewStore.dnsStatus.adapters = clone(previewStore.originalAdapters);
      return clone(previewStore.dnsStatus);
    },
  );
}

// ============================================================================
// Domain D IPC Wrappers — DPAPI Proxy & Multi-Runtime Local CA (7 Commands)
// ============================================================================

export async function networkGetProxyConfig(): Promise<
  IpcResult<ProxyConfigView>
> {
  return invokeCommand<ProxyConfigView>(
    PHASE4_IPC_COMMANDS.networkGetProxyConfig,
    undefined,
    () => ({
      ...clone(previewStore.proxyConfig),
      powershellSnippet: buildPowershellProxySnippet(previewStore.proxyConfig),
    }),
  );
}

export async function networkSaveProxyConfig(
  request: SaveProxyConfigRequest,
): Promise<IpcResult<ProxyConfigView>> {
  return invokeCommand<ProxyConfigView>(
    PHASE4_IPC_COMMANDS.networkSaveProxyConfig,
    { request },
    () => {
      const httpProxyUrl = request.httpProxyUrl.trim();
      const socks5ProxyUrl = request.socks5ProxyUrl.trim();

      if (httpProxyUrl && !/^https?:\/\//i.test(httpProxyUrl)) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'HTTP proxy URL must start with http:// or https://.',
        );
      }
      if (socks5ProxyUrl && !/^socks5h?:\/\//i.test(socks5ProxyUrl)) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'SOCKS5 proxy URL must start with socks5:// or socks5h://.',
        );
      }

      const hasNewPassword = Boolean(request.password && request.password.length > 0);
      const clearCreds = Boolean(request.clearCredentials);

      previewStore.proxyConfig.httpProxyUrl = httpProxyUrl;
      previewStore.proxyConfig.socks5ProxyUrl = socks5ProxyUrl;
      previewStore.proxyConfig.noProxy = request.noProxy.trim();
      previewStore.proxyConfig.proxyAuthEnabled = Boolean(request.proxyAuthEnabled);
      previewStore.proxyConfig.username = clearCreds
        ? ''
        : (request.username ?? previewStore.proxyConfig.username).trim();

      if (clearCreds) {
        previewStore.proxyConfig.hasStoredCredentials = false;
        previewStore.proxyConfig.storedViaDpapi = false;
      } else if (hasNewPassword) {
        // Security invariant: never store or return plaintext password in preview view.
        previewStore.proxyConfig.hasStoredCredentials = true;
        previewStore.proxyConfig.storedViaDpapi = true;
      }

      return {
        ...clone(previewStore.proxyConfig),
        powershellSnippet: buildPowershellProxySnippet(previewStore.proxyConfig),
      };
    },
  );
}

export async function networkTestProxyLatency(
  targetUrl?: string | null,
): Promise<IpcResult<ProxyLatencyResult>> {
  return invokeCommand<ProxyLatencyResult>(
    PHASE4_IPC_COMMANDS.networkTestProxyLatency,
    { targetUrl: targetUrl ?? null },
    () => {
      const resolvedTarget = targetUrl?.trim() || 'https://cloudflare.com/cdn-cgi/trace';
      const proxySummary =
        previewStore.proxyConfig.httpProxyUrl ||
        previewStore.proxyConfig.socks5ProxyUrl ||
        'Direct (no proxy configured)';

      return {
        reachable: true,
        targetUrl: resolvedTarget,
        proxySummary,
        latencyMs: previewStore.proxyConfig.httpProxyUrl ? 42 : 18,
        statusCode: 200,
        message: `Connected to ${resolvedTarget} via ${proxySummary}.`,
      };
    },
  );
}

export async function networkListSiteCerts(): Promise<
  IpcResult<SiteCertInventoryItem[]>
> {
  return invokeCommand<SiteCertInventoryItem[]>(
    PHASE4_IPC_COMMANDS.networkListSiteCerts,
    undefined,
    () => clone(previewStore.siteCerts),
  );
}

export async function networkReissueSiteCerts(
  domains?: string[] | null,
): Promise<IpcResult<RenewAllCertsResult>> {
  return invokeCommand<RenewAllCertsResult>(
    PHASE4_IPC_COMMANDS.networkReissueSiteCerts,
    { domains: domains ?? null },
    () => {
      const targetSet =
        domains && domains.length > 0
          ? new Set(domains.map((d) => d.trim().toLowerCase()))
          : null;
      const renewedDate = new Date(Date.now() + 730 * 86_400_000).toISOString();
      let renewedCount = 0;

      for (const cert of previewStore.siteCerts) {
        if (!targetSet || targetSet.has(cert.domain.toLowerCase())) {
          cert.notAfterUtc = renewedDate;
          cert.daysRemaining = 730;
          cert.isExpiringSoon = false;
          cert.sha256Thumbprint = deterministicHex64(
            `cert-renewed:${cert.domain}:${renewedDate}`,
          );
          renewedCount += 1;
        }
      }

      return {
        renewedCount,
        failedDomains: [],
        certs: clone(previewStore.siteCerts),
        message: `Renewed ${renewedCount} local SAN certificate(s) cleanly.`,
      };
    },
  );
}

export async function networkExportRootCa(
  destinationDir?: string | null,
): Promise<IpcResult<RootCaExportResult>> {
  return invokeCommand<RootCaExportResult>(
    PHASE4_IPC_COMMANDS.networkExportRootCa,
    { destinationDir: destinationDir ?? null },
    () => {
      const cleanDest = (destinationDir?.trim() || 'C:\\Users\\dev\\Downloads').replace(
        /[\\/]+$/,
        '',
      );
      const exportedPath = `${cleanDest}\\MyEnv-Root-CA.crt`;
      return {
        sourcePath: PREVIEW_ROOT_CA_PATH,
        exportedPath,
        sha256Thumbprint: PREVIEW_ROOT_CA_SHA256,
        message: `Exported MyEnv Root CA certificate to ${exportedPath}.`,
      };
    },
  );
}

export async function networkRetrustAllRuntimes(): Promise<
  IpcResult<RetrustRuntimesResult>
> {
  return invokeCommand<RetrustRuntimesResult>(
    PHASE4_IPC_COMMANDS.networkRetrustAllRuntimes,
    undefined,
    () => {
      const updatedRuntimes: string[] = [];
      for (const runtime of previewStore.caRuntimes) {
        if (runtime.state !== 'trusted') {
          runtime.state = 'trusted';
          runtime.detail = `Trusted via ${PREVIEW_COMBINED_BUNDLE_PATH}.`;
          runtime.remediationHint = null;
          updatedRuntimes.push(runtime.runtime);
        }
      }

      return {
        updatedRuntimes,
        pendingElevationRuntimes: [],
        combinedBundlePath: PREVIEW_COMBINED_BUNDLE_PATH,
        matrix: {
          rootCaExists: true,
          rootCaPath: PREVIEW_ROOT_CA_PATH,
          rootCaSha256: PREVIEW_ROOT_CA_SHA256,
          checkedAtUtc: nowIso(),
          runtimes: clone(previewStore.caRuntimes),
        },
        message: `Verified and synced Local Root CA trust across all ${previewStore.caRuntimes.length} runtimes.`,
      };
    },
  );
}
