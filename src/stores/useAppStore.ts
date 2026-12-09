import { create } from 'zustand';
import { getLocaleDirection, type LocaleCode } from '@/lib/i18n';

export type ThemeMode = 'light' | 'dark';

export type MainDestinationRoute =
  | 'dashboard'
  | 'startup-groups'
  | 'sites'
  | 'services'
  | 'databases'
  | 'network'
  | 'environment'
  | 'debug'
  | 'cron'
  | 'ai-mcp';

export type AppRoute = MainDestinationRoute | 'settings';

export type ActiveDrawer = 'none' | 'terminal' | 'toolbox' | 'commandPalette';

export type HelperStatus = 'daemon_active' | 'uac_mode' | 'degraded';

export type ToastTone = 'success' | 'undo' | 'error';

export type ToolboxToolId =
  | 'playground'
  | 'json'
  | 'codec'
  | 'hash'
  | 'regex'
  | 'timestamp'
  | 'envDiff'
  | 'ports'
  | 'chmodCron'
  | 'qr';

export interface ToastItem {
  id: string;
  tone: ToastTone;
  title: string;
  description?: string;
  durationMs?: number;
  onUndo?: () => void;
}

export interface StackGroupSummary {
  id: string;
  name: string;
  runningCount: number;
  totalCount: number;
  helperStatus: HelperStatus;
  mcpPort: number;
}

export interface ToolboxState {
  activeTool: ToolboxToolId;
  searchQuery: string;
  inputs: Record<ToolboxToolId, string>;
}

export interface AppState {
  theme: ThemeMode;
  language: LocaleCode;
  sidebarCollapsed: boolean;
  activeRoute: AppRoute;
  activeGroup: StackGroupSummary;
  masterPowerOn: boolean;
  activeDrawer: ActiveDrawer;
  reduceMotion: boolean;
  siteCount: number;
  toolboxState: ToolboxState;
  terminalLines: string[];
  toasts: ToastItem[];

  setTheme: (theme: ThemeMode) => void;
  toggleTheme: () => void;
  setLanguage: (language: LocaleCode) => void;
  toggleLanguage: () => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  toggleSidebar: () => void;
  setActiveRoute: (route: AppRoute) => void;
  setMasterPowerOn: (enabled: boolean) => void;
  toggleMasterPower: () => void;
  stopAllServices: () => void;
  setActiveDrawer: (drawer: ActiveDrawer) => void;
  toggleDrawer: (drawer: Exclude<ActiveDrawer, 'none'>) => void;
  closeDrawer: () => void;
  setReduceMotion: (enabled: boolean) => void;
  setToolboxActiveTool: (tool: ToolboxToolId) => void;
  setToolboxSearchQuery: (query: string) => void;
  setToolboxInput: (tool: ToolboxToolId, value: string) => void;
  appendTerminalLine: (line: string) => void;
  clearTerminalLines: () => void;
  addToast: (toast: Omit<ToastItem, 'id'>) => string;
  dismissToast: (id: string) => void;
  triggerLatestUndo: () => boolean;
}

export function applyThemeToDocument(theme: ThemeMode): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.classList.toggle('dark', theme === 'dark');
  root.classList.toggle('light', theme === 'light');
  root.dataset.theme = theme;
}

export function applyLanguageToDocument(language: LocaleCode): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.lang = language;
  root.dir = getLocaleDirection(language);
}

export function applyReduceMotionToDocument(enabled: boolean): void {
  if (typeof document === 'undefined') return;
  if (enabled) {
    document.documentElement.dataset.reduceMotion = 'true';
  } else {
    delete document.documentElement.dataset.reduceMotion;
  }
}

const DEFAULT_TOOLBOX_INPUTS: Record<ToolboxToolId, string> = {
  playground: '<?php\necho "MyEnv PHP 8.4 ready\\n";',
  json: '{\n  "site": "shop.test",\n  "php": "8.4.5",\n  "https": true\n}',
  codec: 'https://shop.test/api/v1/health',
  hash: 'myenv-local-secret',
  regex: '^[a-z0-9-]+\\.test$',
  timestamp: '2026-12-09T06:00:00Z',
  envDiff: 'APP_ENV=local\nAPP_DEBUG=true\nDB_PORT=3306',
  ports: '80, 443, 3306, 3307, 5432, 6379, 7685',
  chmodCron: '*/5 * * * *',
  qr: 'https://shop.test',
};

const DEFAULT_TERMINAL_LINES = [
  'MyEnv Embedded ConPTY [Windows 11 x64 · single binary]',
  'PS C:\\Users\\dev\\Sites\\shop> php -v',
  'PHP 8.4.5 (cli) (NTS) · MyEnv shim active',
];

let toastCounter = 0;

export const INITIAL_GROUP: StackGroupSummary = {
  id: 'laravel-core',
  name: 'Laravel Core',
  runningCount: 6,
  totalCount: 6,
  helperStatus: 'daemon_active',
  mcpPort: 7685,
};

