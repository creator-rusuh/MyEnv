import {
  invokeCommand,
  isTauriRuntime,
  normalizeMyEnvError,
  type IpcResult,
  type MyEnvError,
} from './ipc';
import type { LivePortOwner } from './phase1Ipc';

export const PHASE2_IPC_COMMANDS = {
  servicesListCatalog: 'services_list_catalog',
  servicesListInstalled: 'services_list_installed',
  servicesStart: 'services_start',
  servicesStop: 'services_stop',
  servicesRestart: 'services_restart',
  servicesDiagnoseConflicts: 'services_diagnose_conflicts',
  servicesReadConfig: 'services_read_config',
  servicesPatchVisualConfig: 'services_patch_visual_config',
  servicesValidateAndSaveConfig: 'services_validate_and_save_config',
  servicesRevertLastValidConfig: 'services_revert_last_valid_config',
  servicesListPhpExtensions: 'services_list_php_extensions',
  servicesTogglePhpExtension: 'services_toggle_php_extension',
  ptySpawn: 'pty_spawn',
  ptyWrite: 'pty_write',
  ptyResize: 'pty_resize',
  ptyKill: 'pty_kill',
} as const;

export type ServiceCategory =
  | 'web_server'
  | 'network'
  | 'language_runtime'
  | 'database'
  | 'cache_queue'
  | 'search_storage'
  | 'mail'
  | 'local_ai'
  | 'custom';

export type PlatformSupport =
  | { status: 'supported' }
  | { status: 'community_windows_build'; note: string }
  | { status: 'unsupported_native'; reason: string }
  | { status: 'planned_v2' };

export type ServiceRuntimeState =
  | 'running'
  | 'stopped'
  | 'starting'
  | 'restarting'
  | 'error'
  | 'degraded'
  | 'unsupported';

export interface InstalledVersion {
  serviceId: string;
  version: string;
  installPath: string;
  binPath: string;
  port?: number | null;
  sha256?: string | null;
}

export interface ServiceCatalogItem {
  id: string;
  name: string;
  category: ServiceCategory;
  phase2Core: boolean;
  exclusiveSingleInstance: boolean;
  platformSupport: PlatformSupport;
  defaultPorts: Record<string, number>;
  installedVersions: InstalledVersion[];
  activeVersion?: string | null;
  runtimeState: ServiceRuntimeState;
  runningPid?: number | null;
  windowsNotes: string;
  dataDirProtected: boolean;
}

export interface ServiceLifecycleResult {
  serviceId: string;
  version: string;
  runtimeState: ServiceRuntimeState;
  pid?: number | null;
  boundPorts: number[];
  phpFastcgiPort?: number | null;
  phpXdebugPort?: number | null;
  rolledBackToBackup: boolean;
  message: string;
}

export interface PortConflictDiagnosis {
  port: number;
  expectedOwnerId?: string | null;
  liveOwner: LivePortOwner;
  remediationHint: string;
}

export type ConfigFormat = 'ini' | 'nginx' | 'apache' | 'caddy' | 'conf' | 'yaml' | 'toml';

export type ConfigDiagnosticSeverity = 'error' | 'warning' | 'info';

export interface ConfigDiagnostic {
  line: number;
  column?: number;
  severity: ConfigDiagnosticSeverity;
  code?: string;
  message: string;
}

export interface VisualConfigField {
  key: string;
  label: string;
  section?: string | null;
  fieldType: 'text' | 'number' | 'size' | 'boolean' | 'select' | string;
  value: string;
  defaultValue: string;
  description: string;
  options?: string[];
}

export interface ServiceConfigDocument {
  serviceId: string;
  version: string;
  configPath: string;
  format: ConfigFormat;
  rawContent: string;
  visualFields: VisualConfigField[];
  diagnostics: ConfigDiagnostic[];
  rawOnly: boolean;
  hasBackup: boolean;
  lastValidBackupAt?: string | null;
}

export interface VisualConfigPatch {
  key: string;
  value: string;
  section?: string | null;
}

export interface ConfigPatchResult {
  patchedContent: string;
  diagnostics: ConfigDiagnostic[];
  rawOnly: boolean;
  changedKeys: string[];
}

export interface ConfigSaveResult {
  saved: boolean;
  configPath: string;
  backupPath?: string | null;
  diagnostics: ConfigDiagnostic[];
  rawOnly: boolean;
  restarted: boolean;
  rolledBack: boolean;
  message: string;
}

export interface ConfigRevertResult {
  restoredContent: string;
  configPath: string;
  backupPath: string;
  linesChanged: number;
  diagnostics: ConfigDiagnostic[];
}

export type PhpThreadSafety = 'NTS' | 'TS';
export type PhpCompiler = 'VS16' | 'VS17';
export type PhpArch = 'x64' | 'x86';

export interface PhpExtensionEntry {
  id: string;
  name: string;
  dllName: string;
  directive: 'extension' | 'zend_extension';
  description: string;
  category: string;
  enabled: boolean;
  installed: boolean;
  bundled: boolean;
  compatible: boolean;
  incompatibilityReason?: string | null;
  supportedPhpVersions: string[];
  supportedThreadSafety: PhpThreadSafety[];
  supportedCompilers: PhpCompiler[];
  supportedArches: PhpArch[];
  sha256: string;
  sha256Verified: boolean;
}

export interface PhpExtensionCatalogResponse {
  phpVersion: string;
  phpMajorMinor: string;
  threadSafety: PhpThreadSafety;
  compiler: PhpCompiler;
  arch: PhpArch;
  fastcgiPort: number;
  xdebugPort: number;
  extensions: PhpExtensionEntry[];
}

export interface PhpExtensionToggleResult {
  extensionId: string;
  dllName: string;
  enabled: boolean;
  configPath: string;
  patchedContent: string;
}

export type PtyOutputEvent =
  | { event: 'output'; data: string }
  | { event: 'exit'; exitCode: number | null };

export interface PtySessionInfo {
  sessionId: string;
  shellLabel: string;
  cwd: string;
  cols: number;
  rows: number;
}

export interface ListInstalledArgs {
  serviceId?: string;
}

export interface ServiceStartArgs {
  serviceId: string;
  version: string;
  portOverride?: number;
}

export interface ServiceStopArgs {
  serviceId: string;
  version?: string;
}

export interface ServiceRestartArgs {
  serviceId: string;
  version: string;
}

export interface DiagnoseConflictsArgs {
  serviceId?: string;
}

export interface ReadConfigArgs {
  serviceId: string;
  version: string;
}

export interface PatchVisualConfigArgs {
  serviceId: string;
  version: string;
  rawContent: string;
  patches: VisualConfigPatch[];
}

export interface ValidateAndSaveConfigArgs {
  serviceId: string;
  version: string;
  rawContent: string;
  autoRestart: boolean;
}

export interface RevertLastValidConfigArgs {
  serviceId: string;
  version: string;
}

export interface ListPhpExtensionsArgs {
  version: string;
  threadSafety?: PhpThreadSafety;
  compiler?: PhpCompiler;
  arch?: PhpArch;
}

export interface TogglePhpExtensionArgs {
  version: string;
  extensionId: string;
  enabled: boolean;
  threadSafety?: PhpThreadSafety;
  compiler?: PhpCompiler;
}

export interface PtySpawnArgs {
  cols: number;
  rows: number;
  cwd?: string;
  shell?: string;
  onEvent: (event: PtyOutputEvent) => void;
}

export interface PtyWriteArgs {
  sessionId: string;
  data: string;
}

export interface PtyResizeArgs {
  sessionId: string;
  cols: number;
  rows: number;
}

export interface PtyKillArgs {
  sessionId: string;
}

// ---------------------------------------------------------------------------
// Lossless CST-style INI / Config Validator & Patcher (used by preview + live UI hints)
// ---------------------------------------------------------------------------

const BYTE_SIZE_KEYS = new Set([
  'memory_limit',
  'upload_max_filesize',
  'post_max_size',
  'innodb_buffer_pool_size',
  'maxmemory',
]);

const INT_KEYS = new Set([
  'max_execution_time',
  'max_input_vars',
  'port',
  'worker_processes',
  'worker_connections',
  'max_connections',
]);

