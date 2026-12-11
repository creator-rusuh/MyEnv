import {
  invokeCommand,
  type IpcResult,
  type MyEnvError,
} from './ipc';
import { validateConfigSyntax } from './phase2Ipc';

// ============================================================================
// Phase 3 Frozen IPC Command Registry (All 5 Domains)
// ============================================================================

export const PHASE3_IPC_COMMANDS = {
  // Domain A — Sites, VHost, Folder Park, myenv.json, .env, Workers & Git
  sitesList: 'sites_list',
  sitesCreate: 'sites_create',
  sitesUpdate: 'sites_update',
  sitesDelete: 'sites_delete',
  sitesParkDir: 'sites_park_dir',
  sitesUnparkDir: 'sites_unpark_dir',
  sitesSyncMyenvJson: 'sites_sync_myenv_json',
  sitesReadEnvMasked: 'sites_read_env_masked',
  sitesSaveEnvEntries: 'sites_save_env_entries',
  sitesListProcesses: 'sites_list_processes',
  sitesUpsertProcess: 'sites_upsert_process',
  sitesControlProcess: 'sites_control_process',
  sitesGetVhost: 'sites_get_vhost',
  sitesSaveVhostTemplate: 'sites_save_vhost_template',
  gitStatus: 'git_status',
  gitStageToggle: 'git_stage_toggle',
  gitCommit: 'git_commit',
  gitSwitchBranch: 'git_switch_branch',
  gitPullPush: 'git_pull_push',

  // Domain B — Startup Groups (08) & Hybrid System Tray (23/31)
  startupGroupsList: 'startup_groups_list',
  startupGroupsSave: 'startup_groups_save',
  startupGroupsDelete: 'startup_groups_delete',
  startupGroupsValidateConflicts: 'startup_groups_validate_conflicts',
  startupGroupsStart: 'startup_groups_start',
  startupGroupsStop: 'startup_groups_stop',
  startupGroupsSetDefault: 'startup_groups_set_default',
  trayGetState: 'tray_get_state',
  traySetStyle: 'tray_set_style',
  trayShowMainWindow: 'tray_show_main_window',
  trayQuitApp: 'tray_quit_app',

  // Domain C — Environment (.myenv CLI Auto-Switch & Windows PATH, 13)
  environmentListAllowlist: 'environment_list_allowlist',
  environmentTrustProjectDir: 'environment_trust_project_dir',
  environmentRemoveAllowlistDir: 'environment_remove_allowlist_dir',
  environmentInspectShellHooks: 'environment_inspect_shell_hooks',
  environmentInstallShellHook: 'environment_install_shell_hook',
  environmentUninstallShellHook: 'environment_uninstall_shell_hook',
  environmentListPathEntries: 'environment_list_path_entries',
  environmentSaveUserPath: 'environment_save_user_path',
  environmentGetToolchains: 'environment_get_toolchains',

  // Domain D — 6 Portable Native Databases (12, 42A, 42B)
  databasesListEngines: 'databases_list_engines',
  databasesList: 'databases_list',
  databasesCreate: 'databases_create',
  databasesDropTypedConfirm: 'databases_drop_typed_confirm',
  databasesListSnapshots: 'databases_list_snapshots',
  databasesCreateSnapshot: 'databases_create_snapshot',
  databasesRestoreSnapshotSafe: 'databases_restore_snapshot_safe',
  databasesToggleMongoRs0: 'databases_toggle_mongo_rs0',
  databasesOpenAdminUi: 'databases_open_admin_ui',

  // Domain E — Live Dashboard Topology & Global Controls (01-04, 46)
  dashboardGetTopology: 'dashboard_get_topology',
  dashboardSwitchGlobalPhp: 'dashboard_switch_global_php',
  dashboardReapplyAll: 'dashboard_reapply_all',
  dashboardReloadAll: 'dashboard_reload_all',
  dashboardStopAll: 'dashboard_stop_all',
} as const;

export const MASKED_ENV_SENTINEL = '••••••••';

// ============================================================================
// Domain A DTOs — Sites, VHost, Folder Park, myenv.json, .env, Workers & Git
// ============================================================================

export type SiteType = 'php' | 'node' | 'static' | 'proxy' | 'parked';

export type SiteFramework =
  | 'laravel'
  | 'wordpress'
  | 'vite'
  | 'nextjs'
  | 'node'
  | 'php'
  | 'static'
  | 'custom';

export type SiteProcessKind =
  | 'dev_server'
  | 'queue_worker'
  | 'reverb'
  | 'custom_script';

export type SiteProcessStatus = 'stopped' | 'running' | 'error';
export type VhostEngine = 'nginx' | 'apache' | 'caddy';
export type VhostRewritePreset = 'laravel' | 'wordpress' | 'spa' | 'proxy' | 'custom';
export type SiteDbChoice = 'mysql' | 'mariadb' | 'postgresql' | 'sqlite' | 'none';
export type SiteProcessAction = 'start' | 'stop' | 'restart' | 'delete';
export type GitPullPushAction = 'fetch' | 'pull' | 'push';

export interface SiteRecord {
  id: string;
  domain: string;
  rootPath: string;
  docRoot: string;
  framework: string;
  siteType: SiteType;
  phpVersion?: string | null;
  nodeVersion?: string | null;
  devExecutable?: string | null;
  devArgs: string[];
  devPort?: number | null;
  proxyTarget?: string | null;
  httpPort: number;
  httpsPort: number;
  sslEnabled: boolean;
  autoPrependDumps: boolean;
  enabled: boolean;
  isFavorite: boolean;
  parkedFromDir?: string | null;
  gitBranch?: string | null;
  memoryBytes: number;
  cpuPercent: number;
  activeProcessCount: number;
  createdAt: string;
  updatedAt: string;
}

export interface CreateSiteRequest {
  domain: string;
  rootPath: string;
  docRoot?: string | null;
  framework: string;
  siteType: SiteType;
  phpVersion?: string | null;
  nodeVersion?: string | null;
  devExecutable?: string | null;
  devArgs?: string[];
  devPort?: number | null;
  proxyTarget?: string | null;
  sslEnabled: boolean;
  dbEngine?: SiteDbChoice | null;
  createDatabaseName?: string | null;
  scaffoldFiles?: boolean;
}

export interface UpdateSiteRequest {
  id: string;
  domain?: string;
  docRoot?: string;
  framework?: string;
  siteType?: SiteType;
  phpVersion?: string | null;
  nodeVersion?: string | null;
  devExecutable?: string | null;
  devArgs?: string[];
  devPort?: number | null;
  proxyTarget?: string | null;
  sslEnabled?: boolean;
  autoPrependDumps?: boolean;
  enabled?: boolean;
  isFavorite?: boolean;
}

export interface SiteProvisionResult {
  site: SiteRecord;
  vhostPath: string;
  vhostEngine: VhostEngine;
  certIssued: boolean;
  hostsPendingElevation: boolean;
  warnings: string[];
}

export interface ParkDirResult {
  directory: string;
  discoveredCount: number;
  addedSites: SiteRecord[];
  skippedExistingDomains: string[];
}

export interface SiteProcessRecord {
  id: string;
  siteId: string;
  kind: SiteProcessKind;
  name: string;
  executable: string;
  args: string[];
  autoStart: boolean;
  restartPolicy: 'never' | 'on_failure' | 'always';
  pid?: number | null;
  status: SiteProcessStatus;
  memoryBytes: number;
  cpuPercent: number;
  lastStartedAt?: string | null;
}

export interface UpsertSiteProcessRequest {
  id?: string | null;
  siteId: string;
  kind: SiteProcessKind;
  name: string;
  executable: string;
  args: string[];
  autoStart: boolean;
  restartPolicy: 'never' | 'on_failure' | 'always';
}

export interface MyEnvProjectPhpConfig {
  version?: string | null;
  extensions: string[];
  ini: Record<string, string>;
}

export interface MyEnvProjectNodeConfig {
  version?: string | null;
  packageManager?: string | null;
}

export interface MyEnvProjectConfig {
  schemaVersion: number;
  php?: MyEnvProjectPhpConfig | null;
  node?: MyEnvProjectNodeConfig | null;
  services: string[];
  scripts: Record<string, string>;
}

export interface SiteProjectConfigSyncResult {
  siteId: string;
  myenvJsonPath: string;
  localOverridePath: string;
  hasLocalOverride: boolean;
  teamConfig: MyEnvProjectConfig;
  effectiveConfig: MyEnvProjectConfig;
  localOverriddenKeys: string[];
  validationWarnings: string[];
}

export interface MaskedEnvEntry {
  key: string;
  displayValue: string;
  isSecret: boolean;
  isMasked: boolean;
  lineNumber: number;
  comment?: string | null;
}

export interface SiteEnvDocument {
  siteId: string;
  envPath: string;
  exists: boolean;
  appDebugEnabled: boolean;
  entries: MaskedEnvEntry[];
}

export interface SaveEnvEntryInput {
  key: string;
  /** If `keepExistingIfMasked` is true and value equals mask sentinel, server preserves original plaintext on disk. */
  value: string;
  keepExistingIfMasked: boolean;
  deleted?: boolean;
}

export interface SiteVhostDocument {
  siteId: string;
  domain: string;
  engine: VhostEngine;
  vhostPath: string;
  content: string;
  preset: VhostRewritePreset;
  ipv6Enabled: boolean;
  syntaxValid: boolean;
  syntaxMessage: string;
  variablesUsed: string[];
}

export interface GitFileStatus {
  path: string;
  indexStatus: string;
  worktreeStatus: string;
  staged: boolean;
}

export interface GitStatusReport {
  siteId: string;
  isGitRepo: boolean;
  gitBinaryFound: boolean;
  branch: string;
  ahead: number;
  behind: number;
  clean: boolean;
  files: GitFileStatus[];
  branches: string[];
  lastCommitSummary?: string | null;
}

// ============================================================================
// Domain B DTOs — Startup Groups (08) & Hybrid System Tray (23/31)
// ============================================================================

export type StartupFailurePolicy = 'stop' | 'continue';
export type StartupItemType = 'service_version' | 'site_project';

export interface StartupGroupItemInput {
  itemType: StartupItemType;
  targetId: string;
  versionTag?: string | null;
}

export interface StartupGroupItemRecord {
  id: string;
  groupId: string;
  itemType: StartupItemType;
  targetId: string;
  versionTag?: string | null;
  sortOrder: number;
  resolvedPorts: number[];
  runtimeState: 'running' | 'stopped' | 'error';
}

export interface StartupGroupRecord {
  id: string;
  name: string;
  description: string;
  color: string;
  isDefault: boolean;
  failurePolicy: StartupFailurePolicy;
  sortOrder: number;
  runningCount: number;
  totalCount: number;
  items: StartupGroupItemRecord[];
  createdAt: string;
}

export interface SaveStartupGroupRequest {
  id?: string | null;
  name: string;
  description: string;
  color: string;
  isDefault: boolean;
  failurePolicy: StartupFailurePolicy;
  items: StartupGroupItemInput[];
}

export interface StartupGroupConflict {
  port: number;
  protocol: 'tcp' | 'udp';
  leftItem: string;
  rightItem: string;
  reason: string;
}

export interface StartupGroupConflictReport {
  hasConflicts: boolean;
  conflicts: StartupGroupConflict[];
}

export interface StartupGroupStepResult {
  itemType: StartupItemType;
  targetId: string;
  versionTag?: string | null;
  ok: boolean;
  message: string;
}

export interface StartupGroupExecutionResult {
  groupId: string;
  groupName: string;
  action: 'start' | 'stop';
  allSucceeded: boolean;
  haltedEarly: boolean;
  steps: StartupGroupStepResult[];
}

export type TrayStyleMode = 'classic' | 'modern_popover';

export interface TrayServiceSummary {
  id: string;
  name: string;
  version: string;
  portSummary: string;
  running: boolean;
}

export interface TrayStateSnapshot {
  style: TrayStyleMode;
  defaultGroupId: string;
  defaultGroupName: string;
  masterPowerOn: boolean;
  runningCount: number;
  totalCount: number;
  activeSitesCount: number;
  helperStatus: 'daemon_active' | 'uac_mode' | 'degraded';
  services: TrayServiceSummary[];
}

// ============================================================================
// Domain C DTOs — Environment (.myenv CLI Auto-Switch & Windows PATH, 13)
// ============================================================================

export interface MyEnvAllowlistEntry {
  path: string;
  addedAt: string;
  hasMyenvFile: boolean;
  detectedEnv: Record<string, string>;
}

export type ShellKind = 'powershell5' | 'powershell7' | 'git_bash';

export interface ShellHookStatus {
  shell: ShellKind;
  displayName: string;
  profilePath: string;
  installed: boolean;
  available: boolean;
  executionPolicy?: string | null;
  requiresPolicyConsent: boolean;
  policyPreviewCommand?: string | null;
  hookSnippetPreview: string;
}

export interface WindowsPathEntry {
  index: number;
  rawPath: string;
  scope: 'user' | 'system';
  existsOnDisk: boolean;
  isDuplicate: boolean;
  isMyenvManaged: boolean;
}

export interface WindowsPathSnapshot {
  userEntries: WindowsPathEntry[];
  systemEntries: WindowsPathEntry[];
  previousUserPathRaw: string;
  staleCount: number;
  duplicateCount: number;
}

export interface DevToolchainSummary {
  id: 'composer' | 'pie' | 'xdebug' | 'git_gh';
  name: string;
  installed: boolean;
  version?: string | null;
  binaryPath?: string | null;
  enabled: boolean;
  note: string;
}

// ============================================================================
// Domain D DTOs — 6 Portable Native Databases (12, 42A, 42B)
// ============================================================================

export type PortableDbEngineId =
  | 'mysql'
  | 'mariadb'
  | 'postgresql'
  | 'sqlite'
  | 'mongodb'
  | 'qdrant';

export interface DbEngineStatus {
  engine: PortableDbEngineId;
  name: string;
  version: string;
  installed: boolean;
  running: boolean;
  port?: number | null;
  secondaryPort?: number | null;
  namedPipe?: string | null;
  dataDir: string;
  dataDirLocked: boolean;
  dataDirGuardReason: string;
  mongoReplicaSetRs0: boolean;
  databaseCount: number;
  dsnExample: string;
}

export interface DatabaseItem {
  engine: PortableDbEngineId;
  name: string;
  sizeBytes: number;
  tablesOrCollections: number;
  filePath?: string | null;
  charset?: string | null;
  snapshotCount: number;
  isSystemDb: boolean;
}

export interface DbSnapshotRecord {
  id: string;
  siteId?: string | null;
  engine: PortableDbEngineId;
  databaseName: string;
  label: string;
  filePath: string;
  isPreRestoreSafety: boolean;
  sizeBytes: number;
  createdAt: string;
}

export interface RestoreSnapshotResult {
  restoredSnapshotId: string;
  engine: PortableDbEngineId;
  databaseName: string;
  safetySnapshot?: DbSnapshotRecord | null;
  message: string;
}

export interface DropDatabaseResult {
  engine: PortableDbEngineId;
  databaseName: string;
  dropped: boolean;
  preservedSnapshotsCount: number;
  backupsDir: string;
}

export type AdminUiKind =
  | 'dbgate'
  | 'adminer'
  | 'phpmyadmin'
  | 'qdrant_dashboard'
  | 'tableplus'
  | 'dbeaver'
  | 'datagrip'
  | 'copy_dsn';

export interface AdminUiLaunchResult {
  tool: AdminUiKind;
  engine: PortableDbEngineId;
  databaseName?: string | null;
  launched: boolean;
  fallbackUsed?: AdminUiKind | null;
  targetUrlOrDsn: string;
  message: string;
}

// ============================================================================
// Domain E DTOs — Live Dashboard Topology & Global Controls (01-04, 46)
// ============================================================================

export interface DashboardServiceNode {
  id: string;
  name: string;
  category: string;
  version: string;
  installedVersions: string[];
  running: boolean;
  pid?: number | null;
  ports: number[];
  memoryBytes: number;
  cpuPercent: number;
  configPath: string;
  dataDirProtected: boolean;
}

export interface DashboardTopologySnapshot {
  activeWebServer: string;
  activeWebServerVersion: string;
  webServerRunning: boolean;
  globalPhpVersion: string;
  availablePhpVersions: string[];
  phpFastcgiPort: number;
  phpXdebugPort: number;
  activeNodeVersion: string;
  activeGroupId: string;
  activeGroupName: string;
  masterPowerOn: boolean;
  runningServicesCount: number;
  totalServicesCount: number;
  helperStatus: 'daemon_active' | 'uac_mode' | 'degraded';
  frameworkBreakdown: Record<string, number>;
  secondaryRuntimes: Array<{
    id: string;
    name: string;
    version: string;
    installed: boolean;
  }>;
  services: DashboardServiceNode[];
  sites: SiteRecord[];
  allocatedPortsCount: number;
}