export const useAppStore = create<AppState>((set, get) => ({
  theme: 'light',
  language: 'en',
  sidebarCollapsed: false,
  activeRoute: 'dashboard',
  activeGroup: { ...INITIAL_GROUP },
  masterPowerOn: true,
  activeDrawer: 'none',
  reduceMotion: false,
  siteCount: 6,
  toolboxState: {
    activeTool: 'json',
    searchQuery: '',
    inputs: { ...DEFAULT_TOOLBOX_INPUTS },
  },
  terminalLines: [...DEFAULT_TERMINAL_LINES],
  toasts: [],

  setTheme: (theme) => {
    applyThemeToDocument(theme);
    set({ theme });
  },

  toggleTheme: () => {
    const next: ThemeMode = get().theme === 'light' ? 'dark' : 'light';
    applyThemeToDocument(next);
    set({ theme: next });
  },

  setLanguage: (language) => {
    applyLanguageToDocument(language);
    set({ language });
  },

  toggleLanguage: () => {
    const next: LocaleCode = get().language === 'en' ? 'id' : 'en';
    applyLanguageToDocument(next);
    set({ language: next });
  },

  setSidebarCollapsed: (collapsed) => set({ sidebarCollapsed: collapsed }),

  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),

  setActiveRoute: (route) => set({ activeRoute: route }),

  setMasterPowerOn: (enabled) =>
    set((state) => ({
      masterPowerOn: enabled,
      activeGroup: {
        ...state.activeGroup,
        runningCount: enabled ? state.activeGroup.totalCount : 0,
      },
    })),

  toggleMasterPower: () => {
    const prev = get().masterPowerOn;
    get().setMasterPowerOn(!prev);
  },

  stopAllServices: () => {
    const prevRunning = get().activeGroup.runningCount;
    const prevPower = get().masterPowerOn;
    set((state) => ({
      masterPowerOn: false,
      activeGroup: {
        ...state.activeGroup,
        runningCount: 0,
      },
    }));

    if (prevPower || prevRunning > 0) {
      const groupName = get().activeGroup.name;
      get().addToast({
        tone: 'undo',
        title: get().language === 'id' ? 'Stack aktif dihentikan' : 'Active stack stopped',
        description:
          get().language === 'id'
            ? `Semua layanan di ${groupName} dihentikan dengan aman. Tekan Ctrl+Z untuk membatalkan.`
            : `All services in ${groupName} were stopped cleanly. Press Ctrl+Z to undo.`,
        durationMs: 8000,
        onUndo: () => {
          set((state) => ({
            masterPowerOn: prevPower,
            activeGroup: {
              ...state.activeGroup,
              runningCount: prevRunning,
            },
          }));
        },
      });
    }
  },

  setActiveDrawer: (drawer) => set({ activeDrawer: drawer }),

  toggleDrawer: (drawer) =>
    set((state) => ({
      activeDrawer: state.activeDrawer === drawer ? 'none' : drawer,
    })),

  closeDrawer: () => set({ activeDrawer: 'none' }),

  setReduceMotion: (enabled) => {
    applyReduceMotionToDocument(enabled);
    set({ reduceMotion: enabled });
  },

  setToolboxActiveTool: (activeTool) =>
    set((state) => ({
      toolboxState: { ...state.toolboxState, activeTool },
    })),

  setToolboxSearchQuery: (searchQuery) =>
    set((state) => ({
      toolboxState: { ...state.toolboxState, searchQuery },
    })),

  setToolboxInput: (tool, value) =>
    set((state) => ({
      toolboxState: {
        ...state.toolboxState,
        inputs: {
          ...state.toolboxState.inputs,
          [tool]: value,
        },
      },
    })),

  appendTerminalLine: (line) =>
    set((state) => ({
      terminalLines: [...state.terminalLines, line],
    })),

  clearTerminalLines: () => set({ terminalLines: [] }),

  addToast: (toast) => {
    const id = `toast-${++toastCounter}`;
    const normalized: ToastItem = {
      ...toast,
      id,
      durationMs:
        toast.tone === 'undo'
          ? Math.max(toast.durationMs ?? 8000, 8000)
          : toast.tone === 'error'
            ? (toast.durationMs ?? 0)
            : (toast.durationMs ?? 5000),
    };
    set((state) => ({
      toasts: [...state.toasts.slice(-3), normalized],
    }));
    return id;
  },

  dismissToast: (id) =>
    set((state) => ({
      toasts: state.toasts.filter((item) => item.id !== id),
    })),

  triggerLatestUndo: () => {
    const toasts = get().toasts;
    for (let i = toasts.length - 1; i >= 0; i -= 1) {
      const candidate = toasts[i];
      if (candidate && candidate.tone === 'undo' && candidate.onUndo) {
        candidate.onUndo();
        get().dismissToast(candidate.id);
        return true;
      }
    }
    return false;
  },
}));