export function validateConfigSyntax(
  format: ConfigFormat,
  rawContent: string,
): ConfigDiagnostic[] {
  const diagnostics: ConfigDiagnostic[] = [];
  const lines = rawContent.split(/\r?\n/);

  if (format === 'ini' || format === 'conf') {
    for (let index = 0; index < lines.length; index += 1) {
      const lineNumber = index + 1;
      const line = lines[index] ?? '';
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith(';') || trimmed.startsWith('#')) {
        continue;
      }

      if (trimmed.startsWith('[')) {
        const closingIdx = trimmed.indexOf(']');
        if (closingIdx === -1 || closingIdx === 1) {
          diagnostics.push({
            line: lineNumber,
            column: 1,
            severity: 'error',
            code: 'ERR_INI_UNCLOSED_SECTION',
            message: 'Section header must be enclosed in matching [brackets].',
          });
        }
        continue;
      }

      if (format === 'conf') {
        // Space-delimited directive style (e.g. redis.conf: `port 6379`)
        if (trimmed.startsWith('=') || /^[^\s=]+\s*=\s*$/.test(trimmed)) {
          diagnostics.push({
            line: lineNumber,
            column: 1,
            severity: 'error',
            code: 'ERR_CONF_INVALID_DIRECTIVE',
            message: 'Malformed directive syntax in configuration file.',
          });
        }
        const quoteCount = (trimmed.match(/(?<!\\)"/g) ?? []).length;
        if (quoteCount % 2 !== 0) {
          diagnostics.push({
            line: lineNumber,
            column: 1,
            severity: 'error',
            code: 'ERR_CONF_UNCLOSED_QUOTE',
            message: 'Unterminated double-quoted string literal.',
          });
        }
        continue;
      }

      const eqIndex = trimmed.indexOf('=');
      if (eqIndex === -1) {
        diagnostics.push({
          line: lineNumber,
          column: 1,
          severity: 'error',
          code: 'ERR_INI_MISSING_EQUALS',
          message: `Expected "key = value" assignment or [section], found "${trimmed.slice(0, 32)}".`,
        });
        continue;
      }

      const key = trimmed.slice(0, eqIndex).trim();
      if (!key || !/^[A-Za-z0-9_.-]+$/.test(key)) {
        diagnostics.push({
          line: lineNumber,
          column: 1,
          severity: 'error',
          code: 'ERR_INI_INVALID_KEY',
          message: `Invalid configuration key "${key || '(empty)'}".`,
        });
        continue;
      }

      const rawValueSegment = trimmed.slice(eqIndex + 1).trim();
      const quoteCount = (rawValueSegment.match(/(?<!\\)"/g) ?? []).length;
      if (quoteCount % 2 !== 0) {
        diagnostics.push({
          line: lineNumber,
          column: eqIndex + 2,
          severity: 'error',
          code: 'ERR_INI_UNCLOSED_QUOTE',
          message: `Unterminated quote on "${key}".`,
        });
        continue;
      }

      // Strip inline comment outside quotes
      const valueWithoutComment = stripInlineIniComment(rawValueSegment).trim();
      if (BYTE_SIZE_KEYS.has(key.toLowerCase())) {
        if (
          valueWithoutComment !== '-1' &&
          !/^\d+[KMGkmg]?$/.test(valueWithoutComment)
        ) {
          diagnostics.push({
            line: lineNumber,
            column: eqIndex + 2,
            severity: 'error',
            code: 'ERR_INI_INVALID_SIZE',
            message: `Invalid byte size "${valueWithoutComment}" for ${key}. Use e.g. 256M, 512M, 1G, or -1.`,
          });
        }
      } else if (INT_KEYS.has(key.toLowerCase())) {
        if (!/^-?\d+$/.test(valueWithoutComment)) {
          diagnostics.push({
            line: lineNumber,
            column: eqIndex + 2,
            severity: 'error',
            code: 'ERR_INI_INVALID_INTEGER',
            message: `Expected integer value for ${key}, got "${valueWithoutComment}".`,
          });
        }
      }
    }
    return diagnostics;
  }

  if (format === 'nginx' || format === 'caddy') {
    let braceDepth = 0;
    for (let index = 0; index < lines.length; index += 1) {
      const lineNumber = index + 1;
      const trimmed = (lines[index] ?? '').trim();
      if (!trimmed || trimmed.startsWith('#')) continue;
      for (const ch of trimmed) {
        if (ch === '{') braceDepth += 1;
        if (ch === '}') {
          braceDepth -= 1;
          if (braceDepth < 0) {
            diagnostics.push({
              line: lineNumber,
              column: 1,
              severity: 'error',
              code: 'ERR_BLOCK_UNMATCHED_CLOSE',
              message: 'Unexpected closing brace "}".',
            });
            braceDepth = 0;
          }
        }
      }
      if (
        format === 'nginx' &&
        !trimmed.endsWith('{') &&
        !trimmed.endsWith('}') &&
        !trimmed.endsWith(';')
      ) {
        diagnostics.push({
          line: lineNumber,
          column: trimmed.length,
          severity: 'error',
          code: 'ERR_NGINX_MISSING_SEMICOLON',
          message: 'Nginx directive must terminate with ";" or open a "{ ... }" block.',
        });
      }
    }
    if (braceDepth > 0) {
      diagnostics.push({
        line: lines.length,
        column: 1,
        severity: 'error',
        code: 'ERR_BLOCK_UNCLOSED',
        message: `Missing ${braceDepth} closing brace(s) "}".`,
      });
    }
    return diagnostics;
  }

  return diagnostics;
}

function stripInlineIniComment(valueSegment: string): string {
  let inDoubleQuotes = false;
  let inSingleQuotes = false;
  for (let i = 0; i < valueSegment.length; i += 1) {
    const ch = valueSegment[i];
    if (ch === '"' && !inSingleQuotes) {
      inDoubleQuotes = !inDoubleQuotes;
    } else if (ch === "'" && !inDoubleQuotes) {
      inSingleQuotes = !inSingleQuotes;
    } else if ((ch === ';' || ch === '#') && !inDoubleQuotes && !inSingleQuotes) {
      return valueSegment.slice(0, i);
    }
  }
  return valueSegment;
}

function splitValueAndInlineComment(afterEquals: string): {
  leadingSpace: string;
  value: string;
  trailing: string;
} {
  const leadingMatch = afterEquals.match(/^(\s*)/);
  const leadingSpace = leadingMatch?.[1] ?? '';
  const rest = afterEquals.slice(leadingSpace.length);

  let inDouble = false;
  let inSingle = false;
  let commentIdx = -1;
  for (let i = 0; i < rest.length; i += 1) {
    const ch = rest[i];
    if (ch === '"' && !inSingle) inDouble = !inDouble;
    else if (ch === "'" && !inDouble) inSingle = !inSingle;
    else if ((ch === ';' || ch === '#') && !inDouble && !inSingle) {
      commentIdx = i;
      break;
    }
  }

  if (commentIdx === -1) {
    const trimmedRight = rest.trimEnd();
    return {
      leadingSpace,
      value: trimmedRight,
      trailing: rest.slice(trimmedRight.length),
    };
  }

  const beforeComment = rest.slice(0, commentIdx);
  const trimmedValue = beforeComment.trimEnd();
  const gapBeforeComment = beforeComment.slice(trimmedValue.length);
  return {
    leadingSpace,
    value: trimmedValue,
    trailing: gapBeforeComment + rest.slice(commentIdx),
  };
}

/**
 * Lossless INI CST span-patcher: replaces ONLY value spans for patched keys while keeping
 * every comment, inline comment, section header, blank line, indentation, and EOL intact.
 */
export function patchIniLossless(
  rawContent: string,
  patches: VisualConfigPatch[],
): { patchedContent: string; changedKeys: string[] } {
  const eol = rawContent.includes('\r\n') ? '\r\n' : '\n';
  const lines = rawContent.split(/\r?\n/);
  const changedKeys: string[] = [];

  for (const patch of patches) {
    const targetKeyLower = patch.key.trim().toLowerCase();
    let replaced = false;

    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i] ?? '';
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith(';') || trimmed.startsWith('#') || trimmed.startsWith('[')) {
        continue;
      }

      const eqIndex = line.indexOf('=');
      if (eqIndex === -1) continue;

      const keySegment = line.slice(0, eqIndex);
      if (keySegment.trim().toLowerCase() === targetKeyLower) {
        const afterEquals = line.slice(eqIndex + 1);
        const parts = splitValueAndInlineComment(afterEquals);
        const nextLine = `${keySegment}=${parts.leadingSpace || ' '}${patch.value}${parts.trailing}`;
        if (nextLine !== line) {
          lines[i] = nextLine;
          changedKeys.push(patch.key);
        }
        replaced = true;
        break;
      }
    }

    if (!replaced) {
      lines.push(`${patch.key} = ${patch.value}`);
      changedKeys.push(patch.key);
    }
  }

  return {
    patchedContent: lines.join(eol),
    changedKeys,
  };
}

function patchNginxLossless(
  rawContent: string,
  patches: VisualConfigPatch[],
): { patchedContent: string; changedKeys: string[] } {
  const eol = rawContent.includes('\r\n') ? '\r\n' : '\n';
  const lines = rawContent.split(/\r?\n/);
  const changedKeys: string[] = [];

  for (const patch of patches) {
    let replaced = false;
    const directiveRe = new RegExp(`^(\\s*${escapeRegex(patch.key)}\\s+)([^;#]+)(;.*)$`);
    for (let i = 0; i < lines.length; i += 1) {
      const line = lines[i] ?? '';
      const match = line.match(directiveRe);
      if (match) {
        const nextLine = `${match[1]}${patch.value}${match[3]}`;
        if (nextLine !== line) {
          lines[i] = nextLine;
          changedKeys.push(patch.key);
        }
        replaced = true;
        break;
      }
    }
    if (!replaced) {
      lines.push(`${patch.key} ${patch.value};`);
      changedKeys.push(patch.key);
    }
  }

  return { patchedContent: lines.join(eol), changedKeys };
}

function escapeRegex(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function extractIniValue(rawContent: string, key: string, fallback: string): string {
  const keyLower = key.toLowerCase();
  for (const line of rawContent.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith(';') || trimmed.startsWith('#') || trimmed.startsWith('[')) {
      continue;
    }
    const eqIndex = trimmed.indexOf('=');
    if (eqIndex === -1) continue;
    if (trimmed.slice(0, eqIndex).trim().toLowerCase() === keyLower) {
      return stripInlineIniComment(trimmed.slice(eqIndex + 1)).trim();
    }
  }
  return fallback;
}

function extractNginxValue(rawContent: string, key: string, fallback: string): string {
  const re = new RegExp(`^\\s*${escapeRegex(key)}\\s+([^;#]+);`);
  for (const line of rawContent.split(/\r?\n/)) {
    const match = line.match(re);
    if (match?.[1]) {
      return match[1].trim();
    }
  }
  return fallback;
}

// ---------------------------------------------------------------------------
// Browser-Preview Stateful Simulation (33 Built-in Modules, 12 Phase 2 Core)
// ---------------------------------------------------------------------------

const SHA_PREFIX = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852';