export interface DashboardActionResult {
  action: 'switch_global_php' | 'reapply_all' | 'reload_all' | 'stop_all';
  affectedSites: number;
  affectedServices: number;
  message: string;
  topology: DashboardTopologySnapshot;
}

// ============================================================================
// Stateful Browser-Preview Fallback Engine (Strict Contract Fidelity)
// ============================================================================

interface PreviewEnvEntry {
  key: string;
  value: string;
  comment?: string | null;
}

interface PreviewProjectConfigBundle {
  teamConfig: MyEnvProjectConfig;
  localOverride: Partial<MyEnvProjectConfig>;
  hasLocalOverride: boolean;
  localOverriddenKeys: string[];
}

interface Phase3PreviewStore {
  activeWebServer: VhostEngine;
  globalPhpVersion: string;
  availablePhpVersions: string[];
  activeNodeVersion: string;
  helperStatus: 'daemon_active' | 'uac_mode' | 'degraded';
  trayStyle: TrayStyleMode;
  services: DashboardServiceNode[];
  secondaryRuntimes: Array<{
    id: string;
    name: string;
    version: string;
    installed: boolean;
  }>;
  sites: SiteRecord[];
  parkedDirs: string[];
  siteProcesses: Record<string, SiteProcessRecord[]>;
  siteEnvs: Record<string, PreviewEnvEntry[]>;
  siteProjectConfigs: Record<string, PreviewProjectConfigBundle>;
  siteVhosts: Record<string, SiteVhostDocument>;
  siteGit: Record<string, GitStatusReport>;
  startupGroups: StartupGroupRecord[];
  allowlist: MyEnvAllowlistEntry[];
  shellHooks: ShellHookStatus[];
  userPathRawList: string[];
  previousUserPathRaw: string;
  systemPathRawList: string[];
  toolchains: DevToolchainSummary[];
  dbEngines: DbEngineStatus[];
  databases: Record<PortableDbEngineId, DatabaseItem[]>;
  snapshots: DbSnapshotRecord[];
}

const SECRET_KEY_RE = /(secret|password|passwd|pwd|token|api_key|app_key|private|auth|dsn|credential)/i;
const FORBIDDEN_SHELL_EXES = new Set([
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
]);

const SYSTEM_DATABASES = new Set([
  'mysql',
  'information_schema',
  'performance_schema',
  'sys',
  'postgres',
  'template0',
  'template1',
  'admin',
  'local',
  'config',
]);

const PHP_PORT_BANDS: Record<string, { fastcgi: number; xdebug: number }> = {
  '8.4.5': { fastcgi: 9500, xdebug: 9600 },
  '8.3.16': { fastcgi: 9510, xdebug: 9610 },
  '8.2.27': { fastcgi: 9520, xdebug: 9620 },
  '8.1.31': { fastcgi: 9530, xdebug: 9630 },
};

const SERVICE_DEFAULT_PORTS: Record<string, number[]> = {
  nginx: [80, 443],
  apache: [80, 443],
  caddy: [80, 443],
  php: [9500, 9600],
  nodejs: [5173],
  mysql: [3306],
  mariadb: [3307],
  postgresql: [5432],
  sqlite: [],
  mongodb: [27017],
  qdrant: [6333, 6334],
  redis: [6379],
  mailpit: [1025, 8025],
  meilisearch: [7700],
  ollama: [11434],
};

function makeError(
  code: MyEnvError['code'],
  message: string,
  remediation_hint?: string,
): MyEnvError {
  return { code, message, remediation_hint };
}

function isSecretKey(key: string): boolean {
  return SECRET_KEY_RE.test(key);
}

function nowIso(): string {
  return new Date().toISOString();
}

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function sanitizeVhostDomain(domain: string): string {
  const cleaned = domain
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9.-]/g, '');
  return cleaned || 'localhost.test';
}

