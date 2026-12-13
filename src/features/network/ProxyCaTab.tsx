import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type FormEvent,
} from 'react';
import {
  Activity,
  Check,
  Copy,
  Download,
  Eye,
  EyeOff,
  FileBadge2,
  KeyRound,
  Lock,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import {
  ensureRootCa,
  getCaTrustMatrix,
  type CaTrustState,
} from '@/lib/phase1Ipc';
import {
  networkExportRootCa,
  networkGetProxyConfig,
  networkListSiteCerts,
  networkReissueSiteCerts,
  networkRetrustAllRuntimes,
  networkSaveProxyConfig,
  networkTestProxyLatency,
  type ProxyConfigView,
  type ProxyLatencyResult,
  type SiteCertInventoryItem,
} from '@/lib/phase4Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

interface CaMatrixRuntimeView {
  runtime: string;
  displayName: string;
  state: CaTrustState;
  detail: string;
  remediationHint?: string | null;
}

interface CaMatrixView {
  rootCaExists: boolean;
  rootCaPath: string;
  rootCaSha256?: string | null;
  checkedAtUtc: string;
  runtimes: CaMatrixRuntimeView[];
}

function trustStateTone(state: CaTrustState): BadgeTone {
  if (state === 'trusted') return 'running';
  if (state === 'not_trusted') return 'warning';
  return 'neutral';
}

function sanitizePowershellSnippet(snippet: string): string {
  return snippet.replace(/<DPAPI_SECRET>/g, '<YOUR_PROXY_PASSWORD>');
}

function formatDateShort(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toISOString().slice(0, 10);
}

async function copyTextSafe(text: string): Promise<boolean> {
  if (!text) return false;
  try {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fallback below
  }

  if (typeof document === 'undefined') return false;
  const previousFocus = document.activeElement as HTMLElement | null;
  const field = document.createElement('textarea');
  field.value = text;
  field.setAttribute('readonly', '');
  field.style.position = 'fixed';
  field.style.insetBlockStart = '0';
  field.style.opacity = '0';
  document.body.append(field);
  field.select();
  try {
    return document.execCommand('copy');
  } catch {
    return false;
  } finally {
    field.remove();
    previousFocus?.focus?.({ preventScroll: true });
  }
}

export function ProxyCaTab() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  const httpInputId = useId();
  const socks5InputId = useId();
  const noProxyInputId = useId();
  const usernameInputId = useId();
  const passwordInputId = useId();
  const matrixCaptionId = useId();
  const certsCaptionId = useId();

  // Global Proxy + DPAPI state
  const [proxyView, setProxyView] = useState<ProxyConfigView | null>(null);
  const [httpProxyUrl, setHttpProxyUrl] = useState('');
  const [socks5ProxyUrl, setSocks5ProxyUrl] = useState('');
  const [noProxy, setNoProxy] = useState('localhost,127.0.0.1,::1,.test');
  const [proxyAuthEnabled, setProxyAuthEnabled] = useState(false);
  const [username, setUsername] = useState('');
  const [passwordInput, setPasswordInput] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [proxyError, setProxyError] = useState<string | null>(null);
  const [savingProxy, setSavingProxy] = useState(false);
  const [clearingCreds, setClearingCreds] = useState(false);

  // Latency check state
  const [testingLatency, setTestingLatency] = useState(false);
  const [latencyResult, setLatencyResult] = useState<ProxyLatencyResult | null>(null);

  // Accessible Copy PowerShell env state (MWG Copy Button pattern)
  const [copiedPs, setCopiedPs] = useState(false);
  const [copyStatusText, setCopyStatusText] = useState('');
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastCopyMsgRef = useRef('');

  // Local CA Trust Matrix state
  const [caMatrix, setCaMatrix] = useState<CaMatrixView | null>(null);
  const [ensuringCa, setEnsuringCa] = useState(false);
  const [exportingCa, setExportingCa] = useState(false);
  const [retrusting, setRetrusting] = useState(false);
  const [lastExportPath, setLastExportPath] = useState<string | null>(null);

  // Per-site SAN Certificates state
  const [siteCerts, setSiteCerts] = useState<SiteCertInventoryItem[]>([]);
  const [renewingAll, setRenewingAll] = useState(false);
  const [renewingDomain, setRenewingDomain] = useState<string | null>(null);

  const hydrateProxyState = useCallback((view: ProxyConfigView) => {
    setProxyView(view);
    setHttpProxyUrl(view.httpProxyUrl);
    setSocks5ProxyUrl(view.socks5ProxyUrl);
    setNoProxy(view.noProxy);
    setProxyAuthEnabled(view.proxyAuthEnabled);
    setUsername(view.username);
  }, []);

  // Parallel initial fetch (zero waterfalls)
  useEffect(() => {
    let active = true;
    void Promise.all([
      networkGetProxyConfig(),
      getCaTrustMatrix(),
      networkListSiteCerts(),
    ]).then(([proxyRes, caRes, certsRes]) => {
      if (!active) return;
      if (proxyRes.ok) {
        hydrateProxyState(proxyRes.data);
      }
      if (caRes.ok) {
        setCaMatrix({
          rootCaExists: caRes.data.rootCaExists,
          rootCaPath: caRes.data.rootCaPath,
          rootCaSha256: caRes.data.rootCaSha256 ?? null,
          checkedAtUtc: caRes.data.checkedAtUtc,
          runtimes: caRes.data.runtimes,
        });
      }
      if (certsRes.ok) {
        setSiteCerts(certsRes.data);
      }
    });

    return () => {
      active = false;
    };
  }, [hydrateProxyState]);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current) {
        clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const handleSaveProxy = async (event: FormEvent) => {
    event.preventDefault();
    setProxyError(null);

    const cleanHttp = httpProxyUrl.trim();
    const cleanSocks = socks5ProxyUrl.trim();
    if (cleanHttp && !/^https?:\/\//i.test(cleanHttp)) {
      setProxyError(t('network.proxyCa.errHttpScheme'));
      return;
    }
    if (cleanSocks && !/^socks5h?:\/\//i.test(cleanSocks)) {
      setProxyError(t('network.proxyCa.errSocks5Scheme'));
      return;
    }

    setSavingProxy(true);
    const res = await networkSaveProxyConfig({
      httpProxyUrl: cleanHttp,
      socks5ProxyUrl: cleanSocks,
      noProxy: noProxy.trim(),
      proxyAuthEnabled,
      username: username.trim() || null,
      password: passwordInput.length > 0 ? passwordInput : null,
      clearCredentials: false,
    });
    setSavingProxy(false);

    if (!res.ok) {
      setProxyError(`${res.error.code}: ${res.error.message}`);
      return;
    }

    // Security invariant: immediately wipe plaintext password input after DPAPI save
    setPasswordInput('');
    setShowPassword(false);
    hydrateProxyState(res.data);

    addToast({
      tone: 'success',
      title: t('network.proxyCa.proxySavedTitle'),
      description: t('network.proxyCa.proxySavedDesc'),
    });
  };

  const handleClearCredentials = useCallback(async () => {
    setClearingCreds(true);
    const res = await networkSaveProxyConfig({
      httpProxyUrl: httpProxyUrl.trim(),
      socks5ProxyUrl: socks5ProxyUrl.trim(),
      noProxy: noProxy.trim(),
      proxyAuthEnabled,
      username: null,
      password: null,
      clearCredentials: true,
    });
    setClearingCreds(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setPasswordInput('');
    setShowPassword(false);
    hydrateProxyState(res.data);

    addToast({
      tone: 'success',
      title: t('network.proxyCa.credsClearedTitle'),
      description: t('network.proxyCa.credsClearedDesc'),
    });
  }, [
    httpProxyUrl,
    socks5ProxyUrl,
    noProxy,
    proxyAuthEnabled,
    hydrateProxyState,
    addToast,
    t,
  ]);

  const handleTestLatency = useCallback(async () => {
    setTestingLatency(true);
    const res = await networkTestProxyLatency();
    setTestingLatency(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setLatencyResult(res.data);
  }, [addToast]);

  const displayPsSnippet = useMemo(
    () =>
      sanitizePowershellSnippet(
        proxyView?.powershellSnippet ??
          '# Direct connection active (no global proxy configured)',
      ),
    [proxyView?.powershellSnippet],
  );

  const handleCopyPowershellSnippet = useCallback(async () => {
    const ok = await copyTextSafe(displayPsSnippet);
    if (copyTimerRef.current) {
      clearTimeout(copyTimerRef.current);
    }

    let message = ok
      ? t('network.proxyCa.copiedFeedback')
      : t('network.proxyCa.copyFailedFeedback');
    if (message === lastCopyMsgRef.current) {
      message += '\u00A0';
    }
    lastCopyMsgRef.current = message;

    setCopiedPs(ok);
    setCopyStatusText(message);

    copyTimerRef.current = setTimeout(() => {
      setCopiedPs(false);
      setCopyStatusText('');
    }, 2000);
  }, [displayPsSnippet, t]);

  const handleEnsureRootCa = useCallback(async () => {
    setEnsuringCa(true);
    const res = await ensureRootCa();
    setEnsuringCa(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    const matrixRes = await getCaTrustMatrix();
    if (matrixRes.ok) {
      setCaMatrix({
        rootCaExists: matrixRes.data.rootCaExists,
        rootCaPath: matrixRes.data.rootCaPath,
        rootCaSha256: matrixRes.data.rootCaSha256 ?? res.data.sha256Thumbprint,
        checkedAtUtc: matrixRes.data.checkedAtUtc,
        runtimes: matrixRes.data.runtimes,
      });
    }

    addToast({
      tone: 'success',
      title: t('network.proxyCa.caEnsuredTitle'),
      description: `${res.data.subjectCn} (${res.data.certPath})`,
    });
  }, [addToast, t]);

  const handleExportRootCa = useCallback(async () => {
    setExportingCa(true);
    const res = await networkExportRootCa();
    setExportingCa(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setLastExportPath(res.data.exportedPath);
    addToast({
      tone: 'success',
      title: t('network.proxyCa.caExportedTitle'),
      description: t('network.proxyCa.caExportedDesc', {
        path: res.data.exportedPath,
      }),
    });
  }, [addToast, t]);

  const handleRetrustAll = useCallback(async () => {
    setRetrusting(true);
    const res = await networkRetrustAllRuntimes();
    setRetrusting(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setCaMatrix(res.data.matrix);
    addToast({
      tone: 'success',
      title: t('network.proxyCa.caRetrustedTitle'),
      description: res.data.message,
    });
  }, [addToast, t]);

  const handleRenewAllCerts = useCallback(async () => {
    setRenewingAll(true);
    const res = await networkReissueSiteCerts();
    setRenewingAll(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setSiteCerts(res.data.certs);
    addToast({
      tone: 'success',
      title: t('network.proxyCa.certsRenewedTitle'),
      description: res.data.message,
    });
  }, [addToast, t]);

  const handleRenewSingleCert = useCallback(
    async (domain: string) => {
      setRenewingDomain(domain);
      const res = await networkReissueSiteCerts([domain]);
      setRenewingDomain(null);

      if (!res.ok) {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }

      setSiteCerts(res.data.certs);
      addToast({
        tone: 'success',
        title: t('network.proxyCa.certsRenewedTitle'),
        description: res.data.message,
      });
    },
    [addToast, t],
  );

  const hasConfiguredProxy = Boolean(
    proxyView?.httpProxyUrl.trim() || proxyView?.socks5ProxyUrl.trim(),
  );
  const expiringSoonCount = useMemo(
    () => siteCerts.filter((c) => c.isExpiringSoon).length,
    [siteCerts],
  );

  return (
    <div className="space-y-4" data-testid="network-proxy-ca-tab">
      {/* Section 1: Global HTTP / SOCKS5 Proxy & Windows DPAPI Auth */}
      <section
        data-testid="proxy-config-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <KeyRound
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.proxyCa.proxyTitle')}
              </h3>
              <Badge tone={hasConfiguredProxy ? 'running' : 'neutral'}>
                {hasConfiguredProxy
                  ? t('network.proxyCa.proxyActiveBadge')
                  : t('network.proxyCa.proxyDirectBadge')}
              </Badge>
              {proxyView?.hasStoredCredentials || proxyView?.storedViaDpapi ? (
                <Badge tone="info" dot={false} data-testid="proxy-dpapi-badge">
                  <Lock
                    className="me-1 inline h-3 w-3"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                  {t('network.proxyCa.dpapiBadge')}
                </Badge>
              ) : null}
            </div>
            <p className="max-w-[74ch] text-xs leading-4 text-muted">
              {t('network.proxyCa.proxySubtitle')}
            </p>
          </div>
        </div>

        <form
          onSubmit={(event) => {
            void handleSaveProxy(event);
          }}
          noValidate
          className="space-y-4"
          data-testid="proxy-config-form"
        >
          {proxyError ? (
            <AlertBanner
              tone="error"
              title={t('network.proxyCa.proxyTitle')}
              description={proxyError}
              data-testid="proxy-error-banner"
            />
          ) : null}

          <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
            <div className="flex flex-col">
              <label
                htmlFor={httpInputId}
                className="mb-1.5 text-xs leading-4 font-medium text-primary"
              >
                {t('network.proxyCa.httpProxyLabel')}
              </label>
              <input
                id={httpInputId}
                type="url"
                dir="ltr"
                value={httpProxyUrl}
                autoComplete="off"
                autoCorrect="off"
                autoCapitalize="none"
                spellCheck={false}
                placeholder={t('network.proxyCa.httpProxyPlaceholder')}
                data-testid="proxy-http-input"
                onChange={(event) => {
                  setHttpProxyUrl(event.target.value);
                  if (proxyError) setProxyError(null);
                }}
                className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary placeholder:text-muted focus:border-brand-accent"
              />
            </div>

            <div className="flex flex-col">
              <label
                htmlFor={socks5InputId}
                className="mb-1.5 text-xs leading-4 font-medium text-primary"
              >
                {t('network.proxyCa.socks5ProxyLabel')}
              </label>
              <input
                id={socks5InputId}
                type="text"
                dir="ltr"
                value={socks5ProxyUrl}
                autoComplete="off"
                autoCorrect="off"
                autoCapitalize="none"
                spellCheck={false}
                placeholder={t('network.proxyCa.socks5ProxyPlaceholder')}
                data-testid="proxy-socks5-input"
                onChange={(event) => {
                  setSocks5ProxyUrl(event.target.value);
                  if (proxyError) setProxyError(null);
                }}
                className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary placeholder:text-muted focus:border-brand-accent"
              />
            </div>

            <div className="flex flex-col">
              <label
                htmlFor={noProxyInputId}
                className="mb-1.5 text-xs leading-4 font-medium text-primary"
              >
                {t('network.proxyCa.noProxyLabel')}
              </label>
              <input
                id={noProxyInputId}
                type="text"
                dir="ltr"
                value={noProxy}
                autoComplete="off"
                spellCheck={false}
                placeholder={t('network.proxyCa.noProxyPlaceholder')}
                data-testid="proxy-noproxy-input"
                onChange={(event) => setNoProxy(event.target.value)}
                className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary placeholder:text-muted focus:border-brand-accent"
              />
            </div>
          </div>

          {/* Proxy Auth Toggle */}
          <div className="space-y-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3">
            <div className="flex items-center justify-between gap-3">
              <div className="min-w-0">
                <p className="text-[13px] font-semibold text-primary">
                  {t('network.proxyCa.authToggleLabel')}
                </p>
                <p className="text-xs leading-4 text-muted">
                  {t('network.proxyCa.authToggleDesc')}
                </p>
              </div>
              <Switch
                accent="brand"
                checked={proxyAuthEnabled}
                onCheckedChange={setProxyAuthEnabled}
                label={t('network.proxyCa.authToggleLabel')}
                data-testid="proxy-auth-switch"
              />
            </div>

            {proxyAuthEnabled ? (
              <div
                data-testid="proxy-auth-fields"
                className="space-y-3 border-t border-border-subtle pt-3"
              >
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div className="flex flex-col">
                    <label
                      htmlFor={usernameInputId}
                      className="mb-1 text-xs font-medium text-primary"
                    >
                      {t('network.proxyCa.usernameLabel')}
                    </label>
                    <input
                      id={usernameInputId}
                      type="text"
                      value={username}
                      autoComplete="username"
                      autoCorrect="off"
                      autoCapitalize="none"
                      spellCheck={false}
                      placeholder={t('network.proxyCa.usernamePlaceholder')}
                      data-testid="proxy-username-input"
                      onChange={(event) => setUsername(event.target.value)}
                      className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
                    />
                  </div>

                  <div className="flex flex-col">
                    <label
                      htmlFor={passwordInputId}
                      className="mb-1 text-xs font-medium text-primary"
                    >
                      {t('network.proxyCa.passwordLabel')}
                    </label>
                    <div className="flex items-center gap-1.5">
                      <input
                        id={passwordInputId}
                        type={showPassword ? 'text' : 'password'}
                        dir="ltr"
                        value={passwordInput}
                        autoComplete="new-password"
                        spellCheck={false}
                        placeholder={
                          proxyView?.hasStoredCredentials
                            ? t('network.proxyCa.passwordPlaceholderKeep')
                            : t('network.proxyCa.passwordPlaceholderNew')
                        }
                        data-testid="proxy-password-input"
                        onChange={(event) => setPasswordInput(event.target.value)}
                        className="font-mono-ops h-9 min-w-0 flex-1 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary placeholder:text-muted focus:border-brand-accent"
                      />
                      <Button
                        type="button"
                        variant="outline"
                        size="icon"
                        aria-pressed={showPassword}
                        aria-label={
                          showPassword
                            ? t('network.proxyCa.hidePassword')
                            : t('network.proxyCa.showPassword')
                        }
                        onClick={() => setShowPassword((prev) => !prev)}
                      >
                        {showPassword ? (
                          <EyeOff className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        ) : (
                          <Eye className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        )}
                      </Button>
                    </div>
                  </div>
                </div>

                {proxyView?.hasStoredCredentials ? (
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <Badge tone="running" dot={false}>
                      <ShieldCheck
                        className="me-1 inline h-3 w-3"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      {t('network.proxyCa.dpapiBadge')}
                    </Badge>
                    <Button
                      type="button"
                      variant="destructive"
                      size="sm"
                      disabled={clearingCreds}
                      data-testid="proxy-clear-creds-btn"
                      onClick={() => {
                        void handleClearCredentials();
                      }}
                    >
                      <Trash2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      <span>
                        {clearingCreds
                          ? t('network.proxyCa.clearingCreds')
                          : t('network.proxyCa.clearCredsBtn')}
                      </span>
                    </Button>
                  </div>
                ) : null}
              </div>
            ) : null}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={testingLatency}
              data-testid="proxy-test-latency-btn"
              onClick={() => {
                void handleTestLatency();
              }}
            >
              <Activity className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {testingLatency
                  ? t('network.proxyCa.testingLatency')
                  : t('network.proxyCa.testLatencyBtn')}
              </span>
            </Button>

            <Button
              type="submit"
              variant="primary"
              size="sm"
              disabled={savingProxy}
              data-testid="proxy-save-btn"
            >
              <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {savingProxy
                  ? t('network.proxyCa.savingProxy')
                  : t('network.proxyCa.saveProxyBtn')}
              </span>
            </Button>
          </div>
        </form>

        {/* Latency Test Result */}
        {latencyResult ? (
          <div
            data-testid="proxy-latency-result"
            className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3 text-xs"
          >
            <div className="flex flex-wrap items-center gap-2">
              <Badge tone={latencyResult.reachable ? 'running' : 'error'}>
                {latencyResult.reachable
                  ? t('network.proxyCa.latencyReachable')
                  : t('network.proxyCa.latencyUnreachable')}
              </Badge>
              <MonoChip emphasis="primary">{latencyResult.latencyMs} ms</MonoChip>
              {latencyResult.statusCode ? (
                <MonoChip>HTTP {latencyResult.statusCode}</MonoChip>
              ) : null}
              <span className="text-muted">
                {t('network.proxyCa.latencyViaLabel')}:{' '}
                <bdi dir="ltr" className="font-mono-ops text-primary">
                  {latencyResult.proxySummary}
                </bdi>
              </span>
            </div>
            <span className="text-muted">
              <bdi dir="ltr">{latencyResult.targetUrl}</bdi>
            </span>
          </div>
        ) : null}

        {/* PowerShell Env Snippet (CodeWellDark + Safe <YOUR_PROXY_PASSWORD> Placeholder) */}
        <CodeWellDark
          title={t('network.proxyCa.psSnippetTitle')}
          headerRight={
            <div className="flex items-center gap-2">
              <span
                role="status"
                aria-live="polite"
                data-testid="proxy-copy-status"
                className={[
                  'text-xs font-medium text-running-text transition-opacity duration-150',
                  copyStatusText ? 'opacity-100' : 'opacity-0',
                ].join(' ')}
              >
                {copyStatusText}
              </span>
              <Button
                type="button"
                variant="outline"
                size="sm"
                data-copied={copiedPs ? '' : undefined}
                data-testid="proxy-copy-ps-btn"
                onClick={() => {
                  void handleCopyPowershellSnippet();
                }}
              >
                {copiedPs ? (
                  <Check
                    className="h-3.5 w-3.5 text-running-text"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                ) : (
                  <Copy className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                )}
                <span>
                  {copiedPs
                    ? t('network.proxyCa.copiedFeedback')
                    : t('network.proxyCa.copyPsBtn')}
                </span>
              </Button>
            </div>
          }
          data-testid="proxy-powershell-snippet"
        >
          <pre className="whitespace-pre-wrap break-all">
            <bdi dir="ltr">{displayPsSnippet}</bdi>
          </pre>
        </CodeWellDark>
      </section>

      {/* Section 2: Multi-Runtime Local CA Trust Matrix */}
      <section
        data-testid="local-ca-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <ShieldCheck
                className="h-4 w-4 text-running-text"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.proxyCa.caTitle')}
              </h3>
              <Badge tone={caMatrix?.rootCaExists ? 'running' : 'warning'}>
                {caMatrix?.rootCaExists
                  ? t('network.proxyCa.caActiveBadge')
                  : t('network.proxyCa.caMissingBadge')}
              </Badge>
            </div>
            <p className="max-w-[74ch] text-xs leading-4 text-muted">
              {t('network.proxyCa.caSubtitle')}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={ensuringCa}
              data-testid="ca-ensure-root-btn"
              onClick={() => {
                void handleEnsureRootCa();
              }}
            >
              <ShieldCheck className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('network.proxyCa.ensureCaBtn')}</span>
            </Button>

            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={exportingCa}
              data-testid="ca-export-crt-btn"
              onClick={() => {
                void handleExportRootCa();
              }}
            >
              <Download className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('network.proxyCa.exportCrtBtn')}</span>
            </Button>

            <Button
              type="button"
              variant="primary"
              size="sm"
              disabled={retrusting}
              data-testid="ca-retrust-all-btn"
              onClick={() => {
                void handleRetrustAll();
              }}
            >
              <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {retrusting
                  ? t('network.proxyCa.retrusting')
                  : t('network.proxyCa.retrustAllBtn')}
              </span>
            </Button>
          </div>
        </div>

        {/* Root CA Summary Card */}
        <div
          data-testid="root-ca-summary-card"
          className="space-y-2 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3 text-xs"
        >
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
            <div>
              <span className="text-muted">{t('network.proxyCa.caPathLabel')}: </span>
              <MonoChip emphasis="primary">
                {caMatrix?.rootCaPath ?? 'C:\\ProgramData\\MyEnv\\certs\\ca\\MyEnv-Root-CA.crt'}
              </MonoChip>
            </div>
            {caMatrix?.rootCaSha256 ? (
              <div className="min-w-0">
                <span className="text-muted">
                  {t('network.proxyCa.caThumbprintLabel')}:{' '}
                </span>
                <MonoChip>{caMatrix.rootCaSha256.slice(0, 24)}…</MonoChip>
              </div>
            ) : null}
          </div>
          <p className="text-xs leading-4 text-muted">
            {t('network.proxyCa.caKeySafetyNote')}
          </p>
          {lastExportPath ? (
            <p className="text-xs font-medium text-running-text">
              {t('network.proxyCa.caExportedDesc', { path: lastExportPath })}
            </p>
          ) : null}
        </div>

        {/* 6-Runtime Trust Matrix Table */}
        <div
          tabIndex={0}
          role="region"
          aria-labelledby={matrixCaptionId}
          className="overflow-x-auto rounded-[var(--radius-control)] border border-border-subtle"
          data-testid="ca-trust-matrix-table"
        >
          <table className="w-full border-collapse text-start text-xs">
            <caption id={matrixCaptionId} className="sr-only">
              {t('network.proxyCa.matrixTableCaption')}
            </caption>
            <thead>
              <tr className="border-b border-border-subtle bg-sidebar text-muted">
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colRuntime')}
                </th>
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colTrustStatus')}
                </th>
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colDetail')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border-subtle bg-surface">
              {(caMatrix?.runtimes ?? []).map((rt) => (
                <tr key={rt.runtime} data-testid={`ca-runtime-row-${rt.runtime}`}>
                  <th scope="row" className="px-3 py-2.5 text-start font-semibold text-primary">
                    {rt.displayName}
                  </th>
                  <td className="px-3 py-2.5">
                    <Badge tone={trustStateTone(rt.state)}>
                      {t(`network.proxyCa.trustStates.${rt.state}`)}
                    </Badge>
                  </td>
                  <td className="px-3 py-2.5">
                    <p className="text-primary">
                      <bdi dir="ltr">{rt.detail}</bdi>
                    </p>
                    {rt.remediationHint ? (
                      <p className="mt-0.5 text-muted">{rt.remediationHint}</p>
                    ) : null}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      {/* Section 3: Per-Site SAN Certificates Inventory & 1-Click Renew All */}
      <section
        data-testid="site-certs-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <FileBadge2
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.proxyCa.certsTitle')}
              </h3>
              <Badge tone="neutral" dot={false}>
                {t('network.proxyCa.certsCountBadge', { count: siteCerts.length })}
              </Badge>
              {expiringSoonCount > 0 ? (
                <Badge tone="warning" data-testid="certs-expiring-badge">
                  {t('network.proxyCa.certsExpiringBadge', {
                    count: expiringSoonCount,
                  })}
                </Badge>
              ) : null}
            </div>
            <p className="text-xs leading-4 text-muted">
              {t('network.proxyCa.certsSubtitle')}
            </p>
          </div>

          <Button
            type="button"
            variant="primary"
            size="sm"
            disabled={renewingAll || siteCerts.length === 0}
            data-testid="certs-renew-all-btn"
            onClick={() => {
              void handleRenewAllCerts();
            }}
          >
            <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            <span>
              {renewingAll
                ? t('network.proxyCa.renewingCerts')
                : t('network.proxyCa.renewAllBtn')}
            </span>
          </Button>
        </div>

        <div
          tabIndex={0}
          role="region"
          aria-labelledby={certsCaptionId}
          className="overflow-x-auto rounded-[var(--radius-control)] border border-border-subtle"
        >
          <table className="w-full border-collapse text-start text-xs">
            <caption id={certsCaptionId} className="sr-only">
              {t('network.proxyCa.certsTableCaption')}
            </caption>
            <thead>
              <tr className="border-b border-border-subtle bg-sidebar text-muted">
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colDomain')}
                </th>
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colSans')}
                </th>
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colExpiry')}
                </th>
                <th scope="col" className="px-3 py-2 text-start font-medium">
                  {t('network.proxyCa.colThumbprint')}
                </th>
                <th scope="col" className="px-3 py-2 text-end font-medium">
                  {t('network.proxyCa.colCertAction')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border-subtle bg-surface">
              {siteCerts.length === 0 ? (
                <tr>
                  <td colSpan={5} className="px-3 py-6 text-center text-muted">
                    {t('network.proxyCa.emptyCerts')}
                  </td>
                </tr>
              ) : (
                siteCerts.map((cert) => {
                  const busy = renewingAll || renewingDomain === cert.domain;
                  return (
                    <tr
                      key={cert.domain}
                      data-testid={`site-cert-row-${cert.domain}`}
                    >
                      <th scope="row" className="px-3 py-2.5 text-start">
                        <p className="font-mono-ops font-semibold text-primary">
                          <bdi dir="ltr">{cert.domain}</bdi>
                        </p>
                        <p className="font-mono-ops truncate text-xs text-muted">
                          <bdi dir="ltr">{cert.certPath}</bdi>
                        </p>
                      </th>
                      <td className="px-3 py-2.5">
                        <div className="flex flex-wrap items-center gap-1">
                          {cert.sans.map((san) => (
                            <MonoChip key={`${cert.domain}-${san}`}>{san}</MonoChip>
                          ))}
                        </div>
                      </td>
                      <td className="px-3 py-2.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <Badge tone={cert.isExpiringSoon ? 'warning' : 'running'}>
                            {cert.isExpiringSoon
                              ? `${t('network.proxyCa.expiringSoonBadge')} · ${t('network.proxyCa.daysRemaining', { days: cert.daysRemaining })}`
                              : t('network.proxyCa.daysRemaining', {
                                  days: cert.daysRemaining,
                                })}
                          </Badge>
                          <MonoChip>{formatDateShort(cert.notAfterUtc)}</MonoChip>
                        </div>
                      </td>
                      <td className="px-3 py-2.5">
                        <MonoChip>{cert.sha256Thumbprint.slice(0, 16)}…</MonoChip>
                      </td>
                      <td className="px-3 py-2.5 text-end">
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          disabled={busy}
                          data-testid={`cert-renew-btn-${cert.domain}`}
                          onClick={() => {
                            void handleRenewSingleCert(cert.domain);
                          }}
                        >
                          <RefreshCw
                            className="h-3.5 w-3.5"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                          <span>{t('network.proxyCa.renewSingleBtn')}</span>
                        </Button>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  );
}