function makePreviewSha(tag: string): string {
  let hash = 0;
  for (let i = 0; i < tag.length; i += 1) {
    hash = (hash * 31 + tag.charCodeAt(i)) >>> 0;
  }
  return `${SHA_PREFIX}${hash.toString(16).padStart(4, '0')}`.slice(0, 64);
}

function createInitialCatalog(): ServiceCatalogItem[] {
  return [
    // --- Web servers & network (7) ---
    {
      id: 'nginx',
      name: 'Nginx',
      category: 'web_server',
      phase2Core: true,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 80, https: 443 },
      installedVersions: [
        {
          serviceId: 'nginx',
          version: '1.27.4',
          installPath: 'C:\\MyEnv\\services\\nginx\\1.27.4',
          binPath: 'C:\\MyEnv\\services\\nginx\\1.27.4\\nginx.exe',
          port: 80,
          sha256: makePreviewSha('nginx-1.27.4'),
        },
        {
          serviceId: 'nginx',
          version: '1.26.2',
          installPath: 'C:\\MyEnv\\services\\nginx\\1.26.2',
          binPath: 'C:\\MyEnv\\services\\nginx\\1.26.2\\nginx.exe',
          port: 80,
          sha256: makePreviewSha('nginx-1.26.2'),
        },
      ],
      activeVersion: '1.27.4',
      runtimeState: 'running',
      runningPid: 4120,
      windowsNotes:
        'Uses forward slashes and double quotes for all paths; validates nginx -t before reload.',
      dataDirProtected: false,
    },
    {
      id: 'apache',
      name: 'Apache HTTP Server',
      category: 'web_server',
      phase2Core: true,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 80, https: 443 },
      installedVersions: [
        {
          serviceId: 'apache',
          version: '2.4.62',
          installPath: 'C:\\MyEnv\\services\\apache\\2.4.62',
          binPath: 'C:\\MyEnv\\services\\apache\\2.4.62\\bin\\httpd.exe',
          port: 80,
          sha256: makePreviewSha('apache-2.4.62'),
        },
      ],
      activeVersion: '2.4.62',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Quotes Define SRVROOT safely for Windows paths with spaces; validates httpd -t before reload.',
      dataDirProtected: false,
    },
    {
      id: 'caddy',
      name: 'Caddy',
      category: 'web_server',
      phase2Core: true,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 80, https: 443 },
      installedVersions: [
        {
          serviceId: 'caddy',
          version: '2.8.4',
          installPath: 'C:\\MyEnv\\services\\caddy\\2.8.4',
          binPath: 'C:\\MyEnv\\services\\caddy\\2.8.4\\caddy.exe',
          port: 80,
          sha256: makePreviewSha('caddy-2.8.4'),
        },
      ],
      activeVersion: '2.8.4',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Uses local Caddyfile with MyEnv Root CA leaf SAN certificates.',
      dataDirProtected: false,
    },
    {
      id: 'frankenphp',
      name: 'FrankenPHP',
      category: 'web_server',
      phase2Core: false,
      exclusiveSingleInstance: true,
      platformSupport: {
        status: 'unsupported_native',
        reason:
          'Linux/macOS/WSL-only: FrankenPHP does not provide an official stable native Windows binary.',
      },
      defaultPorts: { http: 80, https: 443 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'unsupported',
      runningPid: null,
      windowsNotes:
        'Linux/macOS/WSL-only on Windows. Card renders disabled with explicit WSL/v2.0 guidance.',
      dataDirProtected: false,
    },
    {
      id: 'httpserver',
      name: 'Instant Static HTTP Server',
      category: 'network',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 8080 },
      installedVersions: [
        {
          serviceId: 'httpserver',
          version: 'built-in',
          installPath: 'embedded://httpserver',
          binPath: 'embedded://httpserver',
          port: 8080,
          sha256: null,
        },
      ],
      activeVersion: 'built-in',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Built-in native Rust axum static server inside myenv.exe with zero external downloads.',
      dataDirProtected: false,
    },
    {
      id: 'ftp-srv',
      name: 'Embedded FTP Server',
      category: 'network',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { ftp: 2121 },
      installedVersions: [
        {
          serviceId: 'ftp-srv',
          version: 'built-in',
          installPath: 'embedded://ftp-srv',
          binPath: 'embedded://ftp-srv',
          port: 2121,
          sha256: null,
        },
      ],
      activeVersion: 'built-in',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Built-in Rust async FTP/FTPS server on non-privileged port 2121.',
      dataDirProtected: false,
    },
    {
      id: 'dns',
      name: 'Optional Port-53 Wildcard DNS',
      category: 'network',
      phase2Core: false,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { dns: 53 },
      installedVersions: [
        {
          serviceId: 'dns',
          version: 'built-in',
          installPath: 'embedded://dns',
          binPath: 'embedded://dns',
          port: 53,
          sha256: null,
        },
      ],
      activeVersion: 'built-in',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Opt-in wildcard *.test -> 127.0.0.1 server with NIC DNS snapshot & automatic rollback.',
      dataDirProtected: false,
    },

    // --- Languages & runtimes (10) ---
    {
      id: 'php',
      name: 'PHP (Multi-Version)',
      category: 'language_runtime',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { fastcgi: 9500, xdebug: 9600 },
      installedVersions: [
        {
          serviceId: 'php',
          version: '8.4.5',
          installPath: 'C:\\MyEnv\\services\\php\\8.4.5',
          binPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php-cgi.exe',
          port: 9500,
          sha256: makePreviewSha('php-8.4.5'),
        },
        {
          serviceId: 'php',
          version: '8.3.16',
          installPath: 'C:\\MyEnv\\services\\php\\8.3.16',
          binPath: 'C:\\MyEnv\\services\\php\\8.3.16\\php-cgi.exe',
          port: 9501,
          sha256: makePreviewSha('php-8.3.16'),
        },
      ],
      activeVersion: '8.4.5',
      runtimeState: 'running',
      runningPid: 4210,
      windowsNotes:
        'FastCGI pool in dedicated band 9500-9599, Xdebug on-demand pool in 9600-9699, strict TS/NTS VS16/VS17 .dll catalog.',
      dataDirProtected: false,
    },
    {
      id: 'node',
      name: 'Node.js',
      category: 'language_runtime',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [
        {
          serviceId: 'node',
          version: '22.14.0',
          installPath: 'C:\\MyEnv\\services\\node\\22.14.0',
          binPath: 'C:\\MyEnv\\services\\node\\22.14.0\\node.exe',
          port: null,
          sha256: makePreviewSha('node-22.14.0'),
        },
        {
          serviceId: 'node',
          version: '20.18.1',
          installPath: 'C:\\MyEnv\\services\\node\\20.18.1',
          binPath: 'C:\\MyEnv\\services\\node\\20.18.1\\node.exe',
          port: null,
          sha256: makePreviewSha('node-20.18.1'),
        },
      ],
      activeVersion: '22.14.0',
      runtimeState: 'running',
      runningPid: null,
      windowsNotes:
        'Injects NODE_EXTRA_CA_CERTS for MyEnv Local CA and reads .nvmrc/.node-version.',
      dataDirProtected: false,
    },
    {
      id: 'bun',
      name: 'Bun',
      category: 'language_runtime',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [
        {
          serviceId: 'bun',
          version: '1.2.4',
          installPath: 'C:\\MyEnv\\services\\bun\\1.2.4',
          binPath: 'C:\\MyEnv\\services\\bun\\1.2.4\\bun.exe',
          port: null,
          sha256: makePreviewSha('bun-1.2.4'),
        },
      ],
      activeVersion: '1.2.4',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Official bun-windows-x64.zip portable runtime and package manager.',
      dataDirProtected: false,
    },
    {
      id: 'deno',
      name: 'Deno',
      category: 'language_runtime',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [
        {
          serviceId: 'deno',
          version: '2.1.9',
          installPath: 'C:\\MyEnv\\services\\deno\\2.1.9',
          binPath: 'C:\\MyEnv\\services\\deno\\2.1.9\\deno.exe',
          port: null,
          sha256: makePreviewSha('deno-2.1.9'),
        },
      ],
      activeVersion: '2.1.9',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Official deno-x86_64-pc-windows-msvc.zip with per-version cache isolation.',
      dataDirProtected: false,
    },
    {
      id: 'go',
      name: 'Go',
      category: 'language_runtime',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Isolated GOROOT and GOPATH managed per project via .myenv.',
      dataDirProtected: false,
    },
    {
      id: 'python',
      name: 'Python',
      category: 'language_runtime',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Portable embeddable Python ZIP with pip/venv bootstrap and REQUESTS_CA_BUNDLE trust.',
      dataDirProtected: false,
    },
    {
      id: 'java',
      name: 'Java (Temurin JDK + Maven + Gradle)',
      category: 'language_runtime',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Manages JAVA_HOME, MAVEN_HOME, and GRADLE_HOME per project via .myenv.',
      dataDirProtected: false,
    },
    {
      id: 'rust',
      name: 'Rust Toolchain',
      category: 'language_runtime',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Portable stable/nightly rustc and cargo toolchain integrated with Code Playground.',
      dataDirProtected: false,
    },
    {
      id: 'dotnet',
      name: '.NET SDK',
      category: 'language_runtime',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Isolates DOTNET_ROOT per version without polluting global machine PATH.',
      dataDirProtected: false,
    },
    {
      id: 'flutter',
      name: 'Flutter SDK',
      category: 'language_runtime',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Integrated with .myenv PATH switching and flutter doctor diagnostics.',
      dataDirProtected: false,
    },

    // --- Portable native databases (6) ---
    {
      id: 'mysql',
      name: 'MySQL',
      category: 'database',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { tcp: 3306 },
      installedVersions: [
        {
          serviceId: 'mysql',
          version: '8.4.3',
          installPath: 'C:\\MyEnv\\services\\mysql\\8.4.3',
          binPath: 'C:\\MyEnv\\services\\mysql\\8.4.3\\bin\\mysqld.exe',
          port: 3306,
          sha256: makePreviewSha('mysql-8.4.3'),
        },
        {
          serviceId: 'mysql',
          version: '8.0.40',
          installPath: 'C:\\MyEnv\\services\\mysql\\8.0.40',
          binPath: 'C:\\MyEnv\\services\\mysql\\8.0.40\\bin\\mysqld.exe',
          port: 3306,
          sha256: makePreviewSha('mysql-8.0.40'),
        },
      ],
      activeVersion: '8.4.3',
      runtimeState: 'running',
      runningPid: 4384,
      windowsNotes:
        'Guards ibdata1/mysql/ before initialization; isolated DataDir under data/mysql/<major>.',
      dataDirProtected: true,
    },
    {
      id: 'mariadb',
      name: 'MariaDB',
      category: 'database',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { tcp: 3307 },
      installedVersions: [
        {
          serviceId: 'mariadb',
          version: '11.4.4',
          installPath: 'C:\\MyEnv\\services\\mariadb\\11.4.4',
          binPath: 'C:\\MyEnv\\services\\mariadb\\11.4.4\\bin\\mariadbd.exe',
          port: 3307,
          sha256: makePreviewSha('mariadb-11.4.4'),
        },
      ],
      activeVersion: '11.4.4',
      runtimeState: 'running',
      runningPid: 4512,
      windowsNotes:
        'Runs independently on :3307 in parallel with MySQL :3306 with isolated DataDir.',
      dataDirProtected: true,
    },
    {
      id: 'postgresql',
      name: 'PostgreSQL',
      category: 'database',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { tcp: 5432 },
      installedVersions: [
        {
          serviceId: 'postgresql',
          version: '17.2',
          installPath: 'C:\\MyEnv\\services\\postgresql\\17.2',
          binPath: 'C:\\MyEnv\\services\\postgresql\\17.2\\bin\\pg_ctl.exe',
          port: 5432,
          sha256: makePreviewSha('postgresql-17.2'),
        },
      ],
      activeVersion: '17.2',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Strict PG_VERSION guard prevents destructive re-init; pg_dump compressed snapshots.',
      dataDirProtected: true,
    },
    {
      id: 'sqlite',
      name: 'SQLite / LibSQL',
      category: 'database',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: {},
      installedVersions: [
        {
          serviceId: 'sqlite',
          version: '3.48.0',
          installPath: 'embedded://sqlite',
          binPath: 'embedded://sqlite',
          port: null,
          sha256: null,
        },
      ],
      activeVersion: '3.48.0',
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Zero-daemon file-based tracker for .sqlite/.db files with WAL snapshot support.',
      dataDirProtected: true,
    },
    {
      id: 'mongodb',
      name: 'MongoDB',
      category: 'database',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { tcp: 27017 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Standalone plus optional 1-Node rs0 Replica Set toggle; WiredTiger non-destructive guard.',
      dataDirProtected: true,
    },
    {
      id: 'qdrant',
      name: 'Qdrant (Vector DB)',
      category: 'database',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 6333, grpc: 6334 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Native Rust vector database with local dashboard at :6333/dashboard.',
      dataDirProtected: true,
    },

    // --- Cache, queue, search, storage & mail (7) ---
    {
      id: 'redis',
      name: 'Redis',
      category: 'cache_queue',
      phase2Core: true,
      exclusiveSingleInstance: false,
      platformSupport: {
        status: 'community_windows_build',
        note: 'Community Windows build (redis-windows) verified via SHA-256.',
      },
      defaultPorts: { tcp: 6379 },
      installedVersions: [
        {
          serviceId: 'redis',
          version: '7.4.2',
          installPath: 'C:\\MyEnv\\services\\redis\\7.4.2',
          binPath: 'C:\\MyEnv\\services\\redis\\7.4.2\\redis-server.exe',
          port: 6379,
          sha256: makePreviewSha('redis-7.4.2'),
        },
      ],
      activeVersion: '7.4.2',
      runtimeState: 'running',
      runningPid: 4640,
      windowsNotes:
        'Community Windows build labeled transparently in UI; supports password and appendonly persistence.',
      dataDirProtected: false,
    },
    {
      id: 'memcached',
      name: 'Memcached',
      category: 'cache_queue',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: {
        status: 'community_windows_build',
        note: 'Community Windows Win64 portable build verified via SHA-256.',
      },
      defaultPorts: { tcp: 11211 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Community Windows build labeled transparently in UI; configured via Dual-Mode CodeMirror 6.',
      dataDirProtected: false,
    },
    {
      id: 'rabbitmq',
      name: 'RabbitMQ',
      category: 'cache_queue',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { amqp: 5672, management: 15672 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Automatically resolves portable Erlang/OTP dependency, injects ERLANG_HOME, and enables rabbitmq_management.',
      dataDirProtected: false,
    },
    {
      id: 'elasticsearch',
      name: 'Elasticsearch',
      category: 'search_storage',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 9200, transport: 9300 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Single-node local preset with bundled JDK and 512m heap; conflict-free from PHP FastCGI 9500-9599.',
      dataDirProtected: false,
    },
    {
      id: 'meilisearch',
      name: 'Meilisearch',
      category: 'search_storage',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 7700 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes: 'Single Windows amd64 binary with automatic local dev master key.',
      dataDirProtected: false,
    },
    {
      id: 'minio',
      name: 'MinIO',
      category: 'search_storage',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { s3: 9000, console: 9001 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Local S3-compatible object storage in <DataDir>/data/minio; conflict-free on :9000/:9001.',
      dataDirProtected: false,
    },
    {
      id: 'mailpit',
      name: 'Mailpit',
      category: 'mail',
      phase2Core: true,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { smtp: 1025, ui: 8025 },
      installedVersions: [
        {
          serviceId: 'mailpit',
          version: '1.22.3',
          installPath: 'C:\\MyEnv\\services\\mailpit\\1.22.3',
          binPath: 'C:\\MyEnv\\services\\mailpit\\1.22.3\\mailpit.exe',
          port: 8025,
          sha256: makePreviewSha('mailpit-1.22.3'),
        },
      ],
      activeVersion: '1.22.3',
      runtimeState: 'running',
      runningPid: 4720,
      windowsNotes:
        'Rendered inside Debug Hub Tab 3 as sandboxed iframe http://127.0.0.1:8025 isolated from __TAURI__.',
      dataDirProtected: false,
    },

    // --- Local AI & automation (3) ---
    {
      id: 'ollama',
      name: 'Ollama',
      category: 'local_ai',
      phase2Core: false,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 11434 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Headless ollama serve with managed OLLAMA_MODELS directory and GPU VRAM telemetry.',
      dataDirProtected: false,
    },
    {
      id: 'llama-cpp',
      name: 'llama.cpp',
      category: 'local_ai',
      phase2Core: false,
      exclusiveSingleInstance: false,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 8081 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'CPU/CUDA/Vulkan backend pairing with resumable SHA-256 Hugging Face GGUF downloads.',
      dataDirProtected: false,
    },
    {
      id: 'n8n',
      name: 'n8n',
      category: 'local_ai',
      phase2Core: false,
      exclusiveSingleInstance: true,
      platformSupport: { status: 'supported' },
      defaultPorts: { http: 5678 },
      installedVersions: [],
      activeVersion: null,
      runtimeState: 'stopped',
      runningPid: null,
      windowsNotes:
        'Runs on managed Node.js with persistent N8N_USER_FOLDER under <DataDir>/data/n8n.',
      dataDirProtected: false,
    },
  ];
}

interface PreviewConfigRecord {
  configPath: string;
  format: ConfigFormat;
  rawContent: string;
  lastValidContent: string;
  lastValidBackupAt: string;
}

const DEFAULT_PHP_INI = `; MyEnv managed PHP configuration (lossless CST span-patcher)
; Custom developer comment: preserve this header verbatim on Visual Form saves!

[PHP]
engine = On
memory_limit = 512M ; keep inline comment intact
upload_max_filesize = 64M
post_max_size = 64M
max_execution_time = 120
display_errors = On
error_reporting = E_ALL
date.timezone = UTC

[opcache]
zend_extension = php_opcache.dll
opcache.enable = 1
opcache.memory_consumption = 128

[Extensions]
extension = php_pdo_mysql.dll
extension = php_pdo_pgsql.dll
extension = php_mbstring.dll
extension = php_intl.dll
extension = php_gd.dll
extension = php_curl.dll
extension = php_zip.dll
extension = php_bcmath.dll
extension = php_sqlite3.dll
; extension = php_redis.dll
; zend_extension = php_xdebug.dll
`;

const DEFAULT_NGINX_CONF = `# MyEnv managed Nginx configuration
# Custom developer comment: keep forward slashes and double quotes

worker_processes 2;

events {
    worker_connections 1024;
}

http {
    include "mime.types";
    default_type application/octet-stream;
    sendfile on;
    keepalive_timeout 65;
    client_max_body_size 64M;
}
`;

const DEFAULT_MYSQL_INI = `; MyEnv managed MySQL 8.4 configuration
; DataDir guard active: ibdata1 protected against destructive re-init

[mysqld]
port = 3306
bind-address = 127.0.0.1
max_connections = 150
innodb_buffer_pool_size = 256M ; tune per workstation RAM
character-set-server = utf8mb4
`;

const DEFAULT_MARIADB_INI = `; MyEnv managed MariaDB 11.4 configuration
; Runs in parallel alongside MySQL :3306 using isolated port :3307

[mysqld]
port = 3307
bind-address = 127.0.0.1
max_connections = 150
innodb_buffer_pool_size = 256M
character-set-server = utf8mb4
`;

const DEFAULT_REDIS_CONF = `# MyEnv managed Redis configuration (Community Windows build)
bind 127.0.0.1
port 6379
maxmemory 256mb
appendonly yes
`;

function createInitialConfigs(): Record<string, PreviewConfigRecord> {
  return {
    'php:8.4.5': {
      configPath: 'C:\\MyEnv\\services\\php\\8.4.5\\php.ini',
      format: 'ini',
      rawContent: DEFAULT_PHP_INI,
      lastValidContent: DEFAULT_PHP_INI,
      lastValidBackupAt: '2026-12-11T03:30:00Z',
    },
    'php:8.3.16': {
      configPath: 'C:\\MyEnv\\services\\php\\8.3.16\\php.ini',
      format: 'ini',
      rawContent: DEFAULT_PHP_INI.replace('PHP configuration', 'PHP 8.3.16 configuration'),
      lastValidContent: DEFAULT_PHP_INI.replace('PHP configuration', 'PHP 8.3.16 configuration'),
      lastValidBackupAt: '2026-12-11T03:30:00Z',
    },
    'nginx:1.27.4': {
      configPath: 'C:\\MyEnv\\services\\nginx\\1.27.4\\conf\\nginx.conf',
      format: 'nginx',
      rawContent: DEFAULT_NGINX_CONF,
      lastValidContent: DEFAULT_NGINX_CONF,
      lastValidBackupAt: '2026-12-11T03:30:00Z',
    },
    'mysql:8.4.3': {
      configPath: 'C:\\MyEnv\\services\\mysql\\8.4.3\\my.ini',
      format: 'ini',
      rawContent: DEFAULT_MYSQL_INI,
      lastValidContent: DEFAULT_MYSQL_INI,
      lastValidBackupAt: '2026-12-11T03:30:00Z',
    },
    'mariadb:11.4.4': {
      configPath: 'C:\\MyEnv\\services\\mariadb\\11.4.4\\my.ini',
      format: 'ini',
      rawContent: DEFAULT_MARIADB_INI,
      lastValidContent: DEFAULT_MARIADB_INI,
      lastValidBackupAt: '2026-12-11T03:30:00Z',
    },
    'redis:7.4.2': {
      configPath: 'C:\\MyEnv\\services\\redis\\7.4.2\\redis.conf',
      format: 'conf',
      rawContent: DEFAULT_REDIS_CONF,
      lastValidContent: DEFAULT_REDIS_CONF,
      lastValidBackupAt: '2026-12-11T03:30:00Z',
    },
  };
}

function buildVisualFields(
  serviceId: string,
  format: ConfigFormat,
  rawContent: string,
): VisualConfigField[] {
  if (serviceId === 'php') {
    return [
      {
        key: 'memory_limit',
        label: 'Memory limit',
        section: 'PHP',
        fieldType: 'size',
        value: extractIniValue(rawContent, 'memory_limit', '512M'),
        defaultValue: '512M',
        description: 'Maximum memory a PHP script may consume (e.g. 256M, 512M, 1G, or -1).',
      },
      {
        key: 'upload_max_filesize',
        label: 'Upload max filesize',
        section: 'PHP',
        fieldType: 'size',
        value: extractIniValue(rawContent, 'upload_max_filesize', '64M'),
        defaultValue: '64M',
        description: 'Maximum allowed size for uploaded files.',
      },
      {
        key: 'post_max_size',
        label: 'Post max size',
        section: 'PHP',
        fieldType: 'size',
        value: extractIniValue(rawContent, 'post_max_size', '64M'),
        defaultValue: '64M',
        description: 'Maximum size of POST data that PHP accepts.',
      },
      {
        key: 'max_execution_time',
        label: 'Max execution time (seconds)',
        section: 'PHP',
        fieldType: 'number',
        value: extractIniValue(rawContent, 'max_execution_time', '120'),
        defaultValue: '120',
        description: 'Maximum execution time in seconds before a script is terminated.',
      },
      {
        key: 'display_errors',
        label: 'Display errors',
        section: 'PHP',
        fieldType: 'select',
        value: extractIniValue(rawContent, 'display_errors', 'On'),
        defaultValue: 'On',
        description: 'Print errors directly to output during local development.',
        options: ['On', 'Off'],
      },
      {
        key: 'date.timezone',
        label: 'Default timezone',
        section: 'PHP',
        fieldType: 'text',
        value: extractIniValue(rawContent, 'date.timezone', 'UTC'),
        defaultValue: 'UTC',
        description: 'IANA timezone identifier used by PHP date/time functions.',
      },
    ];
  }

  if (serviceId === 'mysql' || serviceId === 'mariadb') {
    const defaultPort = serviceId === 'mariadb' ? '3307' : '3306';
    return [
      {
        key: 'port',
        label: 'TCP port',
        section: 'mysqld',
        fieldType: 'number',
        value: extractIniValue(rawContent, 'port', defaultPort),
        defaultValue: defaultPort,
        description:
          serviceId === 'mariadb'
            ? 'Isolated parallel port alongside MySQL :3306.'
            : 'Default MySQL TCP port.',
      },
      {
        key: 'max_connections',
        label: 'Max connections',
        section: 'mysqld',
        fieldType: 'number',
        value: extractIniValue(rawContent, 'max_connections', '150'),
        defaultValue: '150',
        description: 'Maximum concurrent local database client connections.',
      },
      {
        key: 'innodb_buffer_pool_size',
        label: 'InnoDB buffer pool size',
        section: 'mysqld',
        fieldType: 'size',
        value: extractIniValue(rawContent, 'innodb_buffer_pool_size', '256M'),
        defaultValue: '256M',
        description: 'Memory allocated for caching InnoDB tables and indexes.',
      },
    ];
  }

  if (serviceId === 'nginx' && format === 'nginx') {
    return [
      {
        key: 'worker_processes',
        label: 'Worker processes',
        section: null,
        fieldType: 'number',
        value: extractNginxValue(rawContent, 'worker_processes', '2'),
        defaultValue: '2',
        description: 'Number of Nginx worker processes.',
      },
      {
        key: 'worker_connections',
        label: 'Worker connections',
        section: 'events',
        fieldType: 'number',
        value: extractNginxValue(rawContent, 'worker_connections', '1024'),
        defaultValue: '1024',
        description: 'Simultaneous connections handled per Nginx worker.',
      },
      {
        key: 'client_max_body_size',
        label: 'Client max body size',
        section: 'http',
        fieldType: 'size',
        value: extractNginxValue(rawContent, 'client_max_body_size', '64M'),
        defaultValue: '64M',
        description: 'Maximum request body size accepted by Nginx.',
      },
    ];
  }

  return [];
}

interface PhpExtensionBlueprint {
  id: string;
  name: string;
  dllName: string;
  directive: 'extension' | 'zend_extension';
  description: string;
  category: string;
  bundled: boolean;
  defaultEnabled: boolean;
  previewInstalledUnverified?: boolean;
  supportedPhpVersions: string[];
  supportedThreadSafety: PhpThreadSafety[];
  supportedCompilers: PhpCompiler[];
  supportedArches: PhpArch[];
}

const PHP_EXTENSION_BLUEPRINTS: readonly PhpExtensionBlueprint[] = [
  {
    id: 'xdebug',
    name: 'Xdebug',
    dllName: 'php_xdebug.dll',
    directive: 'zend_extension',
    description: 'Step debugger and profiler routed via on-demand Xdebug port band 9600-9699.',
    category: 'Debug',
    bundled: false,
    defaultEnabled: false,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'redis',
    name: 'Redis (phpredis)',
    dllName: 'php_redis.dll',
    directive: 'extension',
    description: 'High-performance Redis client extension for Laravel cache, queues, and sessions.',
    category: 'Cache',
    bundled: false,
    defaultEnabled: false,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'imagick',
    name: 'ImageMagick (imagick)',
    dllName: 'php_imagick.dll',
    directive: 'extension',
    description: 'ImageMagick bindings for raster/vector image processing.',
    category: 'Media',
    bundled: false,
    defaultEnabled: false,
    supportedPhpVersions: ['8.2', '8.3'],
    supportedThreadSafety: ['NTS'],
    supportedCompilers: ['VS16'],
    supportedArches: ['x64'],
  },
  {
    id: 'intl',
    name: 'Internationalization (intl)',
    dllName: 'php_intl.dll',
    directive: 'extension',
    description: 'ICU locale formatting, collation, and transliteration.',
    category: 'Core',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'gd',
    name: 'GD Graphics',
    dllName: 'php_gd.dll',
    directive: 'extension',
    description: 'Native image creation and manipulation for PNG, JPEG, and WebP.',
    category: 'Media',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'pdo_mysql',
    name: 'PDO MySQL',
    dllName: 'php_pdo_mysql.dll',
    directive: 'extension',
    description: 'PDO driver for MySQL (:3306) and parallel MariaDB (:3307).',
    category: 'Database',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'pdo_pgsql',
    name: 'PDO PostgreSQL',
    dllName: 'php_pdo_pgsql.dll',
    directive: 'extension',
    description: 'PDO driver for portable PostgreSQL (:5432).',
    category: 'Database',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'sqlite3',
    name: 'SQLite3',
    dllName: 'php_sqlite3.dll',
    directive: 'extension',
    description: 'Native SQLite 3 database driver for file-based local development.',
    category: 'Database',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'mbstring',
    name: 'Multibyte String',
    dllName: 'php_mbstring.dll',
    directive: 'extension',
    description: 'UTF-8 and multibyte string handling required by modern PHP frameworks.',
    category: 'Core',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'opcache',
    name: 'Zend OPcache',
    dllName: 'php_opcache.dll',
    directive: 'zend_extension',
    description: 'Bytecode cache improving PHP FastCGI worker throughput.',
    category: 'Performance',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'curl',
    name: 'cURL',
    dllName: 'php_curl.dll',
    directive: 'extension',
    description: 'HTTP/TLS client wired to MyEnv Local Root CA bundle.',
    category: 'Network',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'zip',
    name: 'Zip Archive',
    dllName: 'php_zip.dll',
    directive: 'extension',
    description: 'Read and write ZIP archives used by Composer and package installers.',
    category: 'Core',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'bcmath',
    name: 'BCMath',
    dllName: 'php_bcmath.dll',
    directive: 'extension',
    description: 'Arbitrary-precision decimal arithmetic for financial calculations.',
    category: 'Core',
    bundled: true,
    defaultEnabled: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS', 'TS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
  {
    id: 'igbinary',
    name: 'igbinary',
    dllName: 'php_igbinary.dll',
    directive: 'extension',
    description: 'Compact binary serializer paired with Redis and APCu caches.',
    category: 'Cache',
    bundled: false,
    defaultEnabled: false,
    previewInstalledUnverified: true,
    supportedPhpVersions: ['8.2', '8.3', '8.4'],
    supportedThreadSafety: ['NTS'],
    supportedCompilers: ['VS16', 'VS17'],
    supportedArches: ['x64'],
  },
];

function createInitialConflicts(): PortConflictDiagnosis[] {
  return [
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
      remediationHint:
        'Port 80 is held by Windows HTTP.sys (PID 4). Stop W3SVC (IIS) via Helper or shift Nginx to :8080 / :8443.',
    },
  ];
}

interface PreviewPtySession {
  info: PtySessionInfo;
  onEvent: (event: PtyOutputEvent) => void;
  buffer: string;
  alive: boolean;
}

interface Phase2PreviewState {
  catalog: ServiceCatalogItem[];
  configs: Record<string, PreviewConfigRecord>;
  enabledExtensions: Record<string, Set<string>>;
  conflicts: PortConflictDiagnosis[];
  ptySessions: Map<string, PreviewPtySession>;
  ptyCounter: number;
  pidCounter: number;
}

function createInitialPreviewState(): Phase2PreviewState {
  const defaultEnabled = new Set(
    PHP_EXTENSION_BLUEPRINTS.filter((ext) => ext.defaultEnabled).map((ext) => ext.id),
  );
  return {
    catalog: createInitialCatalog(),
    configs: createInitialConfigs(),
    enabledExtensions: {
      '8.4.5': new Set(defaultEnabled),
      '8.3.16': new Set(defaultEnabled),
    },
    conflicts: createInitialConflicts(),
    ptySessions: new Map(),
    ptyCounter: 0,
    pidCounter: 5200,
  };
}

let previewState: Phase2PreviewState = createInitialPreviewState();

export function resetPhase2PreviewState(): void {
  previewState = createInitialPreviewState();
}

export function getPreviewPortConflictsSync(
  serviceId?: string,
): PortConflictDiagnosis[] {
  const filtered = serviceId
    ? previewState.conflicts.filter((c) => c.expectedOwnerId === serviceId)
    : previewState.conflicts;
  return filtered.map((conflict) => ({
    ...conflict,
    liveOwner: {
      ...conflict.liveOwner,
      httpSysSuspects: [...conflict.liveOwner.httpSysSuspects],
    },
  }));
}

function getOrCreatePreviewConfig(serviceId: string, version: string): PreviewConfigRecord {
  const key = `${serviceId}:${version}`;
  const existing = previewState.configs[key];
  if (existing) {
    return existing;
  }

  const fallbackRaw = `; MyEnv managed ${serviceId} ${version} configuration\n[${serviceId}]\nenabled = true\n`;
  const created: PreviewConfigRecord = {
    configPath: `C:\\MyEnv\\services\\${serviceId}\\${version}\\${serviceId}.ini`,
    format: 'ini',
    rawContent: fallbackRaw,
    lastValidContent: fallbackRaw,
    lastValidBackupAt: '2026-12-11T03:30:00Z',
  };
  previewState.configs[key] = created;
  return created;
}

function getRequiredCompilerForPhp(majorMinor: string): PhpCompiler {
  return majorMinor === '8.4' ? 'VS17' : 'VS16';
}

function toPhpMajorMinor(version: string): string {
  const parts = version.split('.');
  return parts.length >= 2 ? `${parts[0]}.${parts[1]}` : version;
}

function toggleExtensionLineLossless(
  rawContent: string,
  directive: 'extension' | 'zend_extension',
  dllName: string,
  enabled: boolean,
): string {
  const eol = rawContent.includes('\r\n') ? '\r\n' : '\n';
  const lines = rawContent.split(/\r?\n/);
  const escapedDll = escapeRegex(dllName);
  const pattern = new RegExp(
    `^(\\s*)(;\\s*)?(${directive}\\s*=\\s*["']?${escapedDll}["']?)(.*)$`,
    'i',
  );

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i] ?? '';
    const match = line.match(pattern);
    if (match) {
      const indent = match[1] ?? '';
      const assignment = match[3] ?? `${directive} = ${dllName}`;
      const trailing = match[4] ?? '';
      lines[i] = enabled
        ? `${indent}${assignment}${trailing}`
        : `${indent}; ${assignment}${trailing}`;
      return lines.join(eol);
    }
  }

  if (enabled) {
    lines.push(`${directive} = ${dllName}`);
  }
  return lines.join(eol);
}