function quoteVhostPath(rawPath: string): string {
  const cleaned = rawPath
    .replace(/[\r\n\0]/g, '')
    .replace(/\\/g, '/')
    .replace(/"/g, '');
  return `"${cleaned}"`;
}

function sanitizeVhostProxyTarget(
  proxyTarget: string | null | undefined,
  devPort: number | null | undefined,
): string {
  const safePort =
    typeof devPort === 'number' && Number.isInteger(devPort) && devPort > 0 && devPort <= 65535
      ? devPort
      : 3000;
  const fallback = `http://127.0.0.1:${safePort}`;
  const raw = proxyTarget?.trim();
  if (!raw) return fallback;
  if (
    raw.length > 256 ||
    !(raw.startsWith('http://') || raw.startsWith('https://')) ||
    /[\s\r\n\0;{}'"<>#]/.test(raw)
  ) {
    return fallback;
  }
  return raw;
}

export function generateDefaultVhostTemplate(
  site: Pick<SiteRecord, 'domain' | 'docRoot' | 'phpVersion' | 'devPort' | 'proxyTarget' | 'sslEnabled'> & {
    httpPort?: number;
    httpsPort?: number;
  },
  engine: VhostEngine,
  preset: VhostRewritePreset,
  ipv6Enabled: boolean,
  fastcgiPort = 9500,
): string {
  const safeDomain = sanitizeVhostDomain(site.domain);
  const quotedDocRoot = quoteVhostPath(site.docRoot);
  const quotedCertPath = quoteVhostPath(`C:/MyEnv/certs/${safeDomain}.crt`);
  const quotedKeyPath = quoteVhostPath(`C:/MyEnv/certs/${safeDomain}.key`);
  const safeProxyTarget = sanitizeVhostProxyTarget(site.proxyTarget, site.devPort);
  const safeFastcgiPort =
    Number.isInteger(fastcgiPort) && fastcgiPort > 0 && fastcgiPort <= 65535
      ? fastcgiPort
      : 9500;
  const httpPort =
    typeof site.httpPort === 'number' &&
    Number.isInteger(site.httpPort) &&
    site.httpPort > 0 &&
    site.httpPort <= 65535
      ? site.httpPort
      : 80;
  const httpsPort =
    typeof site.httpsPort === 'number' &&
    Number.isInteger(site.httpsPort) &&
    site.httpsPort > 0 &&
    site.httpsPort <= 65535
      ? site.httpsPort
      : 443;

  if (engine === 'nginx') {
    const locationBlock =
      preset === 'proxy'
        ? [
            `    location / {`,
            `        proxy_pass ${safeProxyTarget};`,
            `        proxy_http_version 1.1;`,
            `        proxy_set_header Host $host;`,
            `        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`,
            `        proxy_set_header X-Forwarded-Proto $scheme;`,
            `    }`,
          ].join('\n')
        : preset === 'spa'
          ? `    location / {\n        try_files $uri $uri/ /index.html;\n    }`
          : preset === 'custom'
            ? `    # Custom Nginx rewrite rules`
            : preset === 'wordpress'
              ? `    location / {\n        try_files $uri $uri/ /index.php?$args;\n    }\n    location ~ \\.php$ {\n        try_files $uri =404;\n        include fastcgi_params;\n        fastcgi_pass 127.0.0.1:${safeFastcgiPort};\n        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n    }`
              : `    location / {\n        try_files $uri $uri/ /index.php?$query_string;\n    }\n    location ~ \\.php$ {\n        try_files $uri =404;\n        include fastcgi_params;\n        fastcgi_pass 127.0.0.1:${safeFastcgiPort};\n        fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n    }`;

    return [
      `# MyEnv managed Nginx VHost (${preset}) for ${safeDomain}`,
      `server {`,
      `    listen 127.0.0.1:${httpPort};`,
      ipv6Enabled ? `    listen [::1]:${httpPort};` : '',
      site.sslEnabled ? `    listen 127.0.0.1:${httpsPort} ssl;` : `    # SSL disabled`,
      site.sslEnabled && ipv6Enabled ? `    listen [::1]:${httpsPort} ssl;` : '',
      `    server_name ${safeDomain};`,
      `    root ${quotedDocRoot};`,
      `    index index.php index.html;`,
      site.sslEnabled
        ? `    ssl_certificate ${quotedCertPath};\n    ssl_certificate_key ${quotedKeyPath};\n    ssl_protocols TLSv1.2 TLSv1.3;`
        : '',
      locationBlock,
      `}`,
    ]
      .filter((line) => line.length > 0)
      .join('\n');
  }

  if (engine === 'caddy') {
    const bindDirective = ipv6Enabled ? `    bind 127.0.0.1 ::1` : `    bind 127.0.0.1`;
    const handler =
      preset === 'proxy'
        ? `    reverse_proxy ${safeProxyTarget}`
        : preset === 'spa'
          ? `    try_files {path} /index.html\n    file_server`
          : preset === 'custom'
            ? `    # Custom Caddy rewrite rules\n    file_server`
            : `    php_fastcgi 127.0.0.1:${safeFastcgiPort}\n    file_server`;
    const scheme = site.sslEnabled ? 'https://' : 'http://';
    const port = site.sslEnabled ? httpsPort : httpPort;

    return [
      `# MyEnv managed Caddy VHost (${preset}) for ${safeDomain}`,
      `${scheme}${safeDomain}:${port} {`,
      bindDirective,
      `    root * ${quotedDocRoot}`,
      site.sslEnabled ? `    tls ${quotedCertPath} ${quotedKeyPath}` : '',
      handler,
      `}`,
    ]
      .filter((line) => line.length > 0)
      .join('\n');
  }

  // Apache httpd — strictly loopback-bound with Require local
  const port = site.sslEnabled ? httpsPort : httpPort;
  const sslDirectives = site.sslEnabled
    ? `    SSLEngine on\n    SSLCertificateFile ${quotedCertPath}\n    SSLCertificateKeyFile ${quotedKeyPath}`
    : '';
  const directoryBlock = [
    `    <Directory ${quotedDocRoot}>`,
    `        Options Indexes FollowSymLinks`,
    `        AllowOverride All`,
    `        Require local`,
    `    </Directory>`,
  ].join('\n');
  const rewriteRule =
    preset === 'proxy'
      ? `    ProxyPreserveHost On\n    ProxyPass / ${safeProxyTarget}/\n    ProxyPassReverse / ${safeProxyTarget}/`
      : preset === 'spa'
        ? `    RewriteEngine On\n    RewriteCond %{REQUEST_FILENAME} !-f\n    RewriteCond %{REQUEST_FILENAME} !-d\n    RewriteRule ^ /index.html [L]`
        : preset === 'wordpress'
          ? `    RewriteEngine On\n    RewriteBase /\n    RewriteCond %{REQUEST_FILENAME} !-f\n    RewriteCond %{REQUEST_FILENAME} !-d\n    RewriteRule . /index.php [L]`
          : preset === 'custom'
            ? `    # Custom Apache rewrite rules`
            : `    RewriteEngine On\n    RewriteCond %{REQUEST_FILENAME} !-f\n    RewriteCond %{REQUEST_FILENAME} !-d\n    RewriteRule ^ index.php [L]`;

  const renderApacheBlock = (bindHost: string) =>
    [
      `<VirtualHost ${bindHost}:${port}>`,
      `    ServerName ${safeDomain}`,
      `    DocumentRoot ${quotedDocRoot}`,
      sslDirectives,
      directoryBlock,
      rewriteRule,
      `</VirtualHost>`,
    ]
      .filter((line) => line.length > 0)
      .join('\n');

  return [
    `# MyEnv managed Apache VHost (${preset}) for ${safeDomain}`,
    renderApacheBlock('127.0.0.1'),
    ipv6Enabled ? renderApacheBlock('[::1]') : '',
  ]
    .filter((line) => line.length > 0)
    .join('\n');
}

function validateVhostContent(
  engine: VhostEngine,
  content: string,
): { valid: boolean; message: string } {
  const trimmed = content.trim();
  if (!trimmed) {
    return { valid: false, message: 'VHost configuration cannot be empty.' };
  }

  if (engine === 'nginx' || engine === 'caddy') {
    const diags = validateConfigSyntax(engine, content);
    const firstErr = diags.find((d) => d.severity === 'error');
    if (firstErr) {
      return {
        valid: false,
        message: `Line ${firstErr.line}: ${firstErr.message}`,
      };
    }
    return {
      valid: true,
      message:
        engine === 'nginx'
          ? 'nginx -t passed with 0 errors.'
          : 'caddy validate passed with 0 errors.',
    };
  }

  // Basic Apache VirtualHost balance check
  const openCount = (content.match(/<VirtualHost\b/gi) ?? []).length;
  const closeCount = (content.match(/<\/VirtualHost>/gi) ?? []).length;
  if (openCount === 0 || openCount !== closeCount) {
    return {
      valid: false,
      message: 'Unmatched <VirtualHost> block in Apache configuration.',
    };
  }
  return { valid: true, message: 'httpd -t passed with 0 errors.' };
}

function createInitialPhase3PreviewStore(): Phase3PreviewStore {
  const created = '2026-12-01T08:00:00Z';
  const updated = '2026-12-10T09:15:00Z';

  const services: DashboardServiceNode[] = [
    {
      id: 'nginx',
      name: 'Nginx',
      category: 'web_server',
      version: '1.27.4',
      installedVersions: ['1.27.4', '1.26.2'],
      running: true,
      pid: 4120,
      ports: [80, 443],
      memoryBytes: 14_680_064,
      cpuPercent: 0.3,
      configPath: 'C:\\MyEnv\\services\\nginx\\1.27.4\\conf\\nginx.conf',
      dataDirProtected: false,
    },
    {
      id: 'apache',
      name: 'Apache HTTP Server',
      category: 'web_server',
      version: '2.4.62',
      installedVersions: ['2.4.62'],
      running: false,
      pid: null,
      ports: [80, 443],
      memoryBytes: 0,
      cpuPercent: 0,
      configPath: 'C:\\MyEnv\\services\\apache\\2.4.62\\conf\\httpd.conf',
      dataDirProtected: false,
    },
    {
      id: 'caddy',
      name: 'Caddy',
      category: 'web_server',
      version: '2.8.4',
      installedVersions: ['2.8.4'],
      running: false,
      pid: null,
      ports: [80, 443],
      memoryBytes: 0,
      cpuPercent: 0,
      configPath: 'C:\\MyEnv\\services\\caddy\\2.8.4\\Caddyfile',
      dataDirProtected: false,
    },
    {
      id: 'php',
      name: 'PHP-FPM',
      category: 'language_runtime',
      version: '8.4.5',
      installedVersions: ['8.4.5', '8.3.16', '8.2.27'],
      running: true,
      pid: 4312,
      ports: [9500, 9600],
      memoryBytes: 39_845_888,
      cpuPercent: 0.6,
      configPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini',
      dataDirProtected: false,
    },
    {
      id: 'mysql',
      name: 'MySQL',
      category: 'database',
      version: '8.4.3',
      installedVersions: ['8.4.3', '8.0.40'],
      running: true,
      pid: 4580,
      ports: [3306],
      memoryBytes: 169_869_312,
      cpuPercent: 0.9,
      configPath: 'C:\\MyEnv\\services\\mysql\\8.4.3\\my.ini',
      dataDirProtected: true,
    },
    {
      id: 'mariadb',
      name: 'MariaDB',
      category: 'database',
      version: '11.4.4',
      installedVersions: ['11.4.4'],
      running: true,
      pid: 4710,
      ports: [3307],
      memoryBytes: 123_731_968,
      cpuPercent: 0.4,
      configPath: 'C:\\MyEnv\\services\\mariadb\\11.4.4\\my.ini',
      dataDirProtected: true,
    },
    {
      id: 'postgresql',
      name: 'PostgreSQL',
      category: 'database',
      version: '17.2',
      installedVersions: ['17.2', '16.6'],
      running: false,
      pid: null,
      ports: [5432],
      memoryBytes: 0,
      cpuPercent: 0,
      configPath: 'C:\\MyEnv\\data\\postgresql\\17.2\\postgresql.conf',
      dataDirProtected: true,
    },
    {
      id: 'redis',
      name: 'Redis',
      category: 'cache_queue',
      version: '7.4.2',
      installedVersions: ['7.4.2'],
      running: true,
      pid: 4920,
      ports: [6379],
      memoryBytes: 9_437_184,
      cpuPercent: 0.1,
      configPath: 'C:\\MyEnv\\services\\redis\\7.4.2\\redis.conf',
      dataDirProtected: false,
    },
    {
      id: 'mailpit',
      name: 'Mailpit',
      category: 'mail',
      version: '1.22.3',
      installedVersions: ['1.22.3'],
      running: true,
      pid: 5044,
      ports: [1025, 8025],
      memoryBytes: 11_534_336,
      cpuPercent: 0.1,
      configPath: 'C:\\MyEnv\\services\\mailpit\\1.22.3\\mailpit.toml',
      dataDirProtected: false,
    },
  ];

  const sites: SiteRecord[] = [
    {
      id: 'site-shop',
      domain: 'shop.test',
      rootPath: 'C:\\Users\\dev\\Sites\\shop',
      docRoot: 'C:\\Users\\dev\\Sites\\shop\\public',
      framework: 'laravel',
      siteType: 'php',
      phpVersion: '8.4.5',
      nodeVersion: '22.14.0',
      devExecutable: 'C:\\MyEnv\\services\\nodejs\\22.14.0\\npm.cmd',
      devArgs: ['run', 'dev'],
      devPort: 5174,
      proxyTarget: null,
      httpPort: 80,
      httpsPort: 443,
      sslEnabled: true,
      autoPrependDumps: true,
      enabled: true,
      isFavorite: true,
      parkedFromDir: 'C:\\Users\\dev\\Sites',
      gitBranch: 'main',
      memoryBytes: 45_088_768,
      cpuPercent: 0.2,
      activeProcessCount: 2,
      createdAt: created,
      updatedAt: updated,
    },
    {
      id: 'site-docs',
      domain: 'docs.test',
      rootPath: 'C:\\Users\\dev\\Sites\\docs',
      docRoot: 'C:\\Users\\dev\\Sites\\docs',
      framework: 'nextjs',
      siteType: 'node',
      phpVersion: null,
      nodeVersion: '22.14.0',
      devExecutable: 'C:\\MyEnv\\services\\nodejs\\22.14.0\\node.exe',
      devArgs: ['node_modules/next/dist/bin/next', 'dev', '-p', '3001'],
      devPort: 3001,
      proxyTarget: 'http://127.0.0.1:3001',
      httpPort: 80,
      httpsPort: 443,
      sslEnabled: true,
      autoPrependDumps: false,
      enabled: true,
      isFavorite: true,
      parkedFromDir: 'C:\\Users\\dev\\Sites',
      gitBranch: 'feat/v1-docs',
      memoryBytes: 79_691_776,
      cpuPercent: 0.4,
      activeProcessCount: 1,
      createdAt: created,
      updatedAt: updated,
    },
    {
      id: 'site-storefront',
      domain: 'storefront.test',
      rootPath: 'C:\\Users\\dev\\Sites\\storefront',
      docRoot: 'C:\\Users\\dev\\Sites\\storefront\\dist',
      framework: 'vite',
      siteType: 'node',
      phpVersion: null,
      nodeVersion: '22.14.0',
      devExecutable: 'C:\\MyEnv\\services\\nodejs\\22.14.0\\node.exe',
      devArgs: ['node_modules/vite/bin/vite.js', '--port', '5173'],
      devPort: 5173,
      proxyTarget: 'http://127.0.0.1:5173',
      httpPort: 80,
      httpsPort: 443,
      sslEnabled: true,
      autoPrependDumps: false,
      enabled: true,
      isFavorite: false,
      parkedFromDir: 'C:\\Users\\dev\\Sites',
      gitBranch: 'main',
      memoryBytes: 53_477_376,
      cpuPercent: 0.1,
      activeProcessCount: 1,
      createdAt: created,
      updatedAt: updated,
    },
    {
      id: 'site-portal',
      domain: 'portal.test',
      rootPath: 'C:\\Users\\dev\\Sites\\portal',
      docRoot: 'C:\\Users\\dev\\Sites\\portal',
      framework: 'wordpress',
      siteType: 'php',
      phpVersion: '8.3.16',
      nodeVersion: null,
      devExecutable: null,
      devArgs: [],
      devPort: null,
      proxyTarget: null,
      httpPort: 80,
      httpsPort: 443,
      sslEnabled: true,
      autoPrependDumps: false,
      enabled: true,
      isFavorite: false,
      parkedFromDir: 'C:\\Users\\dev\\Sites',
      gitBranch: 'release/2.4',
      memoryBytes: 30_408_704,
      cpuPercent: 0.1,
      activeProcessCount: 0,
      createdAt: created,
      updatedAt: updated,
    },
    {
      id: 'site-billing',
      domain: 'billing-api.test',
      rootPath: 'C:\\Users\\dev\\Sites\\billing-api',
      docRoot: 'C:\\Users\\dev\\Sites\\billing-api\\public',
      framework: 'php',
      siteType: 'php',
      phpVersion: '8.4.5',
      nodeVersion: null,
      devExecutable: null,
      devArgs: [],
      devPort: null,
      proxyTarget: null,
      httpPort: 80,
      httpsPort: 443,
      sslEnabled: true,
      autoPrependDumps: true,
      enabled: true,
      isFavorite: false,
      parkedFromDir: null,
      gitBranch: 'develop',
      memoryBytes: 24_117_248,
      cpuPercent: 0.1,
      activeProcessCount: 0,
      createdAt: created,
      updatedAt: updated,
    },
    {
      id: 'site-landing',
      domain: 'landing.test',
      rootPath: 'C:\\Users\\dev\\Sites\\landing',
      docRoot: 'C:\\Users\\dev\\Sites\\landing',
      framework: 'static',
      siteType: 'static',
      phpVersion: null,
      nodeVersion: null,
      devExecutable: null,
      devArgs: [],
      devPort: null,
      proxyTarget: null,
      httpPort: 80,
      httpsPort: 443,
      sslEnabled: true,
      autoPrependDumps: false,
      enabled: false,
      isFavorite: false,
      parkedFromDir: 'C:\\Users\\dev\\Sites',
      gitBranch: 'main',
      memoryBytes: 0,
      cpuPercent: 0,
      activeProcessCount: 0,
      createdAt: created,
      updatedAt: updated,
    },
  ];

  const siteProcesses: Record<string, SiteProcessRecord[]> = {
    'site-shop': [
      {
        id: 'proc-shop-queue',
        siteId: 'site-shop',
        kind: 'queue_worker',
        name: 'Laravel Queue worker',
        executable: 'C:\\MyEnv\\services\\php\\8.4.5\\php.exe',
        args: ['artisan', 'queue:work', '--tries=3'],
        autoStart: true,
        restartPolicy: 'on_failure',
        pid: 6120,
        status: 'running',
        memoryBytes: 27_262_976,
        cpuPercent: 0.2,
        lastStartedAt: updated,
      },
      {
        id: 'proc-shop-reverb',
        siteId: 'site-shop',
        kind: 'reverb',
        name: 'Laravel Reverb WebSocket',
        executable: 'C:\\MyEnv\\services\\php\\8.4.5\\php.exe',
        args: ['artisan', 'reverb:start', '--port=8089'],
        autoStart: true,
        restartPolicy: 'on_failure',
        pid: 6204,
        status: 'running',
        memoryBytes: 18_874_368,
        cpuPercent: 0.1,
        lastStartedAt: updated,
      },
      {
        id: 'proc-shop-vite',
        siteId: 'site-shop',
        kind: 'dev_server',
        name: 'Vite HMR server',
        executable: 'C:\\MyEnv\\services\\nodejs\\22.14.0\\node.exe',
        args: ['node_modules/vite/bin/vite.js', '--port', '5174'],
        autoStart: false,
        restartPolicy: 'never',
        pid: null,
        status: 'stopped',
        memoryBytes: 0,
        cpuPercent: 0,
        lastStartedAt: null,
      },
    ],
    'site-docs': [
      {
        id: 'proc-docs-dev',
        siteId: 'site-docs',
        kind: 'dev_server',
        name: 'Next.js dev server',
        executable: 'C:\\MyEnv\\services\\nodejs\\22.14.0\\node.exe',
        args: ['node_modules/next/dist/bin/next', 'dev', '-p', '3001'],
        autoStart: true,
        restartPolicy: 'on_failure',
        pid: 6412,
        status: 'running',
        memoryBytes: 79_691_776,
        cpuPercent: 0.4,
        lastStartedAt: updated,
      },
    ],
    'site-storefront': [
      {
        id: 'proc-storefront-dev',
        siteId: 'site-storefront',
        kind: 'dev_server',
        name: 'Vite dev server',
        executable: 'C:\\MyEnv\\services\\nodejs\\22.14.0\\node.exe',
        args: ['node_modules/vite/bin/vite.js', '--port', '5173'],
        autoStart: true,
        restartPolicy: 'on_failure',
        pid: 6510,
        status: 'running',
        memoryBytes: 53_477_376,
        cpuPercent: 0.1,
        lastStartedAt: updated,
      },
    ],
  };

  const siteEnvs: Record<string, PreviewEnvEntry[]> = {
    'site-shop': [
      { key: 'APP_NAME', value: 'MyEnvShop', comment: 'Application display name' },
      { key: 'APP_ENV', value: 'local' },
      { key: 'APP_KEY', value: 'base64:9c4d2d1e8b3f6a7c2e0f5b9d1a4c6e8f0a2b4d6f8a0=' },
      { key: 'APP_DEBUG', value: 'true' },
      { key: 'APP_URL', value: 'https://shop.test' },
      { key: 'DB_CONNECTION', value: 'mysql' },
      { key: 'DB_HOST', value: '127.0.0.1' },
      { key: 'DB_PORT', value: '3306' },
      { key: 'DB_DATABASE', value: 'shop_local' },
      { key: 'DB_USERNAME', value: 'root' },
      { key: 'DB_PASSWORD', value: 'myenv_super_secret_pw_99' },
      { key: 'REDIS_HOST', value: '127.0.0.1' },
      { key: 'STRIPE_SECRET', value: 'sk_test_51MyEnvLocalSecretToken98765' },
    ],
    'site-docs': [
      { key: 'NODE_ENV', value: 'development' },
      { key: 'NEXT_PUBLIC_SITE_URL', value: 'https://docs.test' },
      { key: 'ALGOLIA_API_KEY', value: 'alg_local_secret_4412' },
    ],
  };

  const siteProjectConfigs: Record<string, PreviewProjectConfigBundle> = {
    'site-shop': {
      teamConfig: {
        schemaVersion: 1,
        php: {
          version: '8.4.5',
          extensions: ['intl', 'pdo_mysql', 'redis', 'mbstring'],
          ini: { memory_limit: '512M', upload_max_filesize: '64M' },
        },
        node: {
          version: '22.14.0',
          packageManager: 'bun',
        },
        services: ['nginx', 'mysql', 'redis', 'mailpit'],
        scripts: {
          dev: 'vite',
          test: 'php artisan test',
          migrate: 'php artisan migrate',
        },
      },
      localOverride: {
        php: {
          version: '8.4.5',
          extensions: ['intl', 'pdo_mysql', 'redis', 'mbstring', 'xdebug'],
          ini: { memory_limit: '1G', upload_max_filesize: '64M' },
        },
      },
      hasLocalOverride: true,
      localOverriddenKeys: ['php.extensions', 'php.ini.memory_limit'],
    },
  };

  const siteVhosts: Record<string, SiteVhostDocument> = {};
  for (const site of sites) {
    const preset: VhostRewritePreset =
      site.framework === 'laravel'
        ? 'laravel'
        : site.framework === 'wordpress'
          ? 'wordpress'
          : site.siteType === 'node' || site.siteType === 'proxy'
            ? 'proxy'
            : site.framework === 'vite' || site.siteType === 'static'
              ? 'spa'
              : 'laravel';
    const content = generateDefaultVhostTemplate(site, 'nginx', preset, false, 9500);
    siteVhosts[site.id] = {
      siteId: site.id,
      domain: site.domain,
      engine: 'nginx',
      vhostPath: `C:\\MyEnv\\vhosts\\nginx\\${site.domain}.conf`,
      content,
      preset,
      ipv6Enabled: false,
      syntaxValid: true,
      syntaxMessage: 'nginx -t passed with 0 errors.',
      variablesUsed: ['DOMAIN', 'DOCROOT', 'FASTCGI_PORT'],
    };
  }

  const siteGit: Record<string, GitStatusReport> = {
    'site-shop': {
      siteId: 'site-shop',
      isGitRepo: true,
      gitBinaryFound: true,
      branch: 'main',
      ahead: 1,
      behind: 0,
      clean: false,
      files: [
        { path: 'routes/web.php', indexStatus: 'M', worktreeStatus: ' ', staged: true },
        { path: 'app/Http/Controllers/CheckoutController.php', indexStatus: ' ', worktreeStatus: 'M', staged: false },
        { path: 'resources/views/cart.blade.php', indexStatus: '?', worktreeStatus: '?', staged: false },
      ],
      branches: ['main', 'feat/reverb-notifications', 'hotfix/tax-calc'],
      lastCommitSummary: 'feat(checkout): add idempotency key validation',
    },
    'site-docs': {
      siteId: 'site-docs',
      isGitRepo: true,
      gitBinaryFound: true,
      branch: 'feat/v1-docs',
      ahead: 2,
      behind: 1,
      clean: true,
      files: [],
      branches: ['main', 'feat/v1-docs'],
      lastCommitSummary: 'docs: update Windows Helper guide',
    },
  };

  const startupGroups: StartupGroupRecord[] = [
    {
      id: 'grp-laravel-core',
      name: 'Laravel Core',
      description: 'Primary PHP 8.4 + Nginx + MySQL + MariaDB + Redis + Mailpit full-stack profile.',
      color: '#0284C7',
      isDefault: true,
      failurePolicy: 'stop',
      sortOrder: 0,
      runningCount: 6,
      totalCount: 6,
      createdAt: created,
      items: [
        {
          id: 'item-lc-nginx',
          groupId: 'grp-laravel-core',
          itemType: 'service_version',
          targetId: 'nginx',
          versionTag: '1.27.4',
          sortOrder: 0,
          resolvedPorts: [80, 443],
          runtimeState: 'running',
        },
        {
          id: 'item-lc-php',
          groupId: 'grp-laravel-core',
          itemType: 'service_version',
          targetId: 'php',
          versionTag: '8.4.5',
          sortOrder: 1,
          resolvedPorts: [9500, 9600],
          runtimeState: 'running',
        },
        {
          id: 'item-lc-mysql',
          groupId: 'grp-laravel-core',
          itemType: 'service_version',
          targetId: 'mysql',
          versionTag: '8.4.3',
          sortOrder: 2,
          resolvedPorts: [3306],
          runtimeState: 'running',
        },
        {
          id: 'item-lc-mariadb',
          groupId: 'grp-laravel-core',
          itemType: 'service_version',
          targetId: 'mariadb',
          versionTag: '11.4.4',
          sortOrder: 3,
          resolvedPorts: [3307],
          runtimeState: 'running',
        },
        {
          id: 'item-lc-redis',
          groupId: 'grp-laravel-core',
          itemType: 'service_version',
          targetId: 'redis',
          versionTag: '7.4.2',
          sortOrder: 4,
          resolvedPorts: [6379],
          runtimeState: 'running',
        },
        {
          id: 'item-lc-mailpit',
          groupId: 'grp-laravel-core',
          itemType: 'service_version',
          targetId: 'mailpit',
          versionTag: '1.22.3',
          sortOrder: 5,
          resolvedPorts: [1025, 8025],
          runtimeState: 'running',
        },
      ],
    },
    {
      id: 'ai-vector-lab',
      name: 'AI & Vector Lab',
      description: 'PostgreSQL + Qdrant + Next.js docs workspace for local AI testing.',
      color: '#0D9488',
      isDefault: false,
      failurePolicy: 'continue',
      sortOrder: 1,
      runningCount: 1,
      totalCount: 3,
      createdAt: created,
      items: [
        {
          id: 'item-ai-pg',
          groupId: 'ai-vector-lab',
          itemType: 'service_version',
          targetId: 'postgresql',
          versionTag: '17.2',
          sortOrder: 0,
          resolvedPorts: [5432],
          runtimeState: 'stopped',
        },
        {
          id: 'item-ai-qdrant',
          groupId: 'ai-vector-lab',
          itemType: 'service_version',
          targetId: 'qdrant',
          versionTag: '1.13.4',
          sortOrder: 1,
          resolvedPorts: [6333, 6334],
          runtimeState: 'stopped',
        },
        {
          id: 'item-ai-docs',
          groupId: 'ai-vector-lab',
          itemType: 'site_project',
          targetId: 'site-docs',
          versionTag: '22.14.0',
          sortOrder: 2,
          resolvedPorts: [3001],
          runtimeState: 'running',
        },
      ],
    },
  ];

  const allowlist: MyEnvAllowlistEntry[] = [
    {
      path: 'C:\\Users\\dev\\Sites\\shop',
      addedAt: created,
      hasMyenvFile: true,
      detectedEnv: { PHP_VERSION: '8.4.5', NODE_VERSION: '22.14.0' },
    },
    {
      path: 'C:\\Users\\dev\\Sites\\portal',
      addedAt: created,
      hasMyenvFile: true,
      detectedEnv: { PHP_VERSION: '8.3.16' },
    },
  ];

  const shellHooks: ShellHookStatus[] = [
    {
      shell: 'powershell7',
      displayName: 'PowerShell 7 (pwsh)',
      profilePath: 'C:\\Users\\dev\\Documents\\PowerShell\\Microsoft.PowerShell_profile.ps1',
      installed: true,
      available: true,
      executionPolicy: 'RemoteSigned',
      requiresPolicyConsent: false,
      policyPreviewCommand: null,
      hookSnippetPreview: '# MyEnv .myenv auto-switch hook\nfunction prompt { Invoke-MyEnvAutoSwitch; "PS $($executionContext.SessionState.Path.CurrentLocation)> " }',
    },
    {
      shell: 'powershell5',
      displayName: 'Windows PowerShell 5.1',
      profilePath: 'C:\\Users\\dev\\Documents\\WindowsPowerShell\\Microsoft.PowerShell_profile.ps1',
      installed: false,
      available: true,
      executionPolicy: 'Restricted',
      requiresPolicyConsent: true,
      policyPreviewCommand: 'Set-ExecutionPolicy RemoteSigned -Scope CurrentUser',
      hookSnippetPreview: '# MyEnv .myenv auto-switch hook (PS 5.1)\nfunction prompt { Invoke-MyEnvAutoSwitch; "PS $($executionContext.SessionState.Path.CurrentLocation)> " }',
    },
    {
      shell: 'git_bash',
      displayName: 'Git Bash (MINGW64)',
      profilePath: 'C:\\Users\\dev\\.bashrc',
      installed: false,
      available: true,
      executionPolicy: null,
      requiresPolicyConsent: false,
      policyPreviewCommand: null,
      hookSnippetPreview: '# MyEnv .myenv Git Bash hook (cygpath-safe)\nPROMPT_COMMAND="_myenv_gitbash_hook;${PROMPT_COMMAND}"',
    },
  ];

  const userPathRawList = [
    'C:\\MyEnv\\shims',
    'C:\\MyEnv\\services\\php\\8.4.5',
    'C:\\MyEnv\\services\\nodejs\\22.14.0',
    'C:\\Users\\dev\\AppData\\Local\\Programs\\Git\\cmd',
    'C:\\OldLaragon\\bin\\php\\php-7.4',
    'C:\\MyEnv\\shims',
  ];

  const systemPathRawList = [
    'C:\\Windows\\System32',
    'C:\\Windows',
    'C:\\Windows\\System32\\Wbem',
    'C:\\Program Files\\PowerShell\\7',
  ];

  const toolchains: DevToolchainSummary[] = [
    {
      id: 'composer',
      name: 'Composer',
      installed: true,
      version: '2.8.6',
      binaryPath: 'C:\\MyEnv\\tools\\composer\\composer.phar',
      enabled: true,
      note: 'Bound to active PHP shim via myenv composer.',
    },
    {
      id: 'pie',
      name: 'PIE (PHP Installer for Extensions)',
      installed: true,
      version: '0.8.1',
      binaryPath: 'C:\\MyEnv\\tools\\pie\\pie.phar',
      enabled: true,
      note: 'Installs verified Windows .dll PHP extensions cleanly.',
    },
    {
      id: 'xdebug',
      name: 'Xdebug on-demand',
      installed: true,
      version: '3.4.1',
      binaryPath: 'C:\\MyEnv\\services\\php\\8.4.5\\ext\\php_xdebug.dll',
      enabled: false,
      note: 'Dedicated Xdebug port band 9600-9699; disabled by default for CLI speed.',
    },
    {
      id: 'git_gh',
      name: 'Portable MinGit & GitHub CLI (gh)',
      installed: true,
      version: 'git 2.47.1 · gh 2.67.0',
      binaryPath: 'C:\\MyEnv\\tools\\git\\cmd\\git.exe',
      enabled: true,
      note: 'Powers per-site Git Panel without requiring system Git.',
    },
  ];

  const dbEngines: DbEngineStatus[] = [
    {
      engine: 'mysql',
      name: 'MySQL',
      version: '8.4.3',
      installed: true,
      running: true,
      port: 3306,
      secondaryPort: null,
      namedPipe: '\\\\.\\pipe\\MyEnvMySQL',
      dataDir: 'C:\\MyEnv\\data\\mysql\\8.4.3',
      dataDirLocked: true,
      dataDirGuardReason: 'Non-destructive DataDir guard prevents overwriting existing InnoDB ibdata1 files.',
      mongoReplicaSetRs0: false,
      databaseCount: 3,
      dsnExample: 'mysql://root@127.0.0.1:3306/shop_local',
    },
    {
      engine: 'mariadb',
      name: 'MariaDB',
      version: '11.4.4',
      installed: true,
      running: true,
      port: 3307,
      secondaryPort: null,
      namedPipe: '\\\\.\\pipe\\MyEnvMariaDB',
      dataDir: 'C:\\MyEnv\\data\\mariadb\\11.4.4',
      dataDirLocked: true,
      dataDirGuardReason: 'Parallel isolated MariaDB :3307 DataDir guard active.',
      mongoReplicaSetRs0: false,
      databaseCount: 2,
      dsnExample: 'mysql://root@127.0.0.1:3307/portal_wp',
    },
    {
      engine: 'postgresql',
      name: 'PostgreSQL',
      version: '17.2',
      installed: true,
      running: false,
      port: 5432,
      secondaryPort: null,
      namedPipe: null,
      dataDir: 'C:\\MyEnv\\data\\postgresql\\17.2',
      dataDirLocked: true,
      dataDirGuardReason: 'PG_VERSION detected; initdb is blocked while DataDir is populated.',
      mongoReplicaSetRs0: false,
      databaseCount: 2,
      dsnExample: 'postgresql://postgres@127.0.0.1:5432/analytics_dev',
    },
    {
      engine: 'sqlite',
      name: 'SQLite',
      version: '3.49.1',
      installed: true,
      running: true,
      port: null,
      secondaryPort: null,
      namedPipe: null,
      dataDir: 'C:\\MyEnv\\data\\sqlite',
      dataDirLocked: false,
      dataDirGuardReason: 'File-based engine; zero daemon required.',
      mongoReplicaSetRs0: false,
      databaseCount: 2,
      dsnExample: 'sqlite:///C:/Users/dev/Sites/shop/database/database.sqlite',
    },
    {
      engine: 'mongodb',
      name: 'MongoDB',
      version: '8.0.4',
      installed: true,
      running: false,
      port: 27017,
      secondaryPort: null,
      namedPipe: null,
      dataDir: 'C:\\MyEnv\\data\\mongodb\\8.0.4',
      dataDirLocked: true,
      dataDirGuardReason: 'WiredTiger storage files protected from destructive re-init.',
      mongoReplicaSetRs0: false,
      databaseCount: 1,
      dsnExample: 'mongodb://127.0.0.1:27017/telemetry_local',
    },
    {
      engine: 'qdrant',
      name: 'Qdrant',
      version: '1.13.4',
      installed: true,
      running: false,
      port: 6333,
      secondaryPort: 6334,
      namedPipe: null,
      dataDir: 'C:\\MyEnv\\data\\qdrant\\1.13.4',
      dataDirLocked: true,
      dataDirGuardReason: 'Vector storage shards protected under DataDir.',
      mongoReplicaSetRs0: false,
      databaseCount: 1,
      dsnExample: 'http://127.0.0.1:6333/dashboard',
    },
  ];

  const databases: Record<PortableDbEngineId, DatabaseItem[]> = {
    mysql: [
      { engine: 'mysql', name: 'shop_local', sizeBytes: 42_500_000, tablesOrCollections: 28, filePath: null, charset: 'utf8mb4', snapshotCount: 2, isSystemDb: false },
      { engine: 'mysql', name: 'billing_dev', sizeBytes: 18_200_000, tablesOrCollections: 14, filePath: null, charset: 'utf8mb4', snapshotCount: 0, isSystemDb: false },
      { engine: 'mysql', name: 'mysql', sizeBytes: 4_100_000, tablesOrCollections: 37, filePath: null, charset: 'utf8mb4', snapshotCount: 0, isSystemDb: true },
    ],
    mariadb: [
      { engine: 'mariadb', name: 'portal_wp', sizeBytes: 24_800_000, tablesOrCollections: 16, filePath: null, charset: 'utf8mb4', snapshotCount: 1, isSystemDb: false },
      { engine: 'mariadb', name: 'mysql', sizeBytes: 3_200_000, tablesOrCollections: 30, filePath: null, charset: 'utf8mb4', snapshotCount: 0, isSystemDb: true },
    ],
    postgresql: [
      { engine: 'postgresql', name: 'analytics_dev', sizeBytes: 31_400_000, tablesOrCollections: 19, filePath: null, charset: 'UTF8', snapshotCount: 1, isSystemDb: false },
      { engine: 'postgresql', name: 'postgres', sizeBytes: 7_900_000, tablesOrCollections: 0, filePath: null, charset: 'UTF8', snapshotCount: 0, isSystemDb: true },
    ],
    sqlite: [
      { engine: 'sqlite', name: 'shop_testing.sqlite', sizeBytes: 2_450_000, tablesOrCollections: 28, filePath: 'C:\\Users\\dev\\Sites\\shop\\database\\database.sqlite', charset: 'UTF-8', snapshotCount: 0, isSystemDb: false },
      { engine: 'sqlite', name: 'scratch.sqlite', sizeBytes: 512_000, tablesOrCollections: 4, filePath: 'C:\\MyEnv\\data\\sqlite\\scratch.sqlite', charset: 'UTF-8', snapshotCount: 0, isSystemDb: false },
    ],
    mongodb: [
      { engine: 'mongodb', name: 'telemetry_local', sizeBytes: 12_100_000, tablesOrCollections: 6, filePath: null, charset: null, snapshotCount: 0, isSystemDb: false },
    ],
    qdrant: [
      { engine: 'qdrant', name: 'docs_embeddings', sizeBytes: 56_800_000, tablesOrCollections: 1, filePath: null, charset: null, snapshotCount: 0, isSystemDb: false },
    ],
  };

  const snapshots: DbSnapshotRecord[] = [
    {
      id: 'snap-shop-01',
      siteId: 'site-shop',
      engine: 'mysql',
      databaseName: 'shop_local',
      label: 'Pre-checkout migration',
      filePath: 'C:\\MyEnv\\backups\\mysql\\shop_local-20261209-0900.sql.gz',
      isPreRestoreSafety: false,
      sizeBytes: 6_840_320,
      createdAt: '2026-12-09T09:00:00Z',
    },
    {
      id: 'snap-shop-02',
      siteId: 'site-shop',
      engine: 'mysql',
      databaseName: 'shop_local',
      label: 'Clean seeded catalog',
      filePath: 'C:\\MyEnv\\backups\\mysql\\shop_local-20261210-0815.sql.gz',
      isPreRestoreSafety: false,
      sizeBytes: 7_112_900,
      createdAt: '2026-12-10T08:15:00Z',
    },
    {
      id: 'snap-portal-01',
      siteId: 'site-portal',
      engine: 'mariadb',
      databaseName: 'portal_wp',
      label: 'Before WooCommerce update',
      filePath: 'C:\\MyEnv\\backups\\mariadb\\portal_wp-20261208-1740.sql.gz',
      isPreRestoreSafety: false,
      sizeBytes: 4_210_112,
      createdAt: '2026-12-08T17:40:00Z',
    },
    {
      id: 'snap-pg-01',
      siteId: null,
      engine: 'postgresql',
      databaseName: 'analytics_dev',
      label: 'Baseline schema v2',
      filePath: 'C:\\MyEnv\\backups\\postgresql\\analytics_dev-20261207-1120.dump.gz',
      isPreRestoreSafety: false,
      sizeBytes: 5_340_000,
      createdAt: '2026-12-07T11:20:00Z',
    },
  ];

  return {
    activeWebServer: 'nginx',
    globalPhpVersion: '8.4.5',
    availablePhpVersions: ['8.4.5', '8.3.16', '8.2.27'],
    activeNodeVersion: '22.14.0',
    helperStatus: 'daemon_active',
    trayStyle: 'classic',
    services,
    secondaryRuntimes: [
      { id: 'go', name: 'Go', version: '1.24.1', installed: true },
      { id: 'python', name: 'Python', version: '3.13.2', installed: true },
      { id: 'bun', name: 'Bun', version: '1.3.14', installed: true },
      { id: 'deno', name: 'Deno', version: '2.2.4', installed: false },
      { id: 'rust', name: 'Rust', version: '1.85.0', installed: true },
    ],
    sites,
    parkedDirs: ['C:\\Users\\dev\\Sites'],
    siteProcesses,
    siteEnvs,
    siteProjectConfigs,
    siteVhosts,
    siteGit,
    startupGroups,
    allowlist,
    shellHooks,
    userPathRawList,
    previousUserPathRaw: userPathRawList.join(';'),
    systemPathRawList,
    toolchains,
    dbEngines,
    databases,
    snapshots,
  };
}

let previewStore: Phase3PreviewStore = createInitialPhase3PreviewStore();

export function resetPhase3PreviewState(): void {
  previewStore = createInitialPhase3PreviewStore();
}

function getDefaultGroup(): StartupGroupRecord {
  return (
    previewStore.startupGroups.find((g) => g.isDefault) ??
    previewStore.startupGroups[0]!
  );
}

function recomputeGroupCounts(): void {
  for (const group of previewStore.startupGroups) {
    let running = 0;
    for (const item of group.items) {
      if (item.itemType === 'service_version') {
        const svc = previewStore.services.find((s) => s.id === item.targetId);
        item.runtimeState = svc?.running ? 'running' : 'stopped';
        item.resolvedPorts = svc ? [...svc.ports] : [...(SERVICE_DEFAULT_PORTS[item.targetId] ?? [])];
      } else {
        const site = previewStore.sites.find((s) => s.id === item.targetId);
        item.runtimeState = site?.enabled ? 'running' : 'stopped';
        item.resolvedPorts = site?.devPort ? [site.devPort] : [site?.httpPort ?? 80];
      }
      if (item.runtimeState === 'running') {
        running += 1;
      }
    }
    group.runningCount = running;
    group.totalCount = group.items.length;
  }
}

function buildTopologySnapshot(): DashboardTopologySnapshot {
  recomputeGroupCounts();
  const webSvc =
    previewStore.services.find((s) => s.id === previewStore.activeWebServer) ??
    previewStore.services[0]!;
  const phpBand = PHP_PORT_BANDS[previewStore.globalPhpVersion] ?? {
    fastcgi: 9500,
    xdebug: 9600,
  };
  const defaultGroup = getDefaultGroup();

  const frameworkBreakdown: Record<string, number> = {};
  for (const site of previewStore.sites) {
    frameworkBreakdown[site.framework] = (frameworkBreakdown[site.framework] ?? 0) + 1;
  }

  const runningServices = previewStore.services.filter((s) => s.running);
  const allocatedPorts = new Set<number>();
  for (const svc of runningServices) {
    for (const p of svc.ports) allocatedPorts.add(p);
  }
  for (const site of previewStore.sites) {
    if (site.enabled && site.devPort) allocatedPorts.add(site.devPort);
  }

  return clone({
    activeWebServer: webSvc.name,
    activeWebServerVersion: webSvc.version,
    webServerRunning: webSvc.running,
    globalPhpVersion: previewStore.globalPhpVersion,
    availablePhpVersions: previewStore.availablePhpVersions,
    phpFastcgiPort: phpBand.fastcgi,
    phpXdebugPort: phpBand.xdebug,
    activeNodeVersion: previewStore.activeNodeVersion,
    activeGroupId: defaultGroup.id,
    activeGroupName: defaultGroup.name,
    masterPowerOn: defaultGroup.runningCount > 0 || runningServices.length > 0,
    runningServicesCount: runningServices.length,
    totalServicesCount: previewStore.services.length,
    helperStatus: previewStore.helperStatus,
    frameworkBreakdown,
    secondaryRuntimes: previewStore.secondaryRuntimes,
    services: previewStore.services,
    sites: previewStore.sites,
    allocatedPortsCount: allocatedPorts.size,
  });
}

function buildEnvDocument(siteId: string, revealKeys: string[] = []): SiteEnvDocument {
  const site = previewStore.sites.find((s) => s.id === siteId);
  const rawEntries = previewStore.siteEnvs[siteId] ?? [
    { key: 'APP_ENV', value: 'local' },
    { key: 'APP_DEBUG', value: 'false' },
  ];
  const revealSet = new Set(revealKeys);
  const entries: MaskedEnvEntry[] = rawEntries.map((entry, idx) => {
    const secret = isSecretKey(entry.key);
    const shouldMask = secret && !revealSet.has(entry.key);
    return {
      key: entry.key,
      displayValue: shouldMask ? MASKED_ENV_SENTINEL : entry.value,
      isSecret: secret,
      isMasked: shouldMask,
      lineNumber: idx + 1,
      comment: entry.comment ?? null,
    };
  });
  const appDebugEntry = rawEntries.find((e) => e.key === 'APP_DEBUG');
  const appDebugEnabled = (appDebugEntry?.value ?? '').toLowerCase() === 'true';

  return {
    siteId,
    envPath: `${site?.rootPath ?? 'C:\\Users\\dev\\Sites\\app'}\\.env`,
    exists: Boolean(previewStore.siteEnvs[siteId]),
    appDebugEnabled,
    entries,
  };
}

function buildPathSnapshot(): WindowsPathSnapshot {
  const seen = new Set<string>();
  let staleCount = 0;
  let duplicateCount = 0;

  const userEntries: WindowsPathEntry[] = previewStore.userPathRawList.map((rawPath, index) => {
    const norm = rawPath.trim().toLowerCase().replace(/\\+$/, '');
    const isDuplicate = seen.has(norm);
    seen.add(norm);
    const existsOnDisk = !norm.includes('oldlaragon') && !norm.includes('missing') && !norm.includes('stale');
    if (!existsOnDisk) staleCount += 1;
    if (isDuplicate) duplicateCount += 1;
    return {
      index,
      rawPath,
      scope: 'user',
      existsOnDisk,
      isDuplicate,
      isMyenvManaged: norm.startsWith('c:\\myenv'),
    };
  });

  const systemEntries: WindowsPathEntry[] = previewStore.systemPathRawList.map((rawPath, index) => ({
    index,
    rawPath,
    scope: 'system',
    existsOnDisk: true,
    isDuplicate: false,
    isMyenvManaged: false,
  }));

  return {
    userEntries,
    systemEntries,
    previousUserPathRaw: previewStore.previousUserPathRaw,
    staleCount,
    duplicateCount,
  };
}

function buildTraySnapshot(): TrayStateSnapshot {
  recomputeGroupCounts();
  const defaultGroup = getDefaultGroup();
  const runningServices = previewStore.services.filter((s) => s.running);
  return {
    style: previewStore.trayStyle,
    defaultGroupId: defaultGroup.id,
    defaultGroupName: defaultGroup.name,
    masterPowerOn: defaultGroup.runningCount > 0 || runningServices.length > 0,
    runningCount: defaultGroup.runningCount,
    totalCount: defaultGroup.totalCount,
    activeSitesCount: previewStore.sites.filter((s) => s.enabled).length,
    helperStatus: previewStore.helperStatus,
    services: previewStore.services.slice(0, 6).map((svc) => ({
      id: svc.id,
      name: svc.name,
      version: svc.version,
      portSummary: svc.ports.length > 0 ? svc.ports.map((p) => `:${p}`).join(' / ') : 'CLI',
      running: svc.running,
    })),
  };
}

function detectConflicts(items: StartupGroupItemInput[]): StartupGroupConflictReport {
  const conflicts: StartupGroupConflict[] = [];
  const portOwners = new Map<number, string>();
  const seenTargets = new Set<string>();
  const webServersPresent: string[] = [];

  for (const item of items) {
    const label = item.versionTag ? `${item.targetId} (${item.versionTag})` : item.targetId;
    const targetKey = `${item.itemType}:${item.targetId}`;

    if (seenTargets.has(targetKey)) {
      conflicts.push({
        port: 0,
        protocol: 'tcp',
        leftItem: label,
        rightItem: label,
        reason: `Duplicate startup item "${item.targetId}" in the same group.`,
      });
    }
    seenTargets.add(targetKey);

    if (
      item.itemType === 'service_version' &&
      (item.targetId === 'nginx' || item.targetId === 'apache' || item.targetId === 'caddy')
    ) {
      webServersPresent.push(label);
    }

    let ports: number[] = [];
    if (item.itemType === 'service_version') {
      const svc = previewStore.services.find((s) => s.id === item.targetId);
      ports = svc ? svc.ports : (SERVICE_DEFAULT_PORTS[item.targetId] ?? []);
    } else {
      const site = previewStore.sites.find((s) => s.id === item.targetId);
      if (site?.devPort) {
        ports = [site.devPort];
      }
    }

    for (const port of ports) {
      const existing = portOwners.get(port);
      if (existing && existing !== label) {
        conflicts.push({
          port,
          protocol: 'tcp',
          leftItem: existing,
          rightItem: label,
          reason: `Port :${port} collision between ${existing} and ${label}.`,
        });
      } else {
        portOwners.set(port, label);
      }
    }
  }

  if (webServersPresent.length > 1 && conflicts.every((c) => c.port !== 80 && c.port !== 443)) {
    conflicts.push({
      port: 80,
      protocol: 'tcp',
      leftItem: webServersPresent[0]!,
      rightItem: webServersPresent[1]!,
      reason: `Multiple exclusive web servers (${webServersPresent.join(' & ')}) cannot bind :80/:443 simultaneously.`,
    });
  }

  return {
    hasConflicts: conflicts.length > 0,
    conflicts,
  };
}

function refreshDatabaseCounts(): void {
  for (const engine of previewStore.dbEngines) {
    const items = previewStore.databases[engine.engine] ?? [];
    engine.databaseCount = items.length;
    for (const db of items) {
      db.snapshotCount = previewStore.snapshots.filter(
        (s) => s.engine === engine.engine && s.databaseName === db.name,
      ).length;
    }
  }
}

// ============================================================================
// Synchronous Preview Snapshot Helpers (Zero-CLS initial render outside Tauri)
// ============================================================================

export function getPreviewDashboardTopologySync(): DashboardTopologySnapshot {
  return buildTopologySnapshot();
}

export function getPreviewSitesSync(): SiteRecord[] {
  return clone(previewStore.sites);
}

export function getPreviewParkedDirsSync(): string[] {
  return [...previewStore.parkedDirs];
}

export function getPreviewStartupGroupsSync(): StartupGroupRecord[] {
  recomputeGroupCounts();
  return clone(previewStore.startupGroups);
}

export function syncPreviewDashboardServiceState(
  serviceId: string,
  patch: {
    running: boolean;
    pid?: number | null;
    version?: string;
    ports?: number[];
  },
): void {
  const svc = previewStore.services.find((s) => s.id === serviceId);
  if (!svc) return;
  svc.running = patch.running;
  svc.pid = patch.running ? (patch.pid ?? svc.pid ?? 4820) : null;
  if (patch.version) {
    svc.version = patch.version;
  }
  if (patch.ports && patch.ports.length > 0) {
    svc.ports = [...patch.ports];
  }
  svc.memoryBytes = patch.running ? (svc.memoryBytes || 24_117_248) : 0;
  svc.cpuPercent = patch.running ? (svc.cpuPercent || 0.2) : 0;
  if (patch.running && (serviceId === 'nginx' || serviceId === 'apache' || serviceId === 'caddy')) {
    previewStore.activeWebServer = serviceId;
    for (const other of previewStore.services) {
      if (other.category === 'web_server' && other.id !== serviceId) {
        other.running = false;
        other.pid = null;
        other.memoryBytes = 0;
        other.cpuPercent = 0;
      }
    }
  }
  recomputeGroupCounts();
}

// ============================================================================
// Domain A IPC Wrappers — Sites, VHost, Folder Park, myenv.json, .env, Workers & Git
// ============================================================================

export async function sitesList(): Promise<IpcResult<SiteRecord[]>> {
  return invokeCommand<SiteRecord[]>(
    PHASE3_IPC_COMMANDS.sitesList,
    undefined,
    () => clone(previewStore.sites),
  );
}

export async function sitesCreate(
  request: CreateSiteRequest,
): Promise<IpcResult<SiteProvisionResult>> {
  return invokeCommand<SiteProvisionResult>(
    PHASE3_IPC_COMMANDS.sitesCreate,
    { request },
    () => {
      const domain = request.domain.trim().toLowerCase();
      const rootPath = request.rootPath.trim();
      if (!domain || !/^[a-z0-9][a-z0-9.-]*\.[a-z]{2,}$/.test(domain)) {
        throw makeError(
          'ERR_VHOST_INVALID',
          'Domain must be a valid local hostname such as shop.test.',
          'Use lowercase letters, numbers, and hyphens ending in .test.',
        );
      }
      if (!rootPath) {
        throw makeError(
          'ERR_PATH_OUTSIDE_ALLOWLIST',
          'Project folder path is required.',
          'Provide an absolute local folder path such as C:\\Users\\dev\\Sites\\app.',
        );
      }
      if (previewStore.sites.some((s) => s.domain.toLowerCase() === domain)) {
        throw makeError(
          'ERR_VHOST_INVALID',
          `A site with domain "${domain}" already exists.`,
          'Choose a unique domain name.',
        );
      }

      const warnings: string[] = [];
      if (/\s/.test(rootPath)) {
        warnings.push(
          'Folder path contains spaces; MyEnv quotes paths automatically in Nginx/Apache configs.',
        );
      }

      const defaultDocRoot =
        request.docRoot?.trim() ||
        (request.framework === 'laravel' || request.framework === 'php'
          ? `${rootPath.replace(/[\\/]+$/, '')}\\public`
          : rootPath);

      const now = nowIso();
      const id = `site-${domain.replace(/[^a-z0-9]+/g, '-')}-${Date.now().toString(36)}`;
      const newSite: SiteRecord = {
        id,
        domain,
        rootPath,
        docRoot: defaultDocRoot,
        framework: request.framework,
        siteType: request.siteType,
        phpVersion:
          request.siteType === 'php'
            ? (request.phpVersion ?? previewStore.globalPhpVersion)
            : (request.phpVersion ?? null),
        nodeVersion:
          request.siteType === 'node'
            ? (request.nodeVersion ?? previewStore.activeNodeVersion)
            : (request.nodeVersion ?? null),
        devExecutable: request.devExecutable ?? null,
        devArgs: request.devArgs ? [...request.devArgs] : [],
        devPort: request.devPort ?? (request.siteType === 'node' ? 5175 : null),
        proxyTarget: request.proxyTarget ?? null,
        httpPort: 80,
        httpsPort: 443,
        sslEnabled: request.sslEnabled,
        autoPrependDumps: request.framework === 'laravel',
        enabled: true,
        isFavorite: false,
        parkedFromDir: null,
        gitBranch: 'main',
        memoryBytes: request.siteType === 'static' ? 0 : 28_311_552,
        cpuPercent: request.siteType === 'static' ? 0 : 0.1,
        activeProcessCount: 0,
        createdAt: now,
        updatedAt: now,
      };

      previewStore.sites.unshift(newSite);
      previewStore.siteEnvs[id] = [
        { key: 'APP_NAME', value: domain.replace(/\.test$/, '') },
        { key: 'APP_ENV', value: 'local' },
        { key: 'APP_DEBUG', value: 'true' },
        { key: 'APP_URL', value: `${request.sslEnabled ? 'https' : 'http'}://${domain}` },
      ];

      if (request.dbEngine && request.dbEngine !== 'none') {
        const dbName =
          request.createDatabaseName?.trim() ||
          `${domain.replace(/[^a-z0-9]+/g, '_')}_local`;
        const engineId = request.dbEngine as PortableDbEngineId;
        const list = previewStore.databases[engineId];
        if (list && !list.some((d) => d.name === dbName)) {
          list.unshift({
            engine: engineId,
            name: dbName,
            sizeBytes: 65_536,
            tablesOrCollections: 0,
            filePath:
              engineId === 'sqlite'
                ? `${rootPath.replace(/[\\/]+$/, '')}\\database\\${dbName}.sqlite`
                : null,
            charset: engineId === 'postgresql' ? 'UTF8' : 'utf8mb4',
            snapshotCount: 0,
            isSystemDb: false,
          });
          refreshDatabaseCounts();
        }
        previewStore.siteEnvs[id].push(
          { key: 'DB_CONNECTION', value: request.dbEngine },
          { key: 'DB_DATABASE', value: dbName },
        );
      }

      const preset: VhostRewritePreset =
        request.framework === 'laravel'
          ? 'laravel'
          : request.framework === 'wordpress'
            ? 'wordpress'
            : request.siteType === 'node' || request.siteType === 'proxy'
              ? 'proxy'
              : 'spa';
      const vhostPath = `C:\\MyEnv\\vhosts\\${previewStore.activeWebServer}\\${domain}.conf`;
      previewStore.siteVhosts[id] = {
        siteId: id,
        domain,
        engine: previewStore.activeWebServer,
        vhostPath,
        content: generateDefaultVhostTemplate(
          newSite,
          previewStore.activeWebServer,
          preset,
          false,
        ),
        preset,
        ipv6Enabled: false,
        syntaxValid: true,
        syntaxMessage: `${previewStore.activeWebServer} syntax test passed.`,
        variablesUsed: ['DOMAIN', 'DOCROOT'],
      };

      previewStore.siteGit[id] = {
        siteId: id,
        isGitRepo: true,
        gitBinaryFound: true,
        branch: 'main',
        ahead: 0,
        behind: 0,
        clean: true,
        files: [],
        branches: ['main'],
        lastCommitSummary: 'Initial commit',
      };

      return {
        site: clone(newSite),
        vhostPath,
        vhostEngine: previewStore.activeWebServer,
        certIssued: request.sslEnabled,
        hostsPendingElevation: false,
        warnings,
      };
    },
  );
}

export async function sitesUpdate(
  request: UpdateSiteRequest,
): Promise<IpcResult<SiteProvisionResult>> {
  return invokeCommand<SiteProvisionResult>(
    PHASE3_IPC_COMMANDS.sitesUpdate,
    { request },
    () => {
      const idx = previewStore.sites.findIndex((s) => s.id === request.id);
      if (idx === -1) {
        throw makeError('ERR_INTERNAL', `Site "${request.id}" not found.`);
      }
      const current = previewStore.sites[idx]!;
      const updatedSite: SiteRecord = {
        ...current,
        domain: request.domain !== undefined ? request.domain.trim() : current.domain,
        docRoot: request.docRoot !== undefined ? request.docRoot : current.docRoot,
        framework: request.framework !== undefined ? request.framework : current.framework,
        siteType: request.siteType !== undefined ? request.siteType : current.siteType,
        phpVersion: request.phpVersion !== undefined ? request.phpVersion : current.phpVersion,
        nodeVersion: request.nodeVersion !== undefined ? request.nodeVersion : current.nodeVersion,
        devExecutable:
          request.devExecutable !== undefined ? request.devExecutable : current.devExecutable,
        devArgs: request.devArgs !== undefined ? [...request.devArgs] : current.devArgs,
        devPort: request.devPort !== undefined ? request.devPort : current.devPort,
        proxyTarget: request.proxyTarget !== undefined ? request.proxyTarget : current.proxyTarget,
        sslEnabled: request.sslEnabled !== undefined ? request.sslEnabled : current.sslEnabled,
        autoPrependDumps:
          request.autoPrependDumps !== undefined
            ? request.autoPrependDumps
            : current.autoPrependDumps,
        enabled: request.enabled !== undefined ? request.enabled : current.enabled,
        isFavorite: request.isFavorite !== undefined ? request.isFavorite : current.isFavorite,
        updatedAt: nowIso(),
      };
      previewStore.sites[idx] = updatedSite;

      const vhostPath =
        previewStore.siteVhosts[updatedSite.id]?.vhostPath ??
        `C:\\MyEnv\\vhosts\\${previewStore.activeWebServer}\\${updatedSite.domain}.conf`;

      return {
        site: clone(updatedSite),
        vhostPath,
        vhostEngine: previewStore.activeWebServer,
        certIssued: updatedSite.sslEnabled,
        hostsPendingElevation: false,
        warnings: [],
      };
    },
  );
}

export async function sitesDelete(siteId: string): Promise<IpcResult<boolean>> {
  return invokeCommand<boolean>(
    PHASE3_IPC_COMMANDS.sitesDelete,
    { siteId },
    () => {
      const before = previewStore.sites.length;
      previewStore.sites = previewStore.sites.filter((s) => s.id !== siteId);
      delete previewStore.siteProcesses[siteId];
      delete previewStore.siteEnvs[siteId];
      delete previewStore.siteProjectConfigs[siteId];
      delete previewStore.siteVhosts[siteId];
      delete previewStore.siteGit[siteId];
      return previewStore.sites.length < before;
    },
  );
}

export async function sitesParkDir(directory: string): Promise<IpcResult<ParkDirResult>> {
  return invokeCommand<ParkDirResult>(
    PHASE3_IPC_COMMANDS.sitesParkDir,
    { directory },
    () => {
      const cleanDir = directory.trim().replace(/[\\/]+$/, '');
      if (!cleanDir) {
        throw makeError(
          'ERR_PATH_OUTSIDE_ALLOWLIST',
          'Parked folder path cannot be empty.',
          'Provide a valid local folder such as C:\\Users\\dev\\Clients.',
        );
      }
      if (!previewStore.parkedDirs.includes(cleanDir)) {
        previewStore.parkedDirs.push(cleanDir);
      }

      const folderTag =
        cleanDir
          .split(/[\\/]/)
          .filter(Boolean)
          .pop()
          ?.toLowerCase()
          .replace(/[^a-z0-9]+/g, '-') || 'workspace';

      const candidates = [
        { slug: `${folderTag}-app`, framework: 'laravel' as const, siteType: 'php' as const },
        { slug: `${folderTag}-web`, framework: 'vite' as const, siteType: 'node' as const },
      ];

      const addedSites: SiteRecord[] = [];
      const skippedExistingDomains: string[] = [];
      const now = nowIso();

      for (const candidate of candidates) {
        const domain = `${candidate.slug}.test`;
        if (previewStore.sites.some((s) => s.domain.toLowerCase() === domain)) {
          skippedExistingDomains.push(domain);
          continue;
        }
        const rootPath = `${cleanDir}\\${candidate.slug}`;
        const site: SiteRecord = {
          id: `site-parked-${candidate.slug}-${Date.now().toString(36)}`,
          domain,
          rootPath,
          docRoot: candidate.siteType === 'php' ? `${rootPath}\\public` : rootPath,
          framework: candidate.framework,
          siteType: candidate.siteType,
          phpVersion: candidate.siteType === 'php' ? previewStore.globalPhpVersion : null,
          nodeVersion: candidate.siteType === 'node' ? previewStore.activeNodeVersion : null,
          devExecutable: null,
          devArgs: [],
          devPort: candidate.siteType === 'node' ? 5180 : null,
          proxyTarget: null,
          httpPort: 80,
          httpsPort: 443,
          sslEnabled: true,
          autoPrependDumps: false,
          enabled: true,
          isFavorite: false,
          parkedFromDir: cleanDir,
          gitBranch: 'main',
          memoryBytes: 22_020_096,
          cpuPercent: 0.1,
          activeProcessCount: 0,
          createdAt: now,
          updatedAt: now,
        };
        previewStore.sites.push(site);
        addedSites.push(clone(site));
      }

      return {
        directory: cleanDir,
        discoveredCount: addedSites.length + skippedExistingDomains.length,
        addedSites,
        skippedExistingDomains,
      };
    },
  );
}

export async function sitesUnparkDir(directory: string): Promise<IpcResult<number>> {
  return invokeCommand<number>(
    PHASE3_IPC_COMMANDS.sitesUnparkDir,
    { directory },
    () => {
      const cleanDir = directory.trim().replace(/[\\/]+$/, '');
      previewStore.parkedDirs = previewStore.parkedDirs.filter(
        (d) => d.toLowerCase() !== cleanDir.toLowerCase(),
      );
      let unlinked = 0;
      previewStore.sites = previewStore.sites.map((site) => {
        if (site.parkedFromDir?.toLowerCase() === cleanDir.toLowerCase()) {
          unlinked += 1;
          return { ...site, parkedFromDir: null };
        }
        return site;
      });
      return unlinked;
    },
  );
}

export async function sitesSyncMyenvJson(
  siteId: string,
  teamConfig?: MyEnvProjectConfig | null,
): Promise<IpcResult<SiteProjectConfigSyncResult>> {
  return invokeCommand<SiteProjectConfigSyncResult>(
    PHASE3_IPC_COMMANDS.sitesSyncMyenvJson,
    { siteId, teamConfig: teamConfig ?? null },
    () => {
      const site = previewStore.sites.find((s) => s.id === siteId);
      const existing = previewStore.siteProjectConfigs[siteId] ?? {
        teamConfig: {
          schemaVersion: 1,
          php: site?.phpVersion
            ? { version: site.phpVersion, extensions: ['intl', 'mbstring'], ini: { memory_limit: '512M' } }
            : null,
          node: site?.nodeVersion
            ? { version: site.nodeVersion, packageManager: 'bun' }
            : null,
          services: ['nginx', 'mysql'],
          scripts: { dev: 'vite' },
        },
        localOverride: {},
        hasLocalOverride: false,
        localOverriddenKeys: [],
      };

      const nextTeam = teamConfig ? clone(teamConfig) : clone(existing.teamConfig);
      const effective: MyEnvProjectConfig = clone(nextTeam);
      if (existing.hasLocalOverride && existing.localOverride.php && effective.php) {
        effective.php = {
          version: existing.localOverride.php.version ?? effective.php.version,
          extensions:
            existing.localOverride.php.extensions.length > 0
              ? [...existing.localOverride.php.extensions]
              : effective.php.extensions,
          ini: {
            ...effective.php.ini,
            ...existing.localOverride.php.ini,
          },
        };
      }

      previewStore.siteProjectConfigs[siteId] = {
        ...existing,
        teamConfig: nextTeam,
      };

      const warnings: string[] = [];
      if (nextTeam.schemaVersion !== 1) {
        warnings.push(`Unsupported schemaVersion ${nextTeam.schemaVersion}; expected 1.`);
      }

      const root = site?.rootPath ?? 'C:\\Users\\dev\\Sites\\app';
      return {
        siteId,
        myenvJsonPath: `${root}\\myenv.json`,
        localOverridePath: `${root}\\myenv.local.json`,
        hasLocalOverride: existing.hasLocalOverride,
        teamConfig: nextTeam,
        effectiveConfig: effective,
        localOverriddenKeys: [...existing.localOverriddenKeys],
        validationWarnings: warnings,
      };
    },
  );
}

export async function sitesReadEnvMasked(
  siteId: string,
  revealKeys?: string[] | null,
): Promise<IpcResult<SiteEnvDocument>> {
  return invokeCommand<SiteEnvDocument>(
    PHASE3_IPC_COMMANDS.sitesReadEnvMasked,
    { siteId, revealKeys: revealKeys ?? null },
    () => buildEnvDocument(siteId, revealKeys ?? []),
  );
}

export async function sitesSaveEnvEntries(
  siteId: string,
  entries: SaveEnvEntryInput[],
): Promise<IpcResult<SiteEnvDocument>> {
  return invokeCommand<SiteEnvDocument>(
    PHASE3_IPC_COMMANDS.sitesSaveEnvEntries,
    { siteId, entries },
    () => {
      const current = previewStore.siteEnvs[siteId] ?? [];
      const inputMap = new Map<string, SaveEnvEntryInput>();
      const orderedInputKeys: string[] = [];

      for (const input of entries) {
        const key = input.key.trim();
        if (!key) {
          continue;
        }
        if (!inputMap.has(key)) {
          orderedInputKeys.push(key);
        }
        inputMap.set(key, input);
      }

      const handledKeys = new Set<string>();
      const nextList: PreviewEnvEntry[] = [];

      // Lossless patch matching Rust env_file.rs: preserve omitted keys, remove only deleted: true,
      // and unconditionally refuse overwriting an existing secret with literal MASKED_ENV_SENTINEL.
      for (const existing of current) {
        const update = inputMap.get(existing.key);
        if (!update) {
          nextList.push({ ...existing });
          continue;
        }
        handledKeys.add(existing.key);
        if (update.deleted === true) {
          continue;
        }
        const shouldPreserveExisting = update.value === MASKED_ENV_SENTINEL;
        nextList.push({
          key: existing.key,
          value: shouldPreserveExisting ? existing.value : update.value,
          comment: existing.comment ?? null,
        });
      }

      for (const key of orderedInputKeys) {
        if (handledKeys.has(key)) {
          continue;
        }
        const update = inputMap.get(key)!;
        if (update.deleted === true) {
          continue;
        }
        if (update.value === MASKED_ENV_SENTINEL) {
          throw makeError(
            'ERR_CONFIG_SYNTAX_INVALID',
            `Cannot create new .env key "${key}" with masked sentinel value "${MASKED_ENV_SENTINEL}".`,
            'Reveal or enter the plaintext value before creating or renaming a secret key.',
          );
        }
        nextList.push({
          key,
          value: update.value,
          comment: null,
        });
      }

      previewStore.siteEnvs[siteId] = nextList;
      return buildEnvDocument(siteId, []);
    },
  );
}

export async function sitesListProcesses(
  siteId: string,
): Promise<IpcResult<SiteProcessRecord[]>> {
  return invokeCommand<SiteProcessRecord[]>(
    PHASE3_IPC_COMMANDS.sitesListProcesses,
    { siteId },
    () => clone(previewStore.siteProcesses[siteId] ?? []),
  );
}

export async function sitesUpsertProcess(
  request: UpsertSiteProcessRequest,
): Promise<IpcResult<SiteProcessRecord>> {
  return invokeCommand<SiteProcessRecord>(
    PHASE3_IPC_COMMANDS.sitesUpsertProcess,
    { request },
    () => {
      const exe = request.executable.trim();
      const baseName = exe.split(/[\\/]/).pop()?.toLowerCase() ?? '';
      if (!exe) {
        throw makeError('ERR_PROCESS_START_FAILED', 'Executable path is required.');
      }
      if (FORBIDDEN_SHELL_EXES.has(baseName)) {
        throw makeError(
          'ERR_SHELL_INVOCATION_FORBIDDEN',
          `Shell wrapper "${baseName}" is blocked for worker execution.`,
          'Specify the direct binary path (e.g. php.exe or node.exe) with explicit Args[].',
        );
      }

      const list = previewStore.siteProcesses[request.siteId] ?? [];
      const existingIdx = request.id
        ? list.findIndex((p) => p.id === request.id)
        : -1;

      if (existingIdx !== -1) {
        const updated: SiteProcessRecord = {
          ...list[existingIdx]!,
          kind: request.kind,
          name: request.name.trim(),
          executable: exe,
          args: [...request.args],
          autoStart: request.autoStart,
          restartPolicy: request.restartPolicy,
        };
        list[existingIdx] = updated;
        previewStore.siteProcesses[request.siteId] = list;
        return clone(updated);
      }

      const createdProc: SiteProcessRecord = {
        id: `proc-${Date.now().toString(36)}`,
        siteId: request.siteId,
        kind: request.kind,
        name: request.name.trim() || 'Background worker',
        executable: exe,
        args: [...request.args],
        autoStart: request.autoStart,
        restartPolicy: request.restartPolicy,
        pid: null,
        status: 'stopped',
        memoryBytes: 0,
        cpuPercent: 0,
        lastStartedAt: null,
      };
      list.push(createdProc);
      previewStore.siteProcesses[request.siteId] = list;
      return clone(createdProc);
    },
  );
}

export async function sitesControlProcess(
  siteId: string,
  processId: string,
  action: SiteProcessAction,
): Promise<IpcResult<SiteProcessRecord>> {
  return invokeCommand<SiteProcessRecord>(
    PHASE3_IPC_COMMANDS.sitesControlProcess,
    { siteId, processId, action },
    () => {
      const list = previewStore.siteProcesses[siteId] ?? [];
      const idx = list.findIndex((p) => p.id === processId);
      if (idx === -1) {
        throw makeError('ERR_INTERNAL', `Worker process "${processId}" not found.`);
      }
      const proc = list[idx]!;
      if (action === 'delete') {
        list.splice(idx, 1);
      } else if (action === 'start' || action === 'restart') {
        proc.status = 'running';
        proc.pid = 7000 + Math.floor(Math.random() * 2000);
        proc.memoryBytes = 24_117_248;
        proc.cpuPercent = 0.2;
        proc.lastStartedAt = nowIso();
      } else if (action === 'stop') {
        proc.status = 'stopped';
        proc.pid = null;
        proc.memoryBytes = 0;
        proc.cpuPercent = 0;
      }

      const site = previewStore.sites.find((s) => s.id === siteId);
      if (site) {
        site.activeProcessCount = list.filter((p) => p.status === 'running').length;
      }

      return clone(proc);
    },
  );
}

export async function sitesGetVhost(
  siteId: string,
  engine?: VhostEngine | null,
  preset?: VhostRewritePreset | null,
  ipv6Enabled?: boolean | null,
): Promise<IpcResult<SiteVhostDocument>> {
  const ipcArgs: Record<string, unknown> = {
    siteId,
    engine: engine ?? null,
  };
  if (preset !== undefined) {
    ipcArgs.preset = preset;
  }
  if (ipv6Enabled !== undefined) {
    ipcArgs.ipv6Enabled = ipv6Enabled;
  }

  return invokeCommand<SiteVhostDocument>(
    PHASE3_IPC_COMMANDS.sitesGetVhost,
    ipcArgs,
    () => {
      const site = previewStore.sites.find((s) => s.id === siteId);
      if (!site) {
        throw makeError('ERR_INTERNAL', `Site "${siteId}" not found.`);
      }
      const existing = previewStore.siteVhosts[siteId];
      const targetEngine = engine ?? existing?.engine ?? previewStore.activeWebServer;
      const hasExplicitRenderParams =
        (preset !== undefined && preset !== null) ||
        (ipv6Enabled !== undefined && ipv6Enabled !== null);

      if (existing && existing.engine === targetEngine && !hasExplicitRenderParams) {
        return clone(existing);
      }

      const resolvedPreset: VhostRewritePreset =
        preset ??
        existing?.preset ??
        (site.framework === 'laravel'
          ? 'laravel'
          : site.framework === 'wordpress'
            ? 'wordpress'
            : site.siteType === 'node' || site.siteType === 'proxy'
              ? 'proxy'
              : 'spa');
      const resolvedIpv6 = ipv6Enabled ?? existing?.ipv6Enabled ?? false;
      const phpBand = PHP_PORT_BANDS[site.phpVersion ?? previewStore.globalPhpVersion] ?? {
        fastcgi: 9500,
        xdebug: 9600,
      };
      const content = generateDefaultVhostTemplate(
        site,
        targetEngine,
        resolvedPreset,
        resolvedIpv6,
        phpBand.fastcgi,
      );
      const ext = targetEngine === 'caddy' ? 'caddy' : 'conf';
      const doc: SiteVhostDocument = {
        siteId,
        domain: site.domain,
        engine: targetEngine,
        vhostPath: `C:\\MyEnv\\vhosts\\${targetEngine}\\${site.domain}.${ext}`,
        content,
        preset: resolvedPreset,
        ipv6Enabled: resolvedIpv6,
        syntaxValid: true,
        syntaxMessage: `${targetEngine} syntax check passed.`,
        variablesUsed: ['DOMAIN', 'DOCROOT'],
      };
      if (!hasExplicitRenderParams) {
        previewStore.siteVhosts[siteId] = doc;
      }
      return clone(doc);
    },
  );
}

export async function sitesSaveVhostTemplate(
  siteId: string,
  engine: VhostEngine,
  content: string,
  preset?: VhostRewritePreset | null,
  ipv6Enabled?: boolean | null,
): Promise<IpcResult<SiteVhostDocument>> {
  return invokeCommand<SiteVhostDocument>(
    PHASE3_IPC_COMMANDS.sitesSaveVhostTemplate,
    {
      siteId,
      engine,
      content,
      preset: preset ?? null,
      ipv6Enabled: ipv6Enabled ?? null,
    },
    () => {
      const site = previewStore.sites.find((s) => s.id === siteId);
      if (!site) {
        throw makeError('ERR_INTERNAL', `Site "${siteId}" not found.`);
      }
      const validation = validateVhostContent(engine, content);
      if (!validation.valid) {
        throw makeError(
          'ERR_VHOST_INVALID',
          validation.message,
          'Fix the configuration syntax error before saving and reloading.',
        );
      }

      const prev = previewStore.siteVhosts[siteId];
      const nextDoc: SiteVhostDocument = {
        siteId,
        domain: site.domain,
        engine,
        vhostPath: `C:\\MyEnv\\vhosts\\${engine}\\${site.domain}.conf`,
        content,
        preset: preset ?? prev?.preset ?? 'custom',
        ipv6Enabled: ipv6Enabled ?? prev?.ipv6Enabled ?? false,
        syntaxValid: true,
        syntaxMessage: validation.message,
        variablesUsed: Array.from(content.matchAll(/\{\{([A-Z0-9_]+)\}\}/g)).map(
          (m) => m[1] ?? '',
        ),
      };
      previewStore.siteVhosts[siteId] = nextDoc;
      return clone(nextDoc);
    },
  );
}

export async function gitStatus(siteId: string): Promise<IpcResult<GitStatusReport>> {
  return invokeCommand<GitStatusReport>(
    PHASE3_IPC_COMMANDS.gitStatus,
    { siteId },
    () => {
      const existing = previewStore.siteGit[siteId];
      if (existing) {
        return clone(existing);
      }
      const site = previewStore.sites.find((s) => s.id === siteId);
      const report: GitStatusReport = {
        siteId,
        isGitRepo: true,
        gitBinaryFound: true,
        branch: site?.gitBranch ?? 'main',
        ahead: 0,
        behind: 0,
        clean: true,
        files: [],
        branches: [site?.gitBranch ?? 'main'],
        lastCommitSummary: 'Initial repository setup',
      };
      previewStore.siteGit[siteId] = report;
      return clone(report);
    },
  );
}

export async function gitStageToggle(
  siteId: string,
  filePath: string,
  stage: boolean,
): Promise<IpcResult<GitStatusReport>> {
  return invokeCommand<GitStatusReport>(
    PHASE3_IPC_COMMANDS.gitStageToggle,
    { siteId, filePath, stage },
    () => {
      const report = previewStore.siteGit[siteId];
      if (!report) {
        throw makeError('ERR_INTERNAL', `Git repository state missing for "${siteId}".`);
      }
      const file = report.files.find((f) => f.path === filePath);
      if (file) {
        file.staged = stage;
        file.indexStatus = stage ? (file.worktreeStatus === '?' ? 'A' : 'M') : ' ';
        file.worktreeStatus = stage ? ' ' : 'M';
      }
      return clone(report);
    },
  );
}

export async function gitCommit(
  siteId: string,
  message: string,
): Promise<IpcResult<GitStatusReport>> {
  return invokeCommand<GitStatusReport>(
    PHASE3_IPC_COMMANDS.gitCommit,
    { siteId, message },
    () => {
      const trimmed = message.trim();
      if (!trimmed) {
        throw makeError('ERR_INTERNAL', 'Commit message cannot be empty.');
      }
      const report = previewStore.siteGit[siteId];
      if (!report) {
        throw makeError('ERR_INTERNAL', `Git repository state missing for "${siteId}".`);
      }
      const stagedCount = report.files.filter((f) => f.staged).length;
      if (stagedCount === 0) {
        throw makeError(
          'ERR_INTERNAL',
          'No staged files to commit.',
          'Stage at least one changed file before committing.',
        );
      }
      report.files = report.files.filter((f) => !f.staged);
      report.clean = report.files.length === 0;
      report.ahead += 1;
      report.lastCommitSummary = trimmed;
      return clone(report);
    },
  );
}

export async function gitSwitchBranch(
  siteId: string,
  branch: string,
  create: boolean,
): Promise<IpcResult<GitStatusReport>> {
  return invokeCommand<GitStatusReport>(
    PHASE3_IPC_COMMANDS.gitSwitchBranch,
    { siteId, branch, create },
    () => {
      const trimmed = branch.trim();
      if (!trimmed || /\s/.test(trimmed)) {
        throw makeError('ERR_INTERNAL', 'Branch name cannot be empty or contain spaces.');
      }
      const report = previewStore.siteGit[siteId];
      if (!report) {
        throw makeError('ERR_INTERNAL', `Git repository state missing for "${siteId}".`);
      }
      if (create && !report.branches.includes(trimmed)) {
        report.branches.push(trimmed);
      }
      report.branch = trimmed;
      const site = previewStore.sites.find((s) => s.id === siteId);
      if (site) site.gitBranch = trimmed;
      return clone(report);
    },
  );
}

export async function gitPullPush(
  siteId: string,
  action: GitPullPushAction,
): Promise<IpcResult<GitStatusReport>> {
  return invokeCommand<GitStatusReport>(
    PHASE3_IPC_COMMANDS.gitPullPush,
    { siteId, action },
    () => {
      const report = previewStore.siteGit[siteId];
      if (!report) {
        throw makeError('ERR_INTERNAL', `Git repository state missing for "${siteId}".`);
      }
      if (action === 'pull') {
        report.behind = 0;
      } else if (action === 'push') {
        report.ahead = 0;
      }
      return clone(report);
    },
  );
}

// ============================================================================
// Domain B IPC Wrappers — Startup Groups (08) & Hybrid System Tray (23/31)
// ============================================================================

export async function startupGroupsList(): Promise<IpcResult<StartupGroupRecord[]>> {
  return invokeCommand<StartupGroupRecord[]>(
    PHASE3_IPC_COMMANDS.startupGroupsList,
    undefined,
    () => {
      recomputeGroupCounts();
      return clone(previewStore.startupGroups);
    },
  );
}

export async function startupGroupsSave(
  request: SaveStartupGroupRequest,
): Promise<IpcResult<StartupGroupRecord>> {
  return invokeCommand<StartupGroupRecord>(
    PHASE3_IPC_COMMANDS.startupGroupsSave,
    { request },
    () => {
      const name = request.name.trim();
      if (!name) {
        throw makeError('ERR_INTERNAL', 'Startup group name is required.');
      }

      if (request.isDefault) {
        for (const g of previewStore.startupGroups) {
          g.isDefault = false;
        }
      }

      const existingIdx = request.id
        ? previewStore.startupGroups.findIndex((g) => g.id === request.id)
        : -1;
      const groupId =
        existingIdx !== -1
          ? previewStore.startupGroups[existingIdx]!.id
          : `group-${name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}-${Date.now().toString(36)}`;

      const items: StartupGroupItemRecord[] = request.items.map((item, idx) => {
        const svc =
          item.itemType === 'service_version'
            ? previewStore.services.find((s) => s.id === item.targetId)
            : undefined;
        const site =
          item.itemType === 'site_project'
            ? previewStore.sites.find((s) => s.id === item.targetId)
            : undefined;
        return {
          id: `item-${groupId}-${idx}-${item.targetId}`,
          groupId,
          itemType: item.itemType,
          targetId: item.targetId,
          versionTag: item.versionTag ?? svc?.version ?? site?.phpVersion ?? site?.nodeVersion ?? null,
          sortOrder: idx,
          resolvedPorts: svc
            ? [...svc.ports]
            : site?.devPort
              ? [site.devPort]
              : [...(SERVICE_DEFAULT_PORTS[item.targetId] ?? [])],
          runtimeState: svc?.running || site?.enabled ? 'running' : 'stopped',
        };
      });

      const record: StartupGroupRecord = {
        id: groupId,
        name,
        description: request.description.trim(),
        color: request.color || '#0284C7',
        isDefault: request.isDefault,
        failurePolicy: request.failurePolicy,
        sortOrder:
          existingIdx !== -1
            ? previewStore.startupGroups[existingIdx]!.sortOrder
            : previewStore.startupGroups.length,
        runningCount: items.filter((i) => i.runtimeState === 'running').length,
        totalCount: items.length,
        items,
        createdAt:
          existingIdx !== -1
            ? previewStore.startupGroups[existingIdx]!.createdAt
            : nowIso(),
      };

      if (existingIdx !== -1) {
        previewStore.startupGroups[existingIdx] = record;
      } else {
        previewStore.startupGroups.push(record);
      }

      // Guarantee at least one default group exists
      if (!previewStore.startupGroups.some((g) => g.isDefault) && previewStore.startupGroups[0]) {
        previewStore.startupGroups[0].isDefault = true;
      }

      recomputeGroupCounts();
      return clone(record);
    },
  );
}

export async function startupGroupsDelete(
  groupId: string,
  forceStopIfRunning?: boolean | null,
): Promise<IpcResult<boolean>> {
  return invokeCommand<boolean>(
    PHASE3_IPC_COMMANDS.startupGroupsDelete,
    { groupId, forceStopIfRunning: forceStopIfRunning ?? null },
    () => {
      recomputeGroupCounts();
      const idx = previewStore.startupGroups.findIndex((g) => g.id === groupId);
      if (idx === -1) {
        throw makeError('ERR_INTERNAL', `Startup group "${groupId}" not found.`);
      }
      const target = previewStore.startupGroups[idx]!;
      if (target.isDefault && target.runningCount > 0 && !forceStopIfRunning) {
        throw makeError(
          'ERR_INTERNAL',
          `Cannot delete running Default Startup Group "${target.name}".`,
          'Stop the default group first or assign another default group before deleting.',
        );
      }

      if (target.runningCount > 0 && forceStopIfRunning) {
        for (const item of target.items) {
          if (item.itemType === 'service_version') {
            const svc = previewStore.services.find((s) => s.id === item.targetId);
            if (svc) {
              svc.running = false;
              svc.pid = null;
              svc.memoryBytes = 0;
              svc.cpuPercent = 0;
            }
          }
        }
      }

      previewStore.startupGroups.splice(idx, 1);
      if (!previewStore.startupGroups.some((g) => g.isDefault) && previewStore.startupGroups[0]) {
        previewStore.startupGroups[0].isDefault = true;
      }
      recomputeGroupCounts();
      return true;
    },
  );
}

export async function startupGroupsValidateConflicts(
  items: StartupGroupItemInput[],
): Promise<IpcResult<StartupGroupConflictReport>> {
  return invokeCommand<StartupGroupConflictReport>(
    PHASE3_IPC_COMMANDS.startupGroupsValidateConflicts,
    { items },
    () => detectConflicts(items),
  );
}

export async function startupGroupsStart(
  groupId: string,
): Promise<IpcResult<StartupGroupExecutionResult>> {
  return invokeCommand<StartupGroupExecutionResult>(
    PHASE3_IPC_COMMANDS.startupGroupsStart,
    { groupId },
    () => {
      const group = previewStore.startupGroups.find((g) => g.id === groupId);
      if (!group) {
        throw makeError('ERR_INTERNAL', `Startup group "${groupId}" not found.`);
      }

      const conflictReport = detectConflicts(
        group.items.map((i) => ({
          itemType: i.itemType,
          targetId: i.targetId,
          versionTag: i.versionTag,
        })),
      );
      if (conflictReport.hasConflicts && group.failurePolicy === 'stop') {
        return {
          groupId: group.id,
          groupName: group.name,
          action: 'start',
          allSucceeded: false,
          haltedEarly: true,
          steps: [
            {
              itemType: group.items[0]?.itemType ?? 'service_version',
              targetId: group.items[0]?.targetId ?? 'unknown',
              versionTag: group.items[0]?.versionTag ?? null,
              ok: false,
              message: conflictReport.conflicts[0]?.reason ?? 'Port conflict detected.',
            },
          ],
        };
      }

      const steps: StartupGroupStepResult[] = [];
      for (const item of group.items) {
        if (item.itemType === 'service_version') {
          const svc = previewStore.services.find((s) => s.id === item.targetId);
          if (svc) {
            svc.running = true;
            svc.pid = svc.pid ?? 4100 + Math.floor(Math.random() * 900);
            svc.memoryBytes = svc.memoryBytes || 24_117_248;
            svc.cpuPercent = svc.cpuPercent || 0.2;
            if (svc.id === 'nginx' || svc.id === 'apache' || svc.id === 'caddy') {
              previewStore.activeWebServer = svc.id;
            }
          }
          steps.push({
            itemType: item.itemType,
            targetId: item.targetId,
            versionTag: item.versionTag ?? null,
            ok: true,
            message: `Started ${item.targetId}${item.versionTag ? ` ${item.versionTag}` : ''}.`,
          });
        } else {
          const site = previewStore.sites.find((s) => s.id === item.targetId);
          if (site) site.enabled = true;
          steps.push({
            itemType: item.itemType,
            targetId: item.targetId,
            versionTag: item.versionTag ?? null,
            ok: true,
            message: `Enabled site ${site?.domain ?? item.targetId}.`,
          });
        }
      }

      recomputeGroupCounts();
      return {
        groupId: group.id,
        groupName: group.name,
        action: 'start',
        allSucceeded: true,
        haltedEarly: false,
        steps,
      };
    },
  );
}

export async function startupGroupsStop(
  groupId: string,
): Promise<IpcResult<StartupGroupExecutionResult>> {
  return invokeCommand<StartupGroupExecutionResult>(
    PHASE3_IPC_COMMANDS.startupGroupsStop,
    { groupId },
    () => {
      const group = previewStore.startupGroups.find((g) => g.id === groupId);
      if (!group) {
        throw makeError('ERR_INTERNAL', `Startup group "${groupId}" not found.`);
      }

      const steps: StartupGroupStepResult[] = [];
      for (const item of [...group.items].reverse()) {
        if (item.itemType === 'service_version') {
          const svc = previewStore.services.find((s) => s.id === item.targetId);
          if (svc) {
            svc.running = false;
            svc.pid = null;
            svc.memoryBytes = 0;
            svc.cpuPercent = 0;
          }
          steps.push({
            itemType: item.itemType,
            targetId: item.targetId,
            versionTag: item.versionTag ?? null,
            ok: true,
            message: `Stopped ${item.targetId}.`,
          });
        } else {
          const site = previewStore.sites.find((s) => s.id === item.targetId);
          if (site) site.enabled = false;
          steps.push({
            itemType: item.itemType,
            targetId: item.targetId,
            versionTag: item.versionTag ?? null,
            ok: true,
            message: `Disabled site ${site?.domain ?? item.targetId}.`,
          });
        }
      }

      recomputeGroupCounts();
      return {
        groupId: group.id,
        groupName: group.name,
        action: 'stop',
        allSucceeded: true,
        haltedEarly: false,
        steps,
      };
    },
  );
}

export async function startupGroupsSetDefault(
  groupId: string,
): Promise<IpcResult<StartupGroupRecord>> {
  return invokeCommand<StartupGroupRecord>(
    PHASE3_IPC_COMMANDS.startupGroupsSetDefault,
    { groupId },
    () => {
      const target = previewStore.startupGroups.find((g) => g.id === groupId);
      if (!target) {
        throw makeError('ERR_INTERNAL', `Startup group "${groupId}" not found.`);
      }
      for (const g of previewStore.startupGroups) {
        g.isDefault = g.id === groupId;
      }
      recomputeGroupCounts();
      return clone(target);
    },
  );
}

export async function trayGetState(): Promise<IpcResult<TrayStateSnapshot>> {
  return invokeCommand<TrayStateSnapshot>(
    PHASE3_IPC_COMMANDS.trayGetState,
    undefined,
    () => buildTraySnapshot(),
  );
}

export async function traySetStyle(
  style: TrayStyleMode,
): Promise<IpcResult<TrayStateSnapshot>> {
  return invokeCommand<TrayStateSnapshot>(
    PHASE3_IPC_COMMANDS.traySetStyle,
    { style },
    () => {
      previewStore.trayStyle = style;
      return buildTraySnapshot();
    },
  );
}

export async function trayShowMainWindow(): Promise<IpcResult<void>> {
  return invokeCommand<void>(
    PHASE3_IPC_COMMANDS.trayShowMainWindow,
    undefined,
    () => undefined,
  );
}

export async function trayQuitApp(): Promise<IpcResult<void>> {
  return invokeCommand<void>(
    PHASE3_IPC_COMMANDS.trayQuitApp,
    undefined,
    () => undefined,
  );
}

// ============================================================================
// Domain C IPC Wrappers — Environment (.myenv CLI Auto-Switch & Windows PATH)
// ============================================================================

export async function environmentListAllowlist(): Promise<
  IpcResult<MyEnvAllowlistEntry[]>
> {
  return invokeCommand<MyEnvAllowlistEntry[]>(
    PHASE3_IPC_COMMANDS.environmentListAllowlist,
    undefined,
    () => clone(previewStore.allowlist),
  );
}

export async function environmentTrustProjectDir(
  directory: string,
): Promise<IpcResult<MyEnvAllowlistEntry>> {
  return invokeCommand<MyEnvAllowlistEntry>(
    PHASE3_IPC_COMMANDS.environmentTrustProjectDir,
    { directory },
    () => {
      const clean = directory.trim().replace(/[\\/]+$/, '');
      if (!clean) {
        throw makeError('ERR_PATH_OUTSIDE_ALLOWLIST', 'Directory path is required.');
      }
      const existing = previewStore.allowlist.find(
        (e) => e.path.toLowerCase() === clean.toLowerCase(),
      );
      if (existing) {
        return clone(existing);
      }
      const entry: MyEnvAllowlistEntry = {
        path: clean,
        addedAt: nowIso(),
        hasMyenvFile: true,
        detectedEnv: {
          PHP_VERSION: previewStore.globalPhpVersion,
          NODE_VERSION: previewStore.activeNodeVersion,
        },
      };
      previewStore.allowlist.unshift(entry);
      return clone(entry);
    },
  );
}

export async function environmentRemoveAllowlistDir(
  directory: string,
): Promise<IpcResult<boolean>> {
  return invokeCommand<boolean>(
    PHASE3_IPC_COMMANDS.environmentRemoveAllowlistDir,
    { directory },
    () => {
      const clean = directory.trim().replace(/[\\/]+$/, '').toLowerCase();
      const before = previewStore.allowlist.length;
      previewStore.allowlist = previewStore.allowlist.filter(
        (e) => e.path.toLowerCase() !== clean,
      );
      return previewStore.allowlist.length < before;
    },
  );
}

export async function environmentInspectShellHooks(): Promise<
  IpcResult<ShellHookStatus[]>
> {
  return invokeCommand<ShellHookStatus[]>(
    PHASE3_IPC_COMMANDS.environmentInspectShellHooks,
    undefined,
    () => clone(previewStore.shellHooks),
  );
}

export async function environmentInstallShellHook(
  shell: ShellKind,
  approveExecutionPolicy?: boolean | null,
): Promise<IpcResult<ShellHookStatus>> {
  return invokeCommand<ShellHookStatus>(
    PHASE3_IPC_COMMANDS.environmentInstallShellHook,
    { shell, approveExecutionPolicy: approveExecutionPolicy ?? null },
    () => {
      const hook = previewStore.shellHooks.find((h) => h.shell === shell);
      if (!hook) {
        throw makeError('ERR_INTERNAL', `Unsupported shell kind "${shell}".`);
      }
      if (hook.requiresPolicyConsent && !approveExecutionPolicy) {
        throw makeError(
          'ERR_INTERNAL',
          `PowerShell ExecutionPolicy is "${hook.executionPolicy}". Explicit consent is required before updating CurrentUser policy.`,
          hook.policyPreviewCommand ?? 'Set-ExecutionPolicy RemoteSigned -Scope CurrentUser',
        );
      }
      if (hook.requiresPolicyConsent && approveExecutionPolicy) {
        hook.executionPolicy = 'RemoteSigned';
        hook.requiresPolicyConsent = false;
        hook.policyPreviewCommand = null;
      }
      hook.installed = true;
      return clone(hook);
    },
  );
}

export async function environmentUninstallShellHook(
  shell: ShellKind,
): Promise<IpcResult<ShellHookStatus>> {
  return invokeCommand<ShellHookStatus>(
    PHASE3_IPC_COMMANDS.environmentUninstallShellHook,
    { shell },
    () => {
      const hook = previewStore.shellHooks.find((h) => h.shell === shell);
      if (!hook) {
        throw makeError('ERR_INTERNAL', `Unsupported shell kind "${shell}".`);
      }
      hook.installed = false;
      return clone(hook);
    },
  );
}

export async function environmentListPathEntries(): Promise<
  IpcResult<WindowsPathSnapshot>
> {
  return invokeCommand<WindowsPathSnapshot>(
    PHASE3_IPC_COMMANDS.environmentListPathEntries,
    undefined,
    () => buildPathSnapshot(),
  );
}

export async function environmentSaveUserPath(
  entries: string[],
): Promise<IpcResult<WindowsPathSnapshot>> {
  return invokeCommand<WindowsPathSnapshot>(
    PHASE3_IPC_COMMANDS.environmentSaveUserPath,
    { entries },
    () => {
      previewStore.previousUserPathRaw = previewStore.userPathRawList.join(';');
      previewStore.userPathRawList = entries
        .map((e) => e.trim())
        .filter((e) => e.length > 0);
      return buildPathSnapshot();
    },
  );
}

export async function environmentGetToolchains(): Promise<
  IpcResult<DevToolchainSummary[]>
> {
  return invokeCommand<DevToolchainSummary[]>(
    PHASE3_IPC_COMMANDS.environmentGetToolchains,
    undefined,
    () => clone(previewStore.toolchains),
  );
}

// ============================================================================
// Domain D IPC Wrappers — 6 Portable Native Databases (12, 42A, 42B)
// ============================================================================

export async function databasesListEngines(): Promise<
  IpcResult<DbEngineStatus[]>
> {
  return invokeCommand<DbEngineStatus[]>(
    PHASE3_IPC_COMMANDS.databasesListEngines,
    undefined,
    () => {
      refreshDatabaseCounts();
      return clone(previewStore.dbEngines);
    },
  );
}

export async function databasesList(
  engine: PortableDbEngineId,
): Promise<IpcResult<DatabaseItem[]>> {
  return invokeCommand<DatabaseItem[]>(
    PHASE3_IPC_COMMANDS.databasesList,
    { engine },
    () => {
      refreshDatabaseCounts();
      return clone(previewStore.databases[engine] ?? []);
    },
  );
}

export async function databasesCreate(
  engine: PortableDbEngineId,
  databaseName: string,
  sqlitePath?: string | null,
): Promise<IpcResult<DatabaseItem>> {
  return invokeCommand<DatabaseItem>(
    PHASE3_IPC_COMMANDS.databasesCreate,
    { engine, databaseName, sqlitePath: sqlitePath ?? null },
    () => {
      const cleanName = databaseName.trim();
      if (!cleanName || !/^[A-Za-z0-9_.-]+$/.test(cleanName)) {
        throw makeError(
          'ERR_INTERNAL',
          'Database name may only contain letters, numbers, underscores, hyphens, and dots.',
        );
      }
      const list = previewStore.databases[engine];
      if (list.some((d) => d.name.toLowerCase() === cleanName.toLowerCase())) {
        throw makeError('ERR_INTERNAL', `Database "${cleanName}" already exists on ${engine}.`);
      }

      const item: DatabaseItem = {
        engine,
        name: cleanName,
        sizeBytes: 65_536,
        tablesOrCollections: 0,
        filePath:
          engine === 'sqlite'
            ? (sqlitePath?.trim() || `C:\\MyEnv\\data\\sqlite\\${cleanName}`)
            : null,
        charset: engine === 'postgresql' ? 'UTF8' : engine === 'mysql' || engine === 'mariadb' ? 'utf8mb4' : null,
        snapshotCount: 0,
        isSystemDb: false,
      };
      list.unshift(item);
      refreshDatabaseCounts();
      return clone(item);
    },
  );
}

export async function databasesDropTypedConfirm(
  engine: PortableDbEngineId,
  databaseName: string,
  typedConfirm: string,
): Promise<IpcResult<DropDatabaseResult>> {
  return invokeCommand<DropDatabaseResult>(
    PHASE3_IPC_COMMANDS.databasesDropTypedConfirm,
    { engine, databaseName, typedConfirm },
    () => {
      if (typedConfirm !== databaseName) {
        throw makeError(
          'ERR_INTERNAL',
          `Typed confirmation "${typedConfirm}" does not exactly match "${databaseName}".`,
          'Enter the exact database name to proceed.',
        );
      }
      if (SYSTEM_DATABASES.has(databaseName.toLowerCase())) {
        throw makeError(
          'ERR_INTERNAL',
          `System database "${databaseName}" is protected and cannot be dropped.`,
        );
      }
      const list = previewStore.databases[engine];
      const idx = list.findIndex((d) => d.name === databaseName);
      if (idx === -1) {
        throw makeError('ERR_INTERNAL', `Database "${databaseName}" not found on ${engine}.`);
      }

      // Remove only the live DB; NEVER delete snapshots under backups/
      list.splice(idx, 1);
      const preservedSnapshotsCount = previewStore.snapshots.filter(
        (s) => s.engine === engine && s.databaseName === databaseName,
      ).length;
      refreshDatabaseCounts();

      return {
        engine,
        databaseName,
        dropped: true,
        preservedSnapshotsCount,
        backupsDir: `C:\\MyEnv\\backups\\${engine}`,
      };
    },
  );
}

export async function databasesListSnapshots(
  engine?: PortableDbEngineId | null,
  databaseName?: string | null,
): Promise<IpcResult<DbSnapshotRecord[]>> {
  return invokeCommand<DbSnapshotRecord[]>(
    PHASE3_IPC_COMMANDS.databasesListSnapshots,
    { engine: engine ?? null, databaseName: databaseName ?? null },
    () => {
      const filtered = previewStore.snapshots.filter((snap) => {
        if (engine && snap.engine !== engine) return false;
        if (databaseName && snap.databaseName !== databaseName) return false;
        return true;
      });
      return clone(filtered);
    },
  );
}

export async function databasesCreateSnapshot(
  engine: PortableDbEngineId,
  databaseName: string,
  label: string,
  siteId?: string | null,
): Promise<IpcResult<DbSnapshotRecord>> {
  return invokeCommand<DbSnapshotRecord>(
    PHASE3_IPC_COMMANDS.databasesCreateSnapshot,
    { engine, databaseName, label, siteId: siteId ?? null },
    () => {
      const ts = new Date().toISOString().replace(/[-:T.Z]/g, '').slice(0, 14);
      const record: DbSnapshotRecord = {
        id: `snap-${Date.now().toString(36)}`,
        siteId: siteId ?? null,
        engine,
        databaseName,
        label: label.trim() || 'Manual snapshot',
        filePath: `C:\\MyEnv\\backups\\${engine}\\${databaseName}-${ts}.sql.gz`,
        isPreRestoreSafety: false,
        sizeBytes: 5_242_880,
        createdAt: nowIso(),
      };
      previewStore.snapshots.unshift(record);
      refreshDatabaseCounts();
      return clone(record);
    },
  );
}

export async function databasesRestoreSnapshotSafe(
  snapshotId: string,
  autoPreRestoreSafety: boolean,
): Promise<IpcResult<RestoreSnapshotResult>> {
  return invokeCommand<RestoreSnapshotResult>(
    PHASE3_IPC_COMMANDS.databasesRestoreSnapshotSafe,
    { snapshotId, autoPreRestoreSafety },
    () => {
      const target = previewStore.snapshots.find((s) => s.id === snapshotId);
      if (!target) {
        throw makeError('ERR_DB_SNAPSHOT_FAILED', `Snapshot "${snapshotId}" not found.`);
      }

      let safetySnapshot: DbSnapshotRecord | null = null;
      if (autoPreRestoreSafety) {
        const ts = new Date().toISOString().replace(/[-:T.Z]/g, '').slice(0, 14);
        safetySnapshot = {
          id: `snap-safety-${Date.now().toString(36)}`,
          siteId: target.siteId ?? null,
          engine: target.engine,
          databaseName: target.databaseName,
          label: `Auto pre-restore safety (${target.databaseName})`,
          filePath: `C:\\MyEnv\\backups\\${target.engine}\\auto-pre-restore-${target.databaseName}-${ts}.sql.gz`,
          isPreRestoreSafety: true,
          sizeBytes: 6_144_000,
          createdAt: nowIso(),
        };
        previewStore.snapshots.unshift(safetySnapshot);
        refreshDatabaseCounts();
      }

      return {
        restoredSnapshotId: target.id,
        engine: target.engine,
        databaseName: target.databaseName,
        safetySnapshot: safetySnapshot ? clone(safetySnapshot) : null,
        message: safetySnapshot
          ? `Created safety snapshot and restored "${target.label}" cleanly.`
          : `Restored "${target.label}" cleanly.`,
      };
    },
  );
}

export async function databasesToggleMongoRs0(
  enabled: boolean,
): Promise<IpcResult<DbEngineStatus>> {
  return invokeCommand<DbEngineStatus>(
    PHASE3_IPC_COMMANDS.databasesToggleMongoRs0,
    { enabled },
    () => {
      const mongo = previewStore.dbEngines.find((e) => e.engine === 'mongodb');
      if (!mongo) {
        throw makeError('ERR_INTERNAL', 'MongoDB engine status unavailable.');
      }
      mongo.mongoReplicaSetRs0 = enabled;
      mongo.dsnExample = enabled
        ? 'mongodb://127.0.0.1:27017/telemetry_local?replicaSet=rs0'
        : 'mongodb://127.0.0.1:27017/telemetry_local';
      return clone(mongo);
    },
  );
}

export async function databasesOpenAdminUi(
  engine: PortableDbEngineId,
  tool: AdminUiKind,
  databaseName?: string | null,
): Promise<IpcResult<AdminUiLaunchResult>> {
  return invokeCommand<AdminUiLaunchResult>(
    PHASE3_IPC_COMMANDS.databasesOpenAdminUi,
    { engine, tool, databaseName: databaseName ?? null },
    () => {
      const status = previewStore.dbEngines.find((e) => e.engine === engine);
      const dbSuffix = databaseName ? `/${databaseName}` : '';
      const targetUrlOrDsn =
        tool === 'copy_dsn'
          ? (status?.dsnExample ?? `${engine}://127.0.0.1${dbSuffix}`)
          : tool === 'qdrant_dashboard'
            ? 'http://127.0.0.1:6333/dashboard'
            : tool === 'adminer'
              ? `http://127.0.0.1:8088/?driver=${engine}${databaseName ? `&db=${databaseName}` : ''}`
              : tool === 'phpmyadmin'
                ? `http://127.0.0.1:8087/index.php${databaseName ? `?db=${databaseName}` : ''}`
                : `http://127.0.0.1:3099/?engine=${engine}${databaseName ? `&db=${databaseName}` : ''}`;

      return {
        tool,
        engine,
        databaseName: databaseName ?? null,
        launched: true,
        fallbackUsed: null,
        targetUrlOrDsn,
        message:
          tool === 'copy_dsn'
            ? `Connection string ready for ${engine}.`
            : `Launched ${tool} for ${engine}${databaseName ? ` (${databaseName})` : ''}.`,
      };
    },
  );
}

// ============================================================================
// Domain E IPC Wrappers — Live Dashboard Topology & Global Controls (01-04, 46)
// ============================================================================

export async function dashboardGetTopology(): Promise<
  IpcResult<DashboardTopologySnapshot>
> {
  return invokeCommand<DashboardTopologySnapshot>(
    PHASE3_IPC_COMMANDS.dashboardGetTopology,
    undefined,
    () => buildTopologySnapshot(),
  );
}

export async function dashboardSwitchGlobalPhp(
  version: string,
): Promise<IpcResult<DashboardActionResult>> {
  return invokeCommand<DashboardActionResult>(
    PHASE3_IPC_COMMANDS.dashboardSwitchGlobalPhp,
    { version },
    () => {
      if (!previewStore.availablePhpVersions.includes(version)) {
        throw makeError(
          'ERR_INTERNAL',
          `PHP version "${version}" is not installed.`,
          'Install the requested PHP version from Services first.',
        );
      }

      const prevVersion = previewStore.globalPhpVersion;
      previewStore.globalPhpVersion = version;
      const band = PHP_PORT_BANDS[version] ?? { fastcgi: 9500, xdebug: 9600 };

      const phpSvc = previewStore.services.find((s) => s.id === 'php');
      if (phpSvc) {
        phpSvc.version = version;
        phpSvc.ports = [band.fastcgi, band.xdebug];
        phpSvc.configPath = `C:\\MyEnv\\services\\php\\${version}\\php.ini`;
      }

      let affectedSites = 0;
      for (const site of previewStore.sites) {
        if (site.siteType === 'php' && site.phpVersion === prevVersion) {
          site.phpVersion = version;
          site.updatedAt = nowIso();
          affectedSites += 1;
        }
      }

      const defaultGroup = getDefaultGroup();
      for (const item of defaultGroup.items) {
        if (item.itemType === 'service_version' && item.targetId === 'php') {
          item.versionTag = version;
        }
      }

      const topology = buildTopologySnapshot();
      return {
        action: 'switch_global_php',
        affectedSites,
        affectedServices: 2,
        message: `Switched Global PHP to ${version} (FastCGI :${band.fastcgi}) and reloaded ${topology.activeWebServer}.`,
        topology,
      };
    },
  );
}

export async function dashboardReapplyAll(): Promise<
  IpcResult<DashboardActionResult>
> {
  return invokeCommand<DashboardActionResult>(
    PHASE3_IPC_COMMANDS.dashboardReapplyAll,
    undefined,
    () => {
      const topology = buildTopologySnapshot();
      return {
        action: 'reapply_all',
        affectedSites: topology.sites.filter((s) => s.enabled).length,
        affectedServices: topology.runningServicesCount,
        message: `Re-applied vhosts, certificates, and configs across ${topology.sites.filter((s) => s.enabled).length} active sites.`,
        topology,
      };
    },
  );
}

export async function dashboardReloadAll(): Promise<
  IpcResult<DashboardActionResult>
> {
  return invokeCommand<DashboardActionResult>(
    PHASE3_IPC_COMMANDS.dashboardReloadAll,
    undefined,
    () => {
      const topology = buildTopologySnapshot();
      return {
        action: 'reload_all',
        affectedSites: topology.sites.filter((s) => s.enabled).length,
        affectedServices: topology.runningServicesCount,
        message: `Reloaded ${topology.activeWebServer} and ${topology.runningServicesCount} running services cleanly.`,
        topology,
      };
    },
  );
}

export async function dashboardStopAll(): Promise<
  IpcResult<DashboardActionResult>
> {
  return invokeCommand<DashboardActionResult>(
    PHASE3_IPC_COMMANDS.dashboardStopAll,
    undefined,
    () => {
      let stoppedCount = 0;
      for (const svc of previewStore.services) {
        if (svc.running) {
          svc.running = false;
          svc.pid = null;
          svc.memoryBytes = 0;
          svc.cpuPercent = 0;
          stoppedCount += 1;
        }
      }
      const topology = buildTopologySnapshot();
      return {
        action: 'stop_all',
        affectedSites: 0,
        affectedServices: stoppedCount,
        message: `Stopped ${stoppedCount} local services cleanly.`,
        topology,
      };
    },
  );
}
