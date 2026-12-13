import { useCallback, useEffect, useId, useMemo, useRef, useState, type FormEvent } from 'react';
import {
  ArrowLeft,
  ChevronRight,
  CloudDownload,
  CloudUpload,
  ExternalLink,
  Eye,
  EyeOff,
  GitBranch,
  Play,
  Plus,
  RefreshCw,
  RotateCw,
  Save,
  Share2,
  ShieldCheck,
  Square,
  Terminal,
  Trash2,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import { Tabs, type TabItem } from '@/components/ui/Tabs';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import { CodeMirrorConfigEditor } from '@/features/services/CodeMirrorConfigEditor';
import { validateConfigSyntax } from '@/lib/phase2Ipc';
import {
  MASKED_ENV_SENTINEL,
  gitCommit,
  gitPullPush,
  gitStageToggle,
  gitStatus,
  gitSwitchBranch,
  sitesControlProcess,
  sitesGetVhost,
  sitesListProcesses,
  sitesReadEnvMasked,
  sitesSaveEnvEntries,
  sitesSaveVhostTemplate,
  sitesSyncMyenvJson,
  sitesUpdate,
  sitesUpsertProcess,
  type GitStatusReport,
  type MyEnvProjectConfig,
  type SaveEnvEntryInput,
  type SiteEnvDocument,
  type SiteProcessKind,
  type SiteProcessRecord,
  type SiteProjectConfigSyncResult,
  type SiteRecord,
  type SiteVhostDocument,
  type VhostEngine,
  type VhostRewritePreset,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface SiteDetailPageProps {
  site: SiteRecord;
  onBack: () => void;
  onSiteUpdated: (site: SiteRecord) => void;
}

type DetailTabId = 'overview' | 'workers' | 'git' | 'env' | 'vhost';

interface EditableEnvRow {
  rowId: string;
  key: string;
  value: string;
  isSecret: boolean;
  isMasked: boolean;
  dirtyValue: boolean;
}

const PHP_VERSIONS = ['8.4.5', '8.3.16', '8.2.27'];
const NODE_VERSIONS = ['22.14.0', '20.18.3'];
const VHOST_ENGINES: VhostEngine[] = ['nginx', 'apache', 'caddy'];
const REWRITE_PRESETS: VhostRewritePreset[] = ['laravel', 'wordpress', 'spa', 'proxy', 'custom'];

function formatMb(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 MB';
  const mb = bytes / (1024 * 1024);
  return mb >= 100 ? `${Math.round(mb)} MB` : `${mb.toFixed(1)} MB`;
}

function frameworkToVendor(framework: string): VendorKey {
  const key = framework.toLowerCase();
  if (key === 'laravel') return 'laravel';
  if (key === 'wordpress') return 'wordpress';
  if (key === 'nextjs') return 'nextjs';
  if (key === 'vite') return 'vite';
  if (key === 'node') return 'nodejs';
  if (key === 'php') return 'php';
  return 'nginx';
}

export function SiteDetailPage({ site, onBack, onSiteUpdated }: SiteDetailPageProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const toggleDrawer = useAppStore((s) => s.toggleDrawer);
  const appendTerminalLine = useAppStore((s) => s.appendTerminalLine);
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);

  const phpSelectId = useId();
  const nodeSelectId = useId();
  const workerKindId = useId();
  const workerRestartId = useId();
  const vhostEngineId = useId();
  const vhostPresetId = useId();

  const [activeTab, setActiveTab] = useState<DetailTabId>('overview');
  const [isNarrow, setIsNarrow] = useState<boolean>(
    () => typeof window !== 'undefined' && window.innerWidth < 1080,
  );
  const [updatingSite, setUpdatingSite] = useState(false);

  // Workers state
  const [processes, setProcesses] = useState<SiteProcessRecord[]>([]);
  const [workerName, setWorkerName] = useState('');
  const [workerKind, setWorkerKind] = useState<SiteProcessKind>('queue_worker');
  const [workerExecutable, setWorkerExecutable] = useState(
    'C:\\MyEnv\\services\\php\\8.4.5\\php.exe',
  );
  const [workerArgsText, setWorkerArgsText] = useState('artisan queue:work --tries=3');
  const [workerRestartPolicy, setWorkerRestartPolicy] = useState<'never' | 'on_failure' | 'always'>(
    'on_failure',
  );
  const [workerAutoStart, setWorkerAutoStart] = useState(true);
  const [workerError, setWorkerError] = useState<string | null>(null);
  const [workerBusyId, setWorkerBusyId] = useState<string | null>(null);

  // Git state
  const [gitReport, setGitReport] = useState<GitStatusReport | null>(null);
  const [newBranchName, setNewBranchName] = useState('');
  const [commitMessage, setCommitMessage] = useState('');
  const [gitBusy, setGitBusy] = useState(false);

  // Env & myenv.json state
  const [envDoc, setEnvDoc] = useState<SiteEnvDocument | null>(null);
  const [envRows, setEnvRows] = useState<EditableEnvRow[]>([]);
  const [revealedKeys, setRevealedKeys] = useState<string[]>([]);
  const [savingEnv, setSavingEnv] = useState(false);
  const [projectConfig, setProjectConfig] = useState<SiteProjectConfigSyncResult | null>(null);
  const [teamPhpVersion, setTeamPhpVersion] = useState(site.phpVersion ?? '8.4.5');
  const [teamPhpExtensions, setTeamPhpExtensions] = useState('intl, pdo_mysql, redis');
  const [teamPhpMemory, setTeamPhpMemory] = useState('512M');
  const [teamNodeVersion, setTeamNodeVersion] = useState(site.nodeVersion ?? '22.14.0');
  const [teamServicesText, setTeamServicesText] = useState('nginx, mysql, redis');
  const [syncingMyenv, setSyncingMyenv] = useState(false);

  // VHost state
  const [vhostDoc, setVhostDoc] = useState<SiteVhostDocument | null>(null);
  const [vhostEngine, setVhostEngine] = useState<VhostEngine>('nginx');
  const [vhostPreset, setVhostPreset] = useState<VhostRewritePreset>('laravel');
  const [vhostIpv6, setVhostIpv6] = useState(false);
  const [vhostContent, setVhostContent] = useState('');
  const [savingVhost, setSavingVhost] = useState(false);
  const [vhostError, setVhostError] = useState<string | null>(null);
  const vhostReqSeqRef = useRef(0);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onResize = () => setIsNarrow(window.innerWidth < 1080);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const hydrateEnvRows = useCallback((doc: SiteEnvDocument) => {
    setEnvDoc(doc);
    setEnvRows(
      doc.entries.map((entry, idx) => ({
        rowId: `${entry.key}-${idx}`,
        key: entry.key,
        value: entry.displayValue,
        isSecret: entry.isSecret,
        isMasked: entry.isMasked,
        dirtyValue: false,
      })),
    );
  }, []);

  const loadAllSiteData = useCallback(async () => {
    const [procRes, gitRes, envRes, cfgRes, vhostRes] = await Promise.all([
      sitesListProcesses(site.id),
      gitStatus(site.id),
      sitesReadEnvMasked(site.id, []),
      sitesSyncMyenvJson(site.id, null),
      sitesGetVhost(site.id, null),
    ]);

    if (procRes.ok) setProcesses(procRes.data);
    if (gitRes.ok) setGitReport(gitRes.data);
    if (envRes.ok) {
      setRevealedKeys([]);
      hydrateEnvRows(envRes.data);
    }
    if (cfgRes.ok) {
      setProjectConfig(cfgRes.data);
      const tc = cfgRes.data.teamConfig;
      setTeamPhpVersion(tc.php?.version ?? site.phpVersion ?? '8.4.5');
      setTeamPhpExtensions((tc.php?.extensions ?? []).join(', '));
      setTeamPhpMemory(tc.php?.ini?.memory_limit ?? '512M');
      setTeamNodeVersion(tc.node?.version ?? site.nodeVersion ?? '22.14.0');
      setTeamServicesText(tc.services.join(', '));
    }
    if (vhostRes.ok) {
      setVhostDoc(vhostRes.data);
      setVhostEngine(vhostRes.data.engine);
      setVhostPreset(vhostRes.data.preset);
      setVhostIpv6(vhostRes.data.ipv6Enabled);
      setVhostContent(vhostRes.data.content);
    }
  }, [site.id, site.phpVersion, site.nodeVersion, hydrateEnvRows]);

  useEffect(() => {
    void loadAllSiteData();
  }, [loadAllSiteData]);

  const activeWorkerCount = useMemo(
    () => processes.filter((p) => p.status === 'running').length,
    [processes],
  );

  const devServerProcess = useMemo(
    () => processes.find((p) => p.kind === 'dev_server') ?? null,
    [processes],
  );

  const vhostDiagnostics = useMemo(() => {
    if (vhostEngine === 'nginx' || vhostEngine === 'caddy') {
      return validateConfigSyntax(vhostEngine, vhostContent);
    }
    return [];
  }, [vhostEngine, vhostContent]);

  const vhostSyntaxOk = vhostDiagnostics.length === 0 && vhostContent.trim().length > 0;

  const handlePatchSite = async (patch: Partial<SiteRecord>) => {
    setUpdatingSite(true);
    const res = await sitesUpdate({
      id: site.id,
      phpVersion: patch.phpVersion !== undefined ? patch.phpVersion : undefined,
      nodeVersion: patch.nodeVersion !== undefined ? patch.nodeVersion : undefined,
      enabled: patch.enabled !== undefined ? patch.enabled : undefined,
      sslEnabled: patch.sslEnabled !== undefined ? patch.sslEnabled : undefined,
    });
    setUpdatingSite(false);
    if (res.ok) {
      onSiteUpdated(res.data.site);
      addToast({
        tone: 'success',
        title: t('sites.detailView.overview.savedToastTitle'),
        description: t('sites.detailView.overview.savedToastDesc', {
          domain: res.data.site.domain,
        }),
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  const handleOpenTerminal = () => {
    appendTerminalLine(`PS ${site.rootPath}> `);
    toggleDrawer('terminal');
  };

  const handleShareOnline = () => {
    if (envDoc?.appDebugEnabled) {
      addToast({
        tone: 'error',
        title: t('sites.detailView.shareToastTitle'),
        description: t('sites.detailView.shareDebugWarning', { domain: site.domain }),
      });
    } else {
      addToast({
        tone: 'success',
        title: t('sites.detailView.shareToastTitle'),
        description: t('sites.detailView.shareToastDesc', { domain: site.domain }),
      });
    }
    setActiveRoute('network');
  };

  const handleAddWorker = async (event: FormEvent) => {
    event.preventDefault();
    setWorkerError(null);
    const args = workerArgsText
      .trim()
      .split(/\s+/)
      .filter((token) => token.length > 0);
    const res = await sitesUpsertProcess({
      siteId: site.id,
      kind: workerKind,
      name: workerName.trim() || `${workerKind} worker`,
      executable: workerExecutable.trim(),
      args,
      autoStart: workerAutoStart,
      restartPolicy: workerRestartPolicy,
    });
    if (!res.ok) {
      setWorkerError(`${res.error.code}: ${res.error.message}`);
      return;
    }
    setProcesses((prev) => [...prev, res.data]);
    setWorkerName('');
    addToast({
      tone: 'success',
      title: t('sites.detailView.workers.addedToastTitle'),
      description: res.data.name,
    });
  };

  const handleControlWorker = async (
    proc: SiteProcessRecord,
    action: 'start' | 'stop' | 'restart' | 'delete',
  ) => {
    setWorkerBusyId(proc.id);
    const res = await sitesControlProcess(site.id, proc.id, action);
    setWorkerBusyId(null);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    if (action === 'delete') {
      setProcesses((prev) => prev.filter((p) => p.id !== proc.id));
    } else {
      setProcesses((prev) => prev.map((p) => (p.id === proc.id ? res.data : p)));
    }
    addToast({
      tone: 'success',
      title: t('sites.detailView.workers.stateToastTitle'),
      description: `${proc.name} (${action})`,
    });
  };

  const handleToggleReveal = async (key: string) => {
    const isCurrentlyRevealed = revealedKeys.includes(key);
    const nextRevealKeys = isCurrentlyRevealed
      ? revealedKeys.filter((k) => k !== key)
      : [...revealedKeys, key];

    const res = await sitesReadEnvMasked(site.id, nextRevealKeys);
    if (res.ok) {
      setRevealedKeys(nextRevealKeys);
      setEnvDoc(res.data);
      const updatedMap = new Map(res.data.entries.map((e) => [e.key, e]));
      setEnvRows((prev) =>
        prev.map((row) => {
          const fresh = updatedMap.get(row.key);
          if (!fresh || row.dirtyValue) return row;
          return {
            ...row,
            value: fresh.displayValue,
            isSecret: fresh.isSecret,
            isMasked: fresh.isMasked,
          };
        }),
      );
    }
  };

  const handleSaveEnv = async () => {
    setSavingEnv(true);
    const activeRows = envRows
      .map((r) => ({ ...r, key: r.key.trim() }))
      .filter((r) => r.key.length > 0);
    const activeKeys = new Set(activeRows.map((r) => r.key));

    const payload: SaveEnvEntryInput[] = activeRows.map((r) => {
      const keepExistingIfMasked = r.isMasked && r.value === MASKED_ENV_SENTINEL;
      return {
        key: r.key,
        value: keepExistingIfMasked ? MASKED_ENV_SENTINEL : r.value,
        keepExistingIfMasked,
        deleted: false,
      };
    });

    const seenDeleted = new Set<string>();
    for (const orig of envDoc?.entries ?? []) {
      const origKey = orig.key.trim();
      if (origKey && !activeKeys.has(origKey) && !seenDeleted.has(origKey)) {
        seenDeleted.add(origKey);
        payload.push({
          key: origKey,
          value: '',
          keepExistingIfMasked: false,
          deleted: true,
        });
      }
    }

    const res = await sitesSaveEnvEntries(site.id, payload);
    setSavingEnv(false);
    if (res.ok) {
      setRevealedKeys([]);
      hydrateEnvRows(res.data);
      addToast({
        tone: 'success',
        title: t('sites.detailView.env.savedToastTitle'),
        description: t('sites.detailView.env.savedToastDesc', { path: res.data.envPath }),
      });
    } else {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
    }
  };

  const handleSyncMyenvJson = async (event: FormEvent) => {
    event.preventDefault();
    setSyncingMyenv(true);
    const nextConfig: MyEnvProjectConfig = {
      schemaVersion: 1,
      php: teamPhpVersion.trim()
        ? {
            version: teamPhpVersion.trim(),
            extensions: teamPhpExtensions
              .split(',')
              .map((s) => s.trim())
              .filter(Boolean),
            ini: {
              ...(projectConfig?.teamConfig.php?.ini ?? {}),
              memory_limit: teamPhpMemory.trim() || '512M',
            },
          }
        : null,
      node: teamNodeVersion.trim()
        ? {
            version: teamNodeVersion.trim(),
            packageManager: projectConfig?.teamConfig.node?.packageManager ?? 'bun',
          }
        : null,
      services: teamServicesText
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean),
      scripts: projectConfig?.teamConfig.scripts ?? { dev: 'vite' },
    };
    const res = await sitesSyncMyenvJson(site.id, nextConfig);
    setSyncingMyenv(false);
    if (res.ok) {
      setProjectConfig(res.data);
      addToast({
        tone: 'success',
        title: t('sites.detailView.env.syncedToastTitle'),
        description: t('sites.detailView.env.syncedToastDesc'),
      });
    } else {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
    }
  };

  const loadVhostVariant = useCallback(
    async (nextEngine: VhostEngine, nextPreset: VhostRewritePreset, nextIpv6: boolean) => {
      const seq = ++vhostReqSeqRef.current;
      setVhostError(null);
      const res = await sitesGetVhost(site.id, nextEngine, nextPreset, nextIpv6);
      if (seq !== vhostReqSeqRef.current) {
        return;
      }
      if (res.ok) {
        setVhostDoc(res.data);
        setVhostEngine(res.data.engine);
        setVhostPreset(res.data.preset);
        setVhostIpv6(res.data.ipv6Enabled);
        setVhostContent(res.data.content);
      } else {
        setVhostError(`${res.error.code}: ${res.error.message}`);
      }
    },
    [site.id],
  );

  const handleChangeVhostEngine = async (nextEngine: VhostEngine) => {
    setVhostEngine(nextEngine);
    await loadVhostVariant(nextEngine, vhostPreset, vhostIpv6);
  };

  const handleChangeVhostPreset = async (nextPreset: VhostRewritePreset) => {
    setVhostPreset(nextPreset);
    if (nextPreset !== 'custom') {
      await loadVhostVariant(vhostEngine, nextPreset, vhostIpv6);
    }
  };

  const handleToggleVhostIpv6 = async (nextIpv6: boolean) => {
    setVhostIpv6(nextIpv6);
    if (vhostPreset !== 'custom') {
      await loadVhostVariant(vhostEngine, vhostPreset, nextIpv6);
    }
  };

  const handleSaveVhost = async () => {
    setSavingVhost(true);
    setVhostError(null);
    const res = await sitesSaveVhostTemplate(
      site.id,
      vhostEngine,
      vhostContent,
      vhostPreset,
      vhostIpv6,
    );
    setSavingVhost(false);
    if (!res.ok) {
      setVhostError(`${res.error.code}: ${res.error.message}`);
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setVhostDoc(res.data);
    addToast({
      tone: 'success',
      title: t('sites.detailView.vhost.savedToastTitle'),
      description: t('sites.detailView.vhost.savedToastDesc', {
        engine: res.data.engine,
        domain: site.domain,
      }),
    });
  };

  const tabItems: TabItem[] = [
    { id: 'overview', label: t('sites.detailView.tabOverview') },
    {
      id: 'workers',
      label: t('sites.detailView.tabWorkers'),
      badge: <MonoChip>{activeWorkerCount}</MonoChip>,
    },
    {
      id: 'git',
      label: t('sites.detailView.tabGit'),
      badge:
        gitReport && !gitReport.clean ? <MonoChip>{gitReport.files.length}</MonoChip> : undefined,
    },
    { id: 'env', label: t('sites.detailView.tabEnv') },
    { id: 'vhost', label: t('sites.detailView.tabVhost') },
  ];

  const runtimeSummary =
    [
      site.phpVersion ? `PHP ${site.phpVersion}` : null,
      site.nodeVersion ? `Node ${site.nodeVersion}` : null,
    ]
      .filter(Boolean)
      .join(' · ') || site.siteType;

  return (
    <div
      data-testid="site-detail-page"
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
    >
      {/* Header Bar with SVG Breadcrumb (NEVER ASCII <- or >) */}
      <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex min-w-0 flex-wrap items-center gap-2.5">
            <nav aria-label="Site breadcrumb" className="flex items-center gap-1.5">
              <button
                type="button"
                data-testid="site-detail-back-btn"
                onClick={onBack}
                className="inline-flex items-center gap-1 rounded-[var(--radius-chip)] px-1.5 py-1 text-xs font-medium text-muted hover:bg-hover hover:text-primary cursor-pointer"
              >
                <ArrowLeft
                  className="rtl-mirror h-4 w-4 rtl:rotate-180"
                  strokeWidth={1.5}
                  aria-hidden="true"
                />
                <span>{t('sites.detailView.backToSites')}</span>
              </button>
              <ChevronRight
                className="rtl-mirror h-3.5 w-3.5 text-muted rtl:rotate-180"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <VendorTile vendor={frameworkToVendor(site.framework)} size={24} />
              <h2 className="truncate text-[15px] leading-[22px] font-semibold text-primary">
                <bdi dir="ltr">{site.domain}</bdi>
              </h2>
            </nav>

            <Switch
              checked={site.enabled}
              disabled={updatingSite}
              onCheckedChange={(next) => {
                void handlePatchSite({ enabled: next });
              }}
              label={t('sites.detailView.enabledToggle')}
              data-testid="site-detail-enabled-switch"
            />

            <Badge tone="info" dot={false}>
              {site.framework}
            </Badge>

            {site.gitBranch ? (
              <MonoChip>
                <span className="inline-flex items-center gap-1">
                  <GitBranch className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                  <span>{site.gitBranch}</span>
                </span>
              </MonoChip>
            ) : null}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                const url = `${site.sslEnabled ? 'https' : 'http'}://${site.domain}`;
                window.open(url, '_blank', 'noopener,noreferrer');
              }}
            >
              <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('sites.openSite')}</span>
            </Button>

            <Button variant="outline" size="sm" onClick={handleOpenTerminal}>
              <Terminal className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('sites.terminal')}</span>
            </Button>

            <Button variant="primary" size="sm" onClick={handleShareOnline}>
              <Share2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('sites.detailView.shareOnline')}</span>
            </Button>
          </div>
        </div>
      </section>

      {/* Narrow (< 1080px, Screen 47): At a glance folds into compact 4-chip horizontal bar */}
      {isNarrow ? (
        <section
          data-testid="site-glance-strip"
          aria-label={t('sites.detailView.atAGlance')}
          className="grid grid-cols-2 gap-2 sm:grid-cols-4"
        >
          <div className="flex items-center justify-between gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2 text-xs">
            <span className="text-muted">{t('sites.detailView.glanceSsl')}</span>
            <Badge tone={site.sslEnabled ? 'running' : 'neutral'} dot={false}>
              {site.sslEnabled ? t('sites.httpsEnabled') : t('sites.httpOnly')}
            </Badge>
          </div>
          <div className="flex items-center justify-between gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2 text-xs">
            <span className="text-muted">{t('sites.detailView.glanceWorkers')}</span>
            <MonoChip emphasis="primary">{activeWorkerCount}</MonoChip>
          </div>
          <div className="flex items-center justify-between gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2 text-xs">
            <span className="text-muted">{t('sites.detailView.glanceRuntime')}</span>
            <MonoChip>{runtimeSummary}</MonoChip>
          </div>
          <div className="flex items-center justify-between gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2 text-xs">
            <span className="text-muted">{t('sites.detailView.glanceHealth')}</span>
            <Badge tone={site.enabled ? 'running' : 'neutral'}>
              {site.enabled
                ? t('sites.detailView.glanceHealthy')
                : t('sites.detailView.glanceDisabled')}
            </Badge>
          </div>
        </section>
      ) : null}

      {/* Main Content + Desktop Right At a Glance Panel */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        <div
          className={[
            'flex flex-col gap-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]',
            isNarrow ? 'lg:col-span-12' : 'lg:col-span-9',
          ].join(' ')}
        >
          <Tabs
            items={tabItems}
            value={activeTab}
            onValueChange={(id) => setActiveTab(id as DetailTabId)}
            ariaLabel={t('sites.detailView.tabsLabel')}
            idPrefix="site-detail-tab"
          />

          {/* TAB 1: OVERVIEW (10) */}
          {activeTab === 'overview' ? (
            <div className="space-y-4" data-testid="site-tab-overview">
              <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-4 space-y-3">
                <h3 className="text-[14px] font-semibold text-primary">
                  {t('sites.detailView.overview.runtimeTitle')}
                </h3>
                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                  <div className="flex flex-col">
                    <label htmlFor={phpSelectId} className="mb-1.5 text-xs font-medium text-muted">
                      {t('sites.detailView.overview.phpSwitcher')}
                    </label>
                    <select
                      id={phpSelectId}
                      value={site.phpVersion ?? ''}
                      disabled={updatingSite}
                      onChange={(e) => {
                        void handlePatchSite({ phpVersion: e.target.value || null });
                      }}
                      className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary"
                    >
                      <option value="">None</option>
                      {PHP_VERSIONS.map((v) => (
                        <option key={v} value={v}>
                          PHP {v}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="flex flex-col">
                    <label htmlFor={nodeSelectId} className="mb-1.5 text-xs font-medium text-muted">
                      {t('sites.detailView.overview.nodeSwitcher')}
                    </label>
                    <select
                      id={nodeSelectId}
                      value={site.nodeVersion ?? ''}
                      disabled={updatingSite}
                      onChange={(e) => {
                        void handlePatchSite({ nodeVersion: e.target.value || null });
                      }}
                      className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary"
                    >
                      <option value="">None</option>
                      {NODE_VERSIONS.map((v) => (
                        <option key={v} value={v}>
                          Node {v}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                <div className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2.5">
                  <div>
                    <p className="text-[13px] font-semibold text-primary">
                      {t('sites.detailView.overview.runDevToggle')}
                    </p>
                    <p className="text-xs text-muted">
                      {t('sites.detailView.overview.runDevDesc')}
                    </p>
                  </div>
                  <Switch
                    accent="brand"
                    checked={devServerProcess?.status === 'running'}
                    onCheckedChange={(next) => {
                      if (devServerProcess) {
                        void handleControlWorker(devServerProcess, next ? 'start' : 'stop');
                      } else {
                        setActiveTab('workers');
                      }
                    }}
                    label={t('sites.detailView.overview.runDevToggle')}
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
                <div className="rounded-[var(--radius-control)] border border-border-subtle bg-surface p-4 space-y-2.5">
                  <h3 className="text-[14px] font-semibold text-primary">
                    {t('sites.detailView.overview.pathsTitle')}
                  </h3>
                  <dl className="space-y-2 text-xs">
                    <div>
                      <dt className="text-muted">{t('sites.detailView.overview.httpsUrl')}</dt>
                      <dd className="font-mono-ops mt-0.5 text-brand-text">
                        <bdi dir="ltr">
                          {site.sslEnabled ? 'https://' : 'http://'}
                          {site.domain}
                        </bdi>
                      </dd>
                    </div>
                    <div>
                      <dt className="text-muted">{t('sites.detailView.overview.rootPath')}</dt>
                      <dd className="font-mono-ops mt-0.5 break-all text-primary">
                        <bdi dir="ltr">{site.rootPath}</bdi>
                      </dd>
                    </div>
                    <div>
                      <dt className="text-muted">{t('sites.detailView.overview.docRoot')}</dt>
                      <dd className="font-mono-ops mt-0.5 break-all text-primary">
                        <bdi dir="ltr">{site.docRoot}</bdi>
                      </dd>
                    </div>
                  </dl>
                </div>

                <div className="rounded-[var(--radius-control)] border border-border-subtle bg-surface p-4 space-y-2.5">
                  <div className="flex items-center justify-between gap-2">
                    <h3 className="text-[14px] font-semibold text-primary">
                      {t('sites.detailView.overview.envSummaryTitle')}
                    </h3>
                    <Badge tone={envDoc?.appDebugEnabled ? 'warning' : 'running'}>
                      {envDoc?.appDebugEnabled
                        ? t('sites.detailView.overview.appDebugOn')
                        : t('sites.detailView.overview.appDebugOff')}
                    </Badge>
                  </div>
                  <p className="text-xs text-muted">
                    {t('sites.detailView.overview.envKeyCount', {
                      count: envDoc?.entries.length ?? 0,
                    })}
                  </p>
                  {envDoc ? (
                    <p className="font-mono-ops break-all text-xs text-muted">
                      <bdi dir="ltr">{envDoc.envPath}</bdi>
                    </p>
                  ) : null}
                </div>
              </div>
            </div>
          ) : null}

          {/* TAB 2: WORKERS & PROCESSES (10B) */}
          {activeTab === 'workers' ? (
            <div className="space-y-4" data-testid="site-tab-workers">
              <div>
                <h3 className="text-[14px] font-semibold text-primary">
                  {t('sites.detailView.workers.title')}
                </h3>
                <p className="text-xs text-muted">{t('sites.detailView.workers.subtitle')}</p>
              </div>

              {processes.length === 0 ? (
                <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-4 text-xs text-muted">
                  <p className="font-semibold text-primary">
                    {t('sites.detailView.workers.emptyTitle')}
                  </p>
                  <p className="mt-1">{t('sites.detailView.workers.emptyDesc')}</p>
                </div>
              ) : (
                <div className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
                  {processes.map((proc) => (
                    <div
                      key={proc.id}
                      data-testid={`site-worker-row-${proc.id}`}
                      className="flex flex-wrap items-center justify-between gap-3 p-3"
                    >
                      <div className="min-w-0 flex-1 space-y-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-[13px] font-semibold text-primary">
                            {proc.name}
                          </span>
                          <Badge tone={proc.status === 'running' ? 'running' : 'neutral'}>
                            {proc.status}
                          </Badge>
                          <MonoChip>{proc.kind}</MonoChip>
                          {proc.pid ? <MonoChip>PID {proc.pid}</MonoChip> : null}
                        </div>
                        <p className="font-mono-ops truncate text-xs text-muted">
                          <bdi dir="ltr">
                            {proc.executable} {proc.args.join(' ')}
                          </bdi>
                        </p>
                        <p className="font-mono-ops text-xs text-muted">
                          <bdi dir="ltr">
                            {formatMb(proc.memoryBytes)} · {proc.cpuPercent.toFixed(1)}% CPU ·{' '}
                            {proc.restartPolicy}
                          </bdi>
                        </p>
                      </div>

                      <div className="flex items-center gap-1.5">
                        {proc.status === 'running' ? (
                          <>
                            <Button
                              variant="outline"
                              size="sm"
                              disabled={workerBusyId === proc.id}
                              onClick={() => {
                                void handleControlWorker(proc, 'restart');
                              }}
                            >
                              <RotateCw
                                className="h-3.5 w-3.5"
                                strokeWidth={1.5}
                                aria-hidden="true"
                              />
                              <span>{t('sites.detailView.workers.restart')}</span>
                            </Button>
                            <Button
                              variant="destructive"
                              size="sm"
                              disabled={workerBusyId === proc.id}
                              onClick={() => {
                                void handleControlWorker(proc, 'stop');
                              }}
                            >
                              <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                              <span>{t('sites.detailView.workers.stop')}</span>
                            </Button>
                          </>
                        ) : (
                          <Button
                            variant="primary"
                            size="sm"
                            disabled={workerBusyId === proc.id}
                            onClick={() => {
                              void handleControlWorker(proc, 'start');
                            }}
                          >
                            <Play className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                            <span>{t('sites.detailView.workers.start')}</span>
                          </Button>
                        )}
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={`${t('sites.detailView.workers.remove')} ${proc.name}`}
                          disabled={workerBusyId === proc.id}
                          onClick={() => {
                            void handleControlWorker(proc, 'delete');
                          }}
                        >
                          <Trash2
                            className="h-3.5 w-3.5 text-error-text"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                        </Button>
                      </div>
                    </div>
                  ))}
                </div>
              )}

              {/* Add Non-Shell Worker Form */}
              <form
                onSubmit={(e) => void handleAddWorker(e)}
                className="space-y-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-4"
              >
                <h4 className="text-[13px] font-semibold text-primary">
                  {t('sites.detailView.workers.addTitle')}
                </h4>
                {workerError ? <AlertBanner tone="error" description={workerError} /> : null}

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <Input
                    label={t('sites.detailView.workers.nameLabel')}
                    value={workerName}
                    onChange={(e) => setWorkerName(e.target.value)}
                    placeholder={t('sites.detailView.workers.namePlaceholder')}
                  />
                  <div className="flex flex-col">
                    <label htmlFor={workerKindId} className="mb-2 text-xs font-medium text-primary">
                      {t('sites.detailView.workers.kindLabel')}
                    </label>
                    <select
                      id={workerKindId}
                      value={workerKind}
                      onChange={(e) => setWorkerKind(e.target.value as SiteProcessKind)}
                      className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary"
                    >
                      <option value="queue_worker">
                        {t('sites.detailView.workers.kindQueue')}
                      </option>
                      <option value="reverb">{t('sites.detailView.workers.kindReverb')}</option>
                      <option value="dev_server">{t('sites.detailView.workers.kindDev')}</option>
                      <option value="custom_script">
                        {t('sites.detailView.workers.kindCustom')}
                      </option>
                    </select>
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <Input
                    label={t('sites.detailView.workers.executableLabel')}
                    value={workerExecutable}
                    onChange={(e) => setWorkerExecutable(e.target.value)}
                    placeholder={t('sites.detailView.workers.executablePlaceholder')}
                    spellCheck={false}
                    autoCorrect="off"
                    autoCapitalize="none"
                  />
                  <Input
                    label={t('sites.detailView.workers.argsLabel')}
                    value={workerArgsText}
                    onChange={(e) => setWorkerArgsText(e.target.value)}
                    placeholder={t('sites.detailView.workers.argsPlaceholder')}
                    spellCheck={false}
                    autoCorrect="off"
                    autoCapitalize="none"
                  />
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="flex flex-wrap items-center gap-4">
                    <div className="flex items-center gap-2">
                      <label htmlFor={workerRestartId} className="text-xs font-medium text-muted">
                        {t('sites.detailView.workers.restartPolicyLabel')}
                      </label>
                      <select
                        id={workerRestartId}
                        value={workerRestartPolicy}
                        onChange={(e) =>
                          setWorkerRestartPolicy(
                            e.target.value as 'never' | 'on_failure' | 'always',
                          )
                        }
                        className="h-7 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2 text-xs text-primary"
                      >
                        <option value="on_failure">on_failure</option>
                        <option value="always">always</option>
                        <option value="never">never</option>
                      </select>
                    </div>

                    <div className="flex items-center gap-2">
                      <Switch
                        accent="brand"
                        checked={workerAutoStart}
                        onCheckedChange={setWorkerAutoStart}
                        label={t('sites.detailView.workers.autoStartLabel')}
                      />
                      <span className="text-xs text-primary">
                        {t('sites.detailView.workers.autoStartLabel')}
                      </span>
                    </div>
                  </div>

                  <Button type="submit" variant="primary" size="sm">
                    <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('sites.detailView.workers.addBtn')}</span>
                  </Button>
                </div>
              </form>
            </div>
          ) : null}

          {/* TAB 3: GIT (10B) */}
          {activeTab === 'git' ? (
            <div className="space-y-4" data-testid="site-tab-git">
              {gitReport ? (
                <>
                  <div className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3">
                    <div className="flex flex-wrap items-center gap-2">
                      <MonoChip emphasis="primary">
                        <span className="inline-flex items-center gap-1">
                          <GitBranch className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                          <span>{gitReport.branch}</span>
                        </span>
                      </MonoChip>
                      <MonoChip>
                        {t('sites.detailView.git.aheadBehind', {
                          ahead: gitReport.ahead,
                          behind: gitReport.behind,
                        })}
                      </MonoChip>
                      {gitReport.lastCommitSummary ? (
                        <span className="text-xs text-muted">
                          {t('sites.detailView.git.lastCommit')}: {gitReport.lastCommitSummary}
                        </span>
                      ) : null}
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      {(['fetch', 'pull', 'push'] as const).map((action) => (
                        <Button
                          key={action}
                          variant="outline"
                          size="sm"
                          disabled={gitBusy}
                          onClick={async () => {
                            setGitBusy(true);
                            const res = await gitPullPush(site.id, action);
                            setGitBusy(false);
                            if (res.ok) {
                              setGitReport(res.data);
                              addToast({
                                tone: 'success',
                                title: t('sites.detailView.git.syncSuccessTitle'),
                                description: `git ${action} (${res.data.branch})`,
                              });
                            } else {
                              addToast({
                                tone: 'error',
                                title: res.error.code,
                                description: res.error.message,
                              });
                            }
                          }}
                        >
                          {action === 'fetch' ? (
                            <RefreshCw
                              className="h-3.5 w-3.5"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                          ) : action === 'pull' ? (
                            <CloudDownload
                              className="h-3.5 w-3.5"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                          ) : (
                            <CloudUpload
                              className="h-3.5 w-3.5"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                          )}
                          <span>{t(`sites.detailView.git.${action}`)}</span>
                        </Button>
                      ))}
                    </div>
                  </div>

                  {/* Branch Switcher & Creator */}
                  <div className="flex flex-wrap items-end gap-2">
                    <div className="flex flex-col">
                      <label className="mb-1.5 text-xs font-medium text-muted">
                        {t('sites.detailView.git.branchLabel')}
                      </label>
                      <select
                        aria-label={t('sites.detailView.git.branchLabel')}
                        value={gitReport.branch}
                        disabled={gitBusy}
                        onChange={async (e) => {
                          setGitBusy(true);
                          const res = await gitSwitchBranch(site.id, e.target.value, false);
                          setGitBusy(false);
                          if (res.ok) setGitReport(res.data);
                        }}
                        className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-xs text-primary"
                      >
                        {gitReport.branches.map((br) => (
                          <option key={br} value={br}>
                            {br}
                          </option>
                        ))}
                      </select>
                    </div>

                    <div className="flex flex-1 items-end gap-2 min-w-[220px]">
                      <Input
                        value={newBranchName}
                        onChange={(e) => setNewBranchName(e.target.value)}
                        placeholder={t('sites.detailView.git.newBranchPlaceholder')}
                        aria-label={t('sites.detailView.git.createBranch')}
                        wrapperClassName="flex-1"
                        spellCheck={false}
                        autoCorrect="off"
                        autoCapitalize="none"
                      />
                      <Button
                        variant="outline"
                        size="md"
                        disabled={gitBusy || !newBranchName.trim()}
                        onClick={async () => {
                          setGitBusy(true);
                          const res = await gitSwitchBranch(site.id, newBranchName.trim(), true);
                          setGitBusy(false);
                          if (res.ok) {
                            setGitReport(res.data);
                            setNewBranchName('');
                          } else {
                            addToast({
                              tone: 'error',
                              title: res.error.code,
                              description: res.error.message,
                            });
                          }
                        }}
                      >
                        {t('sites.detailView.git.createBranch')}
                      </Button>
                    </div>
                  </div>

                  {/* Changed Files */}
                  <div className="space-y-2">
                    <h3 className="text-[13px] font-semibold text-primary">
                      {t('sites.detailView.git.changedFiles', {
                        count: gitReport.files.length,
                      })}
                    </h3>
                    {gitReport.files.length === 0 ? (
                      <p className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs text-muted">
                        {t('sites.detailView.git.cleanTree')}
                      </p>
                    ) : (
                      <ul className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
                        {gitReport.files.map((file) => (
                          <li
                            key={file.path}
                            className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-xs"
                          >
                            <div className="flex min-w-0 items-center gap-2">
                              <Badge tone={file.staged ? 'running' : 'warning'} dot={false}>
                                {file.staged
                                  ? t('sites.detailView.git.stagedBadge')
                                  : t('sites.detailView.git.unstagedBadge')}
                              </Badge>
                              <span className="font-mono-ops truncate text-primary">
                                <bdi dir="ltr">{file.path}</bdi>
                              </span>
                            </div>
                            <Button
                              variant="outline"
                              size="sm"
                              disabled={gitBusy}
                              onClick={async () => {
                                setGitBusy(true);
                                const res = await gitStageToggle(site.id, file.path, !file.staged);
                                setGitBusy(false);
                                if (res.ok) setGitReport(res.data);
                              }}
                            >
                              {file.staged
                                ? t('sites.detailView.git.unstage')
                                : t('sites.detailView.git.stage')}
                            </Button>
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>

                  {/* Commit Form */}
                  <form
                    onSubmit={async (e) => {
                      e.preventDefault();
                      if (!commitMessage.trim()) return;
                      setGitBusy(true);
                      const res = await gitCommit(site.id, commitMessage.trim());
                      setGitBusy(false);
                      if (res.ok) {
                        setGitReport(res.data);
                        setCommitMessage('');
                        addToast({
                          tone: 'success',
                          title: t('sites.detailView.git.commitSuccessTitle'),
                          description: res.data.lastCommitSummary ?? undefined,
                        });
                      } else {
                        addToast({
                          tone: 'error',
                          title: res.error.code,
                          description: res.error.message,
                        });
                      }
                    }}
                    className="flex flex-wrap items-end gap-2"
                  >
                    <Input
                      label={t('sites.detailView.git.commitLabel')}
                      value={commitMessage}
                      onChange={(e) => setCommitMessage(e.target.value)}
                      placeholder={t('sites.detailView.git.commitPlaceholder')}
                      wrapperClassName="flex-1 min-w-[240px]"
                    />
                    <Button
                      type="submit"
                      variant="primary"
                      size="md"
                      disabled={gitBusy || !commitMessage.trim()}
                    >
                      {t('sites.detailView.git.commitBtn')}
                    </Button>
                  </form>
                </>
              ) : null}
            </div>
          ) : null}

          {/* TAB 4: ENV & PROJECT CONFIG (10B) */}
          {activeTab === 'env' ? (
            <div className="space-y-6" data-testid="site-tab-env">
              {/* Structured Masked .env Editor */}
              <div className="space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="text-[14px] font-semibold text-primary">
                      {t('sites.detailView.env.title')}
                    </h3>
                    <p className="text-xs text-muted">{t('sites.detailView.env.subtitle')}</p>
                  </div>
                  <div className="flex items-center gap-2">
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() =>
                        setEnvRows((prev) => [
                          ...prev,
                          {
                            rowId: `new-${Date.now().toString(36)}`,
                            key: '',
                            value: '',
                            isSecret: false,
                            isMasked: false,
                            dirtyValue: true,
                          },
                        ])
                      }
                    >
                      <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      <span>{t('sites.detailView.env.addKey')}</span>
                    </Button>
                    <Button
                      variant="primary"
                      size="sm"
                      disabled={savingEnv}
                      data-testid="save-env-btn"
                      onClick={() => {
                        void handleSaveEnv();
                      }}
                    >
                      <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      <span>
                        {savingEnv
                          ? t('sites.detailView.env.savingEnv')
                          : t('sites.detailView.env.saveEnv')}
                      </span>
                    </Button>
                  </div>
                </div>

                <div className="divide-y divide-border-subtle rounded-[var(--radius-control)] border border-border-subtle">
                  {envRows.map((row) => (
                    <div
                      key={row.rowId}
                      data-testid={`env-row-${row.key || row.rowId}`}
                      className="grid grid-cols-1 items-center gap-2 p-2.5 sm:grid-cols-[minmax(160px,1fr)_minmax(200px,1.5fr)_auto]"
                    >
                      <div className="flex items-center gap-1.5">
                        <input
                          type="text"
                          value={row.key}
                          aria-label={t('sites.detailView.env.keyPlaceholder')}
                          placeholder={t('sites.detailView.env.keyPlaceholder')}
                          spellCheck={false}
                          autoCorrect="off"
                          autoCapitalize="none"
                          onChange={(e) => {
                            const nextKey = e.target.value;
                            setEnvRows((prev) =>
                              prev.map((item) =>
                                item.rowId === row.rowId ? { ...item, key: nextKey } : item,
                              ),
                            );
                          }}
                          className="font-mono-ops h-8 w-full rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary"
                        />
                        {row.isSecret ? (
                          <Badge tone="warning" dot={false}>
                            {t('sites.detailView.env.secretBadge')}
                          </Badge>
                        ) : null}
                      </div>

                      <input
                        type="text"
                        value={row.value}
                        readOnly={row.isMasked}
                        aria-label={`${row.key || 'Variable'} value`}
                        placeholder={t('sites.detailView.env.valuePlaceholder')}
                        spellCheck={false}
                        autoCorrect="off"
                        autoCapitalize="none"
                        onChange={(e) => {
                          const nextVal = e.target.value;
                          setEnvRows((prev) =>
                            prev.map((item) =>
                              item.rowId === row.rowId
                                ? { ...item, value: nextVal, isMasked: false, dirtyValue: true }
                                : item,
                            ),
                          );
                        }}
                        className={[
                          'font-mono-ops h-8 w-full rounded-[var(--radius-control)] border px-2.5 text-xs',
                          row.isMasked
                            ? 'border-border-subtle bg-subtle text-muted'
                            : 'border-border-strong bg-surface text-primary',
                        ].join(' ')}
                      />

                      <div className="flex items-center justify-end gap-1">
                        {row.isSecret ? (
                          <Button
                            variant="outline"
                            size="icon"
                            aria-pressed={!row.isMasked}
                            aria-label={
                              row.isMasked
                                ? t('sites.detailView.env.revealSecret', { key: row.key })
                                : t('sites.detailView.env.hideSecret', { key: row.key })
                            }
                            data-testid={`env-reveal-btn-${row.key}`}
                            onClick={() => {
                              void handleToggleReveal(row.key);
                            }}
                          >
                            {row.isMasked ? (
                              <Eye className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                            ) : (
                              <EyeOff
                                className="h-3.5 w-3.5"
                                strokeWidth={1.5}
                                aria-hidden="true"
                              />
                            )}
                          </Button>
                        ) : null}
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={t('sites.detailView.env.removeRow', {
                            key: row.key || row.rowId,
                          })}
                          onClick={() =>
                            setEnvRows((prev) => prev.filter((item) => item.rowId !== row.rowId))
                          }
                        >
                          <Trash2
                            className="h-3.5 w-3.5 text-error-text"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                        </Button>
                      </div>
                    </div>
                  ))}
                </div>
              </div>

              {/* myenv.json & myenv.local.json Structured Editor */}
              <form
                onSubmit={(e) => void handleSyncMyenvJson(e)}
                className="space-y-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-4"
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <h3 className="text-[14px] font-semibold text-primary">
                      {t('sites.detailView.env.projectConfigTitle')}
                    </h3>
                    <p className="text-xs text-muted">
                      {t('sites.detailView.env.projectConfigSubtitle')}
                    </p>
                  </div>
                  {projectConfig?.hasLocalOverride ? (
                    <Badge tone="info" dot={false}>
                      {t('sites.detailView.env.localOverrideBadge')} (
                      {projectConfig.localOverriddenKeys.length})
                    </Badge>
                  ) : null}
                </div>

                {projectConfig ? (
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    <MonoChip>{projectConfig.myenvJsonPath}</MonoChip>
                    {projectConfig.hasLocalOverride ? (
                      <MonoChip emphasis="primary">{projectConfig.localOverridePath}</MonoChip>
                    ) : null}
                  </div>
                ) : null}

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <Input
                    label={t('sites.detailView.env.phpVersionField')}
                    value={teamPhpVersion}
                    onChange={(e) => setTeamPhpVersion(e.target.value)}
                    spellCheck={false}
                  />
                  <div className="space-y-1">
                    <Input
                      label={t('sites.detailView.env.phpMemoryField')}
                      value={teamPhpMemory}
                      onChange={(e) => setTeamPhpMemory(e.target.value)}
                      spellCheck={false}
                    />
                    {projectConfig?.localOverriddenKeys.includes('php.ini.memory_limit') ? (
                      <div className="flex items-center gap-1.5 text-xs">
                        <Badge tone="warning" dot={false}>
                          {t('sites.detailView.env.localOverrideBadge')}
                        </Badge>
                        <MonoChip>
                          {projectConfig.effectiveConfig.php?.ini.memory_limit ?? ''}
                        </MonoChip>
                      </div>
                    ) : null}
                  </div>
                  <div className="space-y-1">
                    <Input
                      label={t('sites.detailView.env.phpExtensionsField')}
                      value={teamPhpExtensions}
                      onChange={(e) => setTeamPhpExtensions(e.target.value)}
                      spellCheck={false}
                    />
                    {projectConfig?.localOverriddenKeys.includes('php.extensions') ? (
                      <Badge tone="warning" dot={false}>
                        {t('sites.detailView.env.localOverrideBadge')}
                      </Badge>
                    ) : null}
                  </div>
                  <Input
                    label={t('sites.detailView.env.nodeVersionField')}
                    value={teamNodeVersion}
                    onChange={(e) => setTeamNodeVersion(e.target.value)}
                    spellCheck={false}
                  />
                </div>

                <Input
                  label={t('sites.detailView.env.servicesField')}
                  value={teamServicesText}
                  onChange={(e) => setTeamServicesText(e.target.value)}
                  spellCheck={false}
                />

                <div className="flex justify-end">
                  <Button type="submit" variant="primary" size="sm" disabled={syncingMyenv}>
                    <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('sites.detailView.env.syncMyenvBtn')}</span>
                  </Button>
                </div>
              </form>
            </div>
          ) : null}

          {/* TAB 5: VHOST & REWRITES (10B) */}
          {activeTab === 'vhost' ? (
            <div className="space-y-4" data-testid="site-tab-vhost">
              <div className="flex flex-wrap items-end justify-between gap-3">
                <div className="flex flex-wrap items-end gap-3">
                  <div className="flex flex-col">
                    <label
                      htmlFor={vhostEngineId}
                      className="mb-1.5 text-xs font-medium text-muted"
                    >
                      {t('sites.detailView.vhost.engineLabel')}
                    </label>
                    <select
                      id={vhostEngineId}
                      value={vhostEngine}
                      onChange={(e) => {
                        void handleChangeVhostEngine(e.target.value as VhostEngine);
                      }}
                      className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-xs font-medium text-primary"
                    >
                      {VHOST_ENGINES.map((eng) => (
                        <option key={eng} value={eng}>
                          {eng.toUpperCase()}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="flex flex-col">
                    <label
                      htmlFor={vhostPresetId}
                      className="mb-1.5 text-xs font-medium text-muted"
                    >
                      {t('sites.detailView.vhost.presetLabel')}
                    </label>
                    <select
                      id={vhostPresetId}
                      value={vhostPreset}
                      onChange={(e) => {
                        void handleChangeVhostPreset(e.target.value as VhostRewritePreset);
                      }}
                      className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-xs font-medium text-primary"
                    >
                      {REWRITE_PRESETS.map((preset) => (
                        <option key={preset} value={preset}>
                          {preset}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="flex h-9 items-center gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-subtle px-3">
                    <Switch
                      accent="brand"
                      checked={vhostIpv6}
                      onCheckedChange={(next) => {
                        void handleToggleVhostIpv6(next);
                      }}
                      label={t('sites.detailView.vhost.ipv6Label')}
                    />
                    <span className="text-xs font-medium text-primary">
                      {t('sites.detailView.vhost.ipv6Label')}
                    </span>
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <Badge tone={vhostSyntaxOk ? 'running' : 'error'}>
                    {vhostSyntaxOk
                      ? t('sites.detailView.vhost.syntaxValid')
                      : t('sites.detailView.vhost.syntaxInvalid')}
                  </Badge>
                  <Button
                    variant="primary"
                    size="sm"
                    disabled={savingVhost || !vhostSyntaxOk}
                    data-testid="vhost-save-btn"
                    onClick={() => {
                      void handleSaveVhost();
                    }}
                  >
                    <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>
                      {savingVhost
                        ? t('sites.detailView.vhost.saving')
                        : t('sites.detailView.vhost.validateSave')}
                    </span>
                  </Button>
                </div>
              </div>

              {vhostError ? <AlertBanner tone="error" description={vhostError} /> : null}

              <CodeMirrorConfigEditor
                value={vhostContent}
                onChange={(nextVal) => {
                  setVhostContent(nextVal);
                  setVhostPreset('custom');
                }}
                onSave={() => {
                  if (vhostSyntaxOk) {
                    void handleSaveVhost();
                  }
                }}
                format={vhostEngine}
                filePath={vhostDoc?.vhostPath}
                diagnostics={vhostDiagnostics}
                ariaLabel={t('sites.detailView.vhost.title')}
                minHeightPx={320}
              />
            </div>
          ) : null}
        </div>

        {/* Desktop Right Panel: At a glance (>= 1080px) */}
        {!isNarrow ? (
          <aside
            data-testid="site-glance-panel"
            aria-label={t('sites.detailView.atAGlance')}
            className="flex flex-col gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)] lg:col-span-3"
          >
            <h3 className="border-b border-border-subtle pb-2 text-[14px] font-semibold text-primary">
              {t('sites.detailView.atAGlance')}
            </h3>

            <dl className="space-y-3 text-xs">
              <div className="flex items-center justify-between gap-2">
                <dt className="text-muted">{t('sites.detailView.glanceHealth')}</dt>
                <dd>
                  <Badge tone={site.enabled ? 'running' : 'neutral'}>
                    {site.enabled
                      ? t('sites.detailView.glanceHealthy')
                      : t('sites.detailView.glanceDisabled')}
                  </Badge>
                </dd>
              </div>
              <div className="flex items-center justify-between gap-2">
                <dt className="text-muted">{t('sites.detailView.glanceSsl')}</dt>
                <dd>
                  <Badge tone={site.sslEnabled ? 'running' : 'neutral'} dot={false}>
                    <span className="inline-flex items-center gap-1">
                      <ShieldCheck className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                      <span>{site.sslEnabled ? t('sites.httpsEnabled') : t('sites.httpOnly')}</span>
                    </span>
                  </Badge>
                </dd>
              </div>
              <div className="flex items-center justify-between gap-2">
                <dt className="text-muted">{t('sites.detailView.glanceWorkers')}</dt>
                <dd>
                  <MonoChip emphasis="primary">
                    {activeWorkerCount} / {processes.length}
                  </MonoChip>
                </dd>
              </div>
              <div className="flex items-center justify-between gap-2">
                <dt className="text-muted">{t('sites.detailView.glanceRuntime')}</dt>
                <dd>
                  <MonoChip>{runtimeSummary}</MonoChip>
                </dd>
              </div>
              <div className="flex items-center justify-between gap-2">
                <dt className="text-muted">RAM / CPU</dt>
                <dd className="font-mono-ops text-primary">
                  <bdi dir="ltr">
                    {formatMb(site.memoryBytes)} · {site.cpuPercent.toFixed(1)}%
                  </bdi>
                </dd>
              </div>
            </dl>

            {envDoc?.appDebugEnabled ? (
              <AlertBanner
                tone="warning"
                title="APP_DEBUG=true"
                description={t('sites.detailView.shareDebugWarning', { domain: site.domain })}
              />
            ) : null}
          </aside>
        ) : null}
      </div>
    </div>
  );
}