// ---------------------------------------------------------------------------
// Exported Phase 2 Typed IPC Commands (All 16 Commands)
// ---------------------------------------------------------------------------

export async function listServicesCatalog(): Promise<IpcResult<ServiceCatalogItem[]>> {
  return invokeCommand<ServiceCatalogItem[]>(
    PHASE2_IPC_COMMANDS.servicesListCatalog,
    undefined,
    () =>
      previewState.catalog.map((item) => ({
        ...item,
        defaultPorts: { ...item.defaultPorts },
        platformSupport: { ...item.platformSupport },
        installedVersions: item.installedVersions.map((ver) => ({ ...ver })),
      })),
  );
}

export async function listInstalledVersions(
  args: ListInstalledArgs = {},
): Promise<IpcResult<InstalledVersion[]>> {
  const invokeArgs =
    args.serviceId !== undefined ? { serviceId: args.serviceId } : undefined;
  return invokeCommand<InstalledVersion[]>(
    PHASE2_IPC_COMMANDS.servicesListInstalled,
    invokeArgs,
    () => {
      const matching = args.serviceId
        ? previewState.catalog.filter((svc) => svc.id === args.serviceId)
        : previewState.catalog;
      return matching.flatMap((svc) =>
        svc.installedVersions.map((ver) => ({ ...ver })),
      );
    },
  );
}

