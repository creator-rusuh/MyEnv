export type MyEnvErrorCode =
  | 'ERR_HELPER_REQUIRED'
  | 'ERR_UAC_CANCELLED'
  | 'ERR_PORT_IN_USE'
  | 'ERR_PID4_SYSTEM_PROTECTED'
  | 'ERR_CHECKSUM_MISMATCH'
  | 'ERR_DOWNLOAD_FAILED'
  | 'ERR_PROCESS_START_FAILED'
  | 'ERR_VHOST_INVALID'
  | 'ERR_CONFIG_SYNTAX_INVALID'
  | 'ERR_PATH_OUTSIDE_ALLOWLIST'
  | 'ERR_CLOUD_SYNC_DATADIR'
  | 'ERR_SHELL_INVOCATION_FORBIDDEN'
  | 'ERR_DB_SNAPSHOT_FAILED'
  | 'ERR_MCP_DENIED'
  | 'ERR_MCP_TIMEOUT_DENIED'
  | 'ERR_INTERNAL';

export interface MyEnvError {
  code: MyEnvErrorCode;
  message: string;
  remediation_hint?: string;
  details?: Record<string, unknown>;
}

export type IpcResult<T> =
  | { ok: true; data: T }
  | { ok: false; error: MyEnvError };

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function isMyEnvError(value: unknown): value is MyEnvError {
  return (
    typeof value === 'object' &&
    value !== null &&
    'code' in value &&
    'message' in value &&
    typeof (value as MyEnvError).code === 'string' &&
    typeof (value as MyEnvError).message === 'string'
  );
}

export function normalizeMyEnvError(err: unknown): MyEnvError {
  if (isMyEnvError(err)) {
    return err;
  }

  if (err instanceof Error) {
    return {
      code: 'ERR_INTERNAL',
      message: err.message,
    };
  }

  return {
    code: 'ERR_INTERNAL',
    message: typeof err === 'string' ? err : 'Unexpected IPC failure.',
  };
}

export async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
  browserFallback?: () => T | Promise<T>,
): Promise<IpcResult<T>> {
  if (!isTauriRuntime()) {
    if (browserFallback) {
      try {
        const data = await browserFallback();
        return { ok: true, data };
      } catch (err) {
        return { ok: false, error: normalizeMyEnvError(err) };
      }
    }

    return {
      ok: false,
      error: {
        code: 'ERR_INTERNAL',
        message: `Command "${command}" requires the Tauri desktop runtime.`,
        remediation_hint: 'Launch MyEnv through the native desktop binary.',
      },
    };
  }

  try {
    const { invoke } = await import('@tauri-apps/api/core');
    const data = await invoke<T>(command, args);
    return { ok: true, data };
  } catch (err) {
    return { ok: false, error: normalizeMyEnvError(err) };
  }
}

export async function minimizeWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().minimize();
  } catch {
    // No-op if native window bridge is unavailable
  }
}

export async function toggleMaximizeWindow(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    const current = getCurrentWindow();
    const maximized = await current.isMaximized();
    if (maximized) {
      await current.unmaximize();
      return false;
    }
    await current.maximize();
    return true;
  } catch {
    return false;
  }
}

export async function closeWindowToTray(): Promise<void> {
  if (!isTauriRuntime()) return;
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().close();
  } catch {
    // No-op in preview
  }
}

export * from './phase1Ipc';
export * from './phase2Ipc';
export * from './phase3Ipc';
export * from './phase4Ipc';