export async function startService(
  args: ServiceStartArgs,
): Promise<IpcResult<ServiceLifecycleResult>> {
  const invokeArgs: Record<string, unknown> = {
    serviceId: args.serviceId,
    version: args.version,
  };
  if (args.portOverride !== undefined) {
    invokeArgs.portOverride = args.portOverride;
  }

  return invokeCommand<ServiceLifecycleResult>(
    PHASE2_IPC_COMMANDS.servicesStart,
    invokeArgs,
    () => {
      const svc = previewState.catalog.find((item) => item.id === args.serviceId);
      if (!svc) {
        const err: MyEnvError = {
          code: 'ERR_PROCESS_START_FAILED',
          message: `Unknown service "${args.serviceId}".`,
        };
        throw err;
      }

      if (svc.platformSupport.status === 'unsupported_native') {
        const err: MyEnvError = {
          code: 'ERR_PROCESS_START_FAILED',
          message: svc.platformSupport.reason,
          remediation_hint: 'Use Nginx, Apache, or Caddy natively on Windows.',
        };
        throw err;
      }

      // Stop competing exclusive primary web servers
      if (svc.exclusiveSingleInstance && svc.category === 'web_server') {
        for (const other of previewState.catalog) {
          if (
            other.id !== svc.id &&
            other.exclusiveSingleInstance &&
            other.category === 'web_server' &&
            other.runtimeState === 'running'
          ) {
            other.runtimeState = 'stopped';
            other.runningPid = null;
          }
        }
      }

      if (args.portOverride !== undefined) {
        if ('https' in svc.defaultPorts && args.portOverride === 8443) {
          svc.defaultPorts.https = 8443;
          if ('http' in svc.defaultPorts && svc.defaultPorts.http === 80) {
            svc.defaultPorts.http = 8080;
          }
        } else if ('http' in svc.defaultPorts) {
          svc.defaultPorts.http = args.portOverride;
          if ('https' in svc.defaultPorts && args.portOverride === 8080) {
            svc.defaultPorts.https = 8443;
          }
        } else if ('tcp' in svc.defaultPorts) {
          svc.defaultPorts.tcp = args.portOverride;
        }
        // Clear matching conflicts once shifted off conflicting port
        previewState.conflicts = previewState.conflicts.filter(
          (c) =>
            c.expectedOwnerId !== svc.id &&
            !(
              svc.category === 'web_server' &&
              (c.expectedOwnerId === 'web_server' ||
                c.expectedOwnerId === 'web_server_primary')
            ),
        );
      }

      const nextPid = ++previewState.pidCounter;
      svc.activeVersion = args.version;
      svc.runtimeState = 'running';
      svc.runningPid = nextPid;

      const boundPorts = Object.values(svc.defaultPorts);
      return {
        serviceId: svc.id,
        version: args.version,
        runtimeState: 'running',
        pid: nextPid,
        boundPorts,
        phpFastcgiPort: svc.id === 'php' ? (args.version.startsWith('8.3') ? 9501 : 9500) : null,
        phpXdebugPort: svc.id === 'php' ? (args.version.startsWith('8.3') ? 9601 : 9600) : null,
        rolledBackToBackup: false,
        message: `${svc.name} ${args.version} started cleanly.`,
      };
    },
  );
}

export async function stopService(
  args: ServiceStopArgs,
): Promise<IpcResult<ServiceLifecycleResult>> {
  const invokeArgs: Record<string, unknown> = { serviceId: args.serviceId };
  if (args.version !== undefined) {
    invokeArgs.version = args.version;
  }

  return invokeCommand<ServiceLifecycleResult>(
    PHASE2_IPC_COMMANDS.servicesStop,
    invokeArgs,
    () => {
      const svc = previewState.catalog.find((item) => item.id === args.serviceId);
      if (!svc) {
        const err: MyEnvError = {
          code: 'ERR_INTERNAL',
          message: `Unknown service "${args.serviceId}".`,
        };
        throw err;
      }

      const resolvedVersion = args.version ?? svc.activeVersion ?? 'default';
      svc.runtimeState = 'stopped';
      svc.runningPid = null;

      return {
        serviceId: svc.id,
        version: resolvedVersion,
        runtimeState: 'stopped',
        pid: null,
        boundPorts: [],
        phpFastcgiPort: null,
        phpXdebugPort: null,
        rolledBackToBackup: false,
        message: `${svc.name} stopped cleanly.`,
      };
    },
  );
}

export async function restartService(
  args: ServiceRestartArgs,
): Promise<IpcResult<ServiceLifecycleResult>> {
  return invokeCommand<ServiceLifecycleResult>(
    PHASE2_IPC_COMMANDS.servicesRestart,
    {
      serviceId: args.serviceId,
      version: args.version,
    },
    async () => {
      const started = await startService({
        serviceId: args.serviceId,
        version: args.version,
      });
      if (!started.ok) {
        throw started.error;
      }
      return {
        ...started.data,
        message: `${args.serviceId} ${args.version} restarted cleanly.`,
      };
    },
  );
}

export async function diagnoseServiceConflicts(
  args: DiagnoseConflictsArgs = {},
): Promise<IpcResult<PortConflictDiagnosis[]>> {
  const invokeArgs =
    args.serviceId !== undefined ? { serviceId: args.serviceId } : undefined;
  return invokeCommand<PortConflictDiagnosis[]>(
    PHASE2_IPC_COMMANDS.servicesDiagnoseConflicts,
    invokeArgs,
    () => {
      const filtered = args.serviceId
        ? previewState.conflicts.filter((c) => c.expectedOwnerId === args.serviceId)
        : previewState.conflicts;
      return filtered.map((conflict) => ({
        ...conflict,
        liveOwner: {
          ...conflict.liveOwner,
          httpSysSuspects: [...conflict.liveOwner.httpSysSuspects],
        },
      }));
    },
  );
}

export async function readServiceConfig(
  args: ReadConfigArgs,
): Promise<IpcResult<ServiceConfigDocument>> {
  return invokeCommand<ServiceConfigDocument>(
    PHASE2_IPC_COMMANDS.servicesReadConfig,
    {
      serviceId: args.serviceId,
      version: args.version,
    },
    () => {
      const record = getOrCreatePreviewConfig(args.serviceId, args.version);
      const diagnostics = validateConfigSyntax(record.format, record.rawContent);
      const rawOnly = diagnostics.some((d) => d.severity === 'error');
      return {
        serviceId: args.serviceId,
        version: args.version,
        configPath: record.configPath,
        format: record.format,
        rawContent: record.rawContent,
        visualFields: buildVisualFields(args.serviceId, record.format, record.rawContent),
        diagnostics,
        rawOnly,
        hasBackup: Boolean(record.lastValidContent),
        lastValidBackupAt: record.lastValidBackupAt,
      };
    },
  );
}

export async function patchVisualConfig(
  args: PatchVisualConfigArgs,
): Promise<IpcResult<ConfigPatchResult>> {
  return invokeCommand<ConfigPatchResult>(
    PHASE2_IPC_COMMANDS.servicesPatchVisualConfig,
    {
      serviceId: args.serviceId,
      version: args.version,
      rawContent: args.rawContent,
      patches: args.patches,
    },
    () => {
      const record = getOrCreatePreviewConfig(args.serviceId, args.version);
      const preDiagnostics = validateConfigSyntax(record.format, args.rawContent);
      if (preDiagnostics.some((d) => d.severity === 'error')) {
        return {
          patchedContent: args.rawContent,
          diagnostics: preDiagnostics,
          rawOnly: true,
          changedKeys: [],
        };
      }

      const patchOutcome =
        record.format === 'nginx'
          ? patchNginxLossless(args.rawContent, args.patches)
          : patchIniLossless(args.rawContent, args.patches);
      const postDiagnostics = validateConfigSyntax(
        record.format,
        patchOutcome.patchedContent,
      );
      return {
        patchedContent: patchOutcome.patchedContent,
        diagnostics: postDiagnostics,
        rawOnly: postDiagnostics.some((d) => d.severity === 'error'),
        changedKeys: patchOutcome.changedKeys,
      };
    },
  );
}

export async function validateAndSaveConfig(
  args: ValidateAndSaveConfigArgs,
): Promise<IpcResult<ConfigSaveResult>> {
  return invokeCommand<ConfigSaveResult>(
    PHASE2_IPC_COMMANDS.servicesValidateAndSaveConfig,
    {
      serviceId: args.serviceId,
      version: args.version,
      rawContent: args.rawContent,
      autoRestart: args.autoRestart,
    },
    () => {
      const record = getOrCreatePreviewConfig(args.serviceId, args.version);
      const diagnostics = validateConfigSyntax(record.format, args.rawContent);
      const hasErrors = diagnostics.some((d) => d.severity === 'error');
      const backupPath = `${record.configPath}.bak`;

      if (hasErrors) {
        const firstErr = diagnostics.find((d) => d.severity === 'error');
        const firstErrSummary = firstErr
          ? `line ${firstErr.line}:${firstErr.column ?? 1}: ${firstErr.message}`
          : 'syntax error';
        const err: MyEnvError = {
          code: 'ERR_CONFIG_SYNTAX_INVALID',
          message: `Refusing to save '${record.configPath}' because validation detected syntax errors (${firstErrSummary})`,
          remediation_hint:
            'Fix the highlighted syntax errors in raw mode or click Revert last valid.',
          details: { diagnostics },
        };
        throw err;
      }

      record.lastValidContent = record.rawContent;
      record.rawContent = args.rawContent;
      record.lastValidBackupAt = new Date().toISOString();

      const svc = previewState.catalog.find((item) => item.id === args.serviceId);
      const restarted = Boolean(args.autoRestart && svc?.runtimeState === 'running');

      return {
        saved: true,
        configPath: record.configPath,
        backupPath,
        diagnostics,
        rawOnly: false,
        restarted,
        rolledBack: false,
        message: restarted
          ? 'Configuration saved and service restarted cleanly.'
          : 'Configuration saved cleanly.',
      };
    },
  );
}

export async function revertLastValidConfig(
  args: RevertLastValidConfigArgs,
): Promise<IpcResult<ConfigRevertResult>> {
  return invokeCommand<ConfigRevertResult>(
    PHASE2_IPC_COMMANDS.servicesRevertLastValidConfig,
    {
      serviceId: args.serviceId,
      version: args.version,
    },
    () => {
      const record = getOrCreatePreviewConfig(args.serviceId, args.version);
      const currentLines = record.rawContent.split(/\r?\n/);
      const backupLines = record.lastValidContent.split(/\r?\n/);
      const maxLen = Math.max(currentLines.length, backupLines.length);
      let linesChanged = 0;
      for (let i = 0; i < maxLen; i += 1) {
        if (currentLines[i] !== backupLines[i]) {
          linesChanged += 1;
        }
      }

      record.rawContent = record.lastValidContent;
      const diagnostics = validateConfigSyntax(record.format, record.rawContent);

      return {
        restoredContent: record.rawContent,
        configPath: record.configPath,
        backupPath: `${record.configPath}.bak`,
        linesChanged: Math.max(linesChanged, 1),
        diagnostics,
      };
    },
  );
}

export async function listPhpExtensions(
  args: ListPhpExtensionsArgs,
): Promise<IpcResult<PhpExtensionCatalogResponse>> {
  const invokeArgs: Record<string, unknown> = { version: args.version };
  if (args.threadSafety !== undefined) invokeArgs.threadSafety = args.threadSafety;
  if (args.compiler !== undefined) invokeArgs.compiler = args.compiler;
  if (args.arch !== undefined) invokeArgs.arch = args.arch;

  return invokeCommand<PhpExtensionCatalogResponse>(
    PHASE2_IPC_COMMANDS.servicesListPhpExtensions,
    invokeArgs,
    () => {
      const majorMinor = toPhpMajorMinor(args.version);
      const defaultCompiler = getRequiredCompilerForPhp(majorMinor);
      const threadSafety: PhpThreadSafety = args.threadSafety ?? 'NTS';
      const compiler: PhpCompiler = args.compiler ?? defaultCompiler;
      const arch: PhpArch = args.arch ?? 'x64';
      const enabledSet =
        previewState.enabledExtensions[args.version] ??
        new Set(
          PHP_EXTENSION_BLUEPRINTS.filter((ext) => ext.defaultEnabled).map(
            (ext) => ext.id,
          ),
        );
      previewState.enabledExtensions[args.version] = enabledSet;

      const extensions: PhpExtensionEntry[] = PHP_EXTENSION_BLUEPRINTS.map((bp) => {
        let incompatibilityReason: string | null = null;

        if (!bp.supportedPhpVersions.includes(majorMinor)) {
          incompatibilityReason = `PHP ${majorMinor} is not yet supported by verified ${bp.dllName} builds (supports PHP ${bp.supportedPhpVersions.join(', ')}).`;
        } else if (!bp.supportedThreadSafety.includes(threadSafety)) {
          incompatibilityReason = `Thread safety mismatch: ${bp.dllName} verified build supports ${bp.supportedThreadSafety.join('/')} only (selected ${threadSafety}).`;
        } else if (compiler !== defaultCompiler) {
          incompatibilityReason = `Compiler ABI mismatch: PHP ${majorMinor} requires ${defaultCompiler} builds (selected ${compiler}).`;
        } else if (!bp.supportedCompilers.includes(compiler)) {
          incompatibilityReason = `Compiler mismatch: ${bp.dllName} requires ${bp.supportedCompilers.join('/')} (selected ${compiler}).`;
        } else if (!bp.supportedArches.includes(arch)) {
          incompatibilityReason = `Architecture mismatch: ${bp.dllName} supports ${bp.supportedArches.join('/')} only (selected ${arch}).`;
        }

        const compatible = incompatibilityReason === null;
        const installed =
          bp.bundled ||
          Boolean(bp.previewInstalledUnverified) ||
          enabledSet.has(bp.id);
        const sha256Verified =
          installed &&
          !bp.previewInstalledUnverified &&
          (bp.bundled || enabledSet.has(bp.id));
        const sha256 = installed
          ? makePreviewSha(`${bp.dllName}-${majorMinor}-${threadSafety}-${compiler}`)
          : '';
        return {
          id: bp.id,
          name: bp.name,
          dllName: bp.dllName,
          directive: bp.directive,
          description: bp.description,
          category: bp.category,
          enabled: compatible && enabledSet.has(bp.id),
          installed,
          bundled: bp.bundled,
          compatible,
          incompatibilityReason,
          supportedPhpVersions: [...bp.supportedPhpVersions],
          supportedThreadSafety: [...bp.supportedThreadSafety],
          supportedCompilers: [...bp.supportedCompilers],
          supportedArches: [...bp.supportedArches],
          sha256,
          sha256Verified,
        };
      });

      return {
        phpVersion: args.version,
        phpMajorMinor: majorMinor,
        threadSafety,
        compiler,
        arch,
        fastcgiPort: majorMinor === '8.3' ? 9501 : 9500,
        xdebugPort: majorMinor === '8.3' ? 9601 : 9600,
        extensions,
      };
    },
  );
}

export async function togglePhpExtension(
  args: TogglePhpExtensionArgs,
): Promise<IpcResult<PhpExtensionToggleResult>> {
  const invokeArgs: Record<string, unknown> = {
    version: args.version,
    extensionId: args.extensionId,
    enabled: args.enabled,
  };
  if (args.threadSafety !== undefined) invokeArgs.threadSafety = args.threadSafety;
  if (args.compiler !== undefined) invokeArgs.compiler = args.compiler;

  return invokeCommand<PhpExtensionToggleResult>(
    PHASE2_IPC_COMMANDS.servicesTogglePhpExtension,
    invokeArgs,
    async () => {
      const catalogRes = await listPhpExtensions({
        version: args.version,
        threadSafety: args.threadSafety,
        compiler: args.compiler,
      });
      if (!catalogRes.ok) {
        throw catalogRes.error;
      }

      const entry = catalogRes.data.extensions.find(
        (ext) => ext.id === args.extensionId,
      );
      if (!entry) {
        const err: MyEnvError = {
          code: 'ERR_INTERNAL',
          message: `Unknown PHP extension "${args.extensionId}".`,
        };
        throw err;
      }

      if (!entry.compatible) {
        const err: MyEnvError = {
          code: 'ERR_CONFIG_SYNTAX_INVALID',
          message:
            entry.incompatibilityReason ??
            `Extension ${entry.dllName} is incompatible with current PHP build.`,
          remediation_hint: 'Select a matching PHP version, TS/NTS mode, and VS16/VS17 compiler.',
        };
        throw err;
      }

      const enabledSet = previewState.enabledExtensions[args.version] ?? new Set<string>();
      previewState.enabledExtensions[args.version] = enabledSet;
      if (args.enabled) {
        enabledSet.add(entry.id);
      } else {
        enabledSet.delete(entry.id);
      }

      const configRecord = getOrCreatePreviewConfig('php', args.version);
      const patchedContent = toggleExtensionLineLossless(
        configRecord.rawContent,
        entry.directive,
        entry.dllName,
        args.enabled,
      );
      configRecord.lastValidContent = configRecord.rawContent;
      configRecord.rawContent = patchedContent;
      configRecord.lastValidBackupAt = new Date().toISOString();

      return {
        extensionId: entry.id,
        dllName: entry.dllName,
        enabled: args.enabled,
        configPath: configRecord.configPath,
        patchedContent,
      };
    },
  );
}

export async function ptySpawn(
  args: PtySpawnArgs,
): Promise<IpcResult<PtySessionInfo>> {
  if (!isTauriRuntime()) {
    const sessionId = `preview-pty-${++previewState.ptyCounter}`;
    const shell = (args.shell ?? 'pwsh').trim().toLowerCase();
    const shellLabel =
      shell === 'git-bash' || shell === 'git_bash'
        ? 'Git Bash'
        : shell === 'powershell'
          ? 'Windows PowerShell'
          : 'PowerShell 7';
    const cwd = args.cwd ?? 'C:\\Users\\dev\\Sites\\shop';

    const info: PtySessionInfo = {
      sessionId,
      shellLabel,
      cwd,
      cols: args.cols,
      rows: args.rows,
    };

    previewState.ptySessions.set(sessionId, {
      info,
      onEvent: args.onEvent,
      buffer: '',
      alive: true,
    });

    queueMicrotask(() => {
      const session = previewState.ptySessions.get(sessionId);
      if (session?.alive) {
        session.onEvent({
          event: 'output',
          data: `MyEnv Embedded ConPTY (${shellLabel}) · ${cwd}\r\nPS ${cwd}> `,
        });
      }
    });

    return { ok: true, data: info };
  }

  try {
    const { Channel, invoke } = await import('@tauri-apps/api/core');
    const channel = new Channel<PtyOutputEvent>();
    channel.onmessage = (message) => {
      args.onEvent(message);
    };

    const invokeArgs: Record<string, unknown> = {
      cols: args.cols,
      rows: args.rows,
      onEvent: channel,
    };
    if (args.cwd !== undefined) invokeArgs.cwd = args.cwd;
    if (args.shell !== undefined) invokeArgs.shell = args.shell;

    const data = await invoke<PtySessionInfo>(
      PHASE2_IPC_COMMANDS.ptySpawn,
      invokeArgs,
    );
    return { ok: true, data };
  } catch (err) {
    return { ok: false, error: normalizeMyEnvError(err) };
  }
}

export async function ptyWrite(args: PtyWriteArgs): Promise<IpcResult<void>> {
  return invokeCommand<void>(
    PHASE2_IPC_COMMANDS.ptyWrite,
    {
      sessionId: args.sessionId,
      data: args.data,
    },
    () => {
      const session = previewState.ptySessions.get(args.sessionId);
      if (!session || !session.alive) return;

      // Vim-safe Escape passthrough (\x1b stays inside PTY)
      if (args.data === '\x1b') {
        return;
      }

      const normalized = args.data.replace(/\r\n/g, '\n').replace(/\r/g, '\n');
      if (normalized.includes('\n')) {
        const lines = normalized.split('\n');
        for (let i = 0; i < lines.length - 1; i += 1) {
          const cmd = (session.buffer + (lines[i] ?? '')).trim();
          session.buffer = '';
          let response = '';
          if (cmd === 'php -v') {
            response =
              'PHP 8.4.5 (cli) (NTS Visual C++ 2022 x64) · MyEnv shim active';
          } else if (cmd === 'myenv status') {
            response =
              'Laravel Core: Nginx :80, PHP 8.4 (:9500), MySQL :3306, MariaDB :3307, Redis :6379, Mailpit :8025';
          } else if (cmd === 'mysql --version') {
            response = 'mysql Ver 8.4.3 for Win64 on x86_64 (MyEnv portable)';
          } else if (cmd === 'clear' || cmd === 'cls') {
            response = '\x1b[2J\x1b[H';
          } else if (cmd === 'exit') {
            session.alive = false;
            session.onEvent({ event: 'exit', exitCode: 0 });
            return;
          } else if (cmd) {
            response = `[preview-pty] executed: ${cmd}`;
          }

          if (response) {
            session.onEvent({
              event: 'output',
              data: `${response}\r\nPS ${session.info.cwd}> `,
            });
          } else {
            session.onEvent({
              event: 'output',
              data: `PS ${session.info.cwd}> `,
            });
          }
        }
        session.buffer = lines[lines.length - 1] ?? '';
      } else {
        session.buffer += normalized;
      }
    },
  );
}

export async function ptyResize(args: PtyResizeArgs): Promise<IpcResult<void>> {
  return invokeCommand<void>(
    PHASE2_IPC_COMMANDS.ptyResize,
    {
      sessionId: args.sessionId,
      cols: args.cols,
      rows: args.rows,
    },
    () => {
      const session = previewState.ptySessions.get(args.sessionId);
      if (session) {
        session.info.cols = args.cols;
        session.info.rows = args.rows;
      }
    },
  );
}

export async function ptyKill(args: PtyKillArgs): Promise<IpcResult<void>> {
  return invokeCommand<void>(
    PHASE2_IPC_COMMANDS.ptyKill,
    {
      sessionId: args.sessionId,
    },
    () => {
      const session = previewState.ptySessions.get(args.sessionId);
      if (session) {
        session.alive = false;
        previewState.ptySessions.delete(args.sessionId);
      }
    },
  );
}
