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
  Check,
  Clock,
  Copy,
  Eye,
  EyeOff,
  KeyRound,
  OctagonAlert,
  Play,
  QrCode,
  Radio,
  ShieldAlert,
  ShieldCheck,
  Square,
  Trash2,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { sitesList, type SiteRecord } from '@/lib/phase3Ipc';
import {
  networkCheckSiteExposure,
  networkGenerateQrSvg,
  networkListTunnels,
  networkSaveTunnelToken,
  networkStartCloudflareTunnel,
  networkStopAllTunnels,
  networkStopTunnel,
  networkTunnelStreamSubscribe,
  type QrSvgResult,
  type SavedTunnelTokenInfo,
  type TunnelExposureCheck,
  type TunnelLogEvent,
  type TunnelMode,
  type TunnelSessionRecord,
  type TunnelState,
} from '@/lib/phase4Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

export interface TunnelsTabProps {
  onActiveCountChange?: (count: number) => void;
}

const DEFAULT_TOKEN_PROFILES: SavedTunnelTokenInfo[] = [
  {
    profileName: 'staging-zero-trust',
    storedViaDpapi: true,
    updatedAtUtc: '2026-12-10T08:30:00Z',
  },
];

function tunnelStateTone(state: TunnelState): BadgeTone {
  if (state === 'active') return 'running';
  if (state === 'starting' || state === 'stopping' || state === 'expired') {
    return 'warning';
  }
  if (state === 'error') return 'error';
  return 'neutral';
}

function toSafeSvgDataUri(svgMarkup: string): string | null {
  const trimmed = svgMarkup.trim();
  if (!trimmed.startsWith('<svg') || !trimmed.endsWith('</svg>')) {
    return null;
  }
  if (/<script\b|javascript:|on[a-z]+\s*=/i.test(trimmed)) {
    return null;
  }
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(trimmed)}`;
}

async function copyTextSafe(text: string): Promise<boolean> {
  if (!text) return false;
  try {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fall through to legacy selection fallback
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

function formatExpiryTime(iso: string | null | undefined, manualLabel: string): string {
  if (!iso) return manualLabel;
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return manualLabel;
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function TunnelsTab({ onActiveCountChange }: TunnelsTabProps) {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  const siteSelectId = useId();
  const localUrlInputId = useId();
  const tokenSelectId = useId();
  const tokenProfileInputId = useId();
  const tokenSecretInputId = useId();
  const appDebugAckId = useId();

  const [sites, setSites] = useState<SiteRecord[]>([]);
  const [tunnels, setTunnels] = useState<TunnelSessionRecord[]>([]);
  const [selectedTunnelId, setSelectedTunnelId] = useState<string | null>(null);

  // Launcher form state
  const [mode, setMode] = useState<TunnelMode>('quick');
  const [selectedSiteId, setSelectedSiteId] = useState<string>('site-shop');
  const [localUrl, setLocalUrl] = useState<string>('http://shop.test');
  const [expiryMinutes, setExpiryMinutes] = useState<number | null>(120);
  const [acknowledgeAppDebug, setAcknowledgeAppDebug] = useState(false);

  // DPAPI Named Tunnel token profile state (never retains plaintext after save)
  const [tokenProfiles, setTokenProfiles] = useState<SavedTunnelTokenInfo[]>(
    () => [...DEFAULT_TOKEN_PROFILES],
  );
  const [selectedTokenProfile, setSelectedTokenProfile] =
    useState<string>('staging-zero-trust');
  const [newProfileName, setNewProfileName] = useState('');
  const [newTokenSecret, setNewTokenSecret] = useState('');
  const [showTokenSecret, setShowTokenSecret] = useState(false);
  const [savingToken, setSavingToken] = useState(false);

  // Exposure guard state
  const [exposure, setExposure] = useState<TunnelExposureCheck | null>(null);
  const [checkingExposure, setCheckingExposure] = useState(false);

  // Action busy flags
  const [starting, setStarting] = useState(false);
  const [stoppingId, setStoppingId] = useState<string | null>(null);
  const [stoppingAll, setStoppingAll] = useState(false);

  // QR state
  const [qrResult, setQrResult] = useState<QrSvgResult | null>(null);

  // Live TUNNEL STREAM console state
  const [streamLines, setStreamLines] = useState<TunnelLogEvent[]>([]);

  // Copy button accessible feedback (per Modern Web Guidance Copy Button pattern)
  const [copiedTunnelId, setCopiedTunnelId] = useState<string | null>(null);
  const [copyStatusText, setCopyStatusText] = useState<string>('');
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const lastCopyMessageRef = useRef<string>('');

  const activeTunnelsCount = useMemo(
    () =>
      tunnels.filter((item) => item.state === 'active' || item.state === 'starting')
        .length,
    [tunnels],
  );

  useEffect(() => {
    onActiveCountChange?.(activeTunnelsCount);
  }, [activeTunnelsCount, onActiveCountChange]);

  // Initial parallel load (eliminates async waterfall)
  useEffect(() => {
    let active = true;
    void Promise.all([sitesList(), networkListTunnels()]).then(
      ([sitesRes, tunnelsRes]) => {
        if (!active) return;
        if (sitesRes.ok) {
          setSites(sitesRes.data);
          const firstSite = sitesRes.data[0];
          if (firstSite) {
            setSelectedSiteId(firstSite.id);
            setLocalUrl(`http://${firstSite.domain}`);
          }
        }
        if (tunnelsRes.ok) {
          setTunnels(tunnelsRes.data);
          const firstActive =
            tunnelsRes.data.find((item) => item.state === 'active') ??
            tunnelsRes.data[0] ??
            null;
          setSelectedTunnelId(firstActive?.id ?? null);
        }
      },
    );
    return () => {
      active = false;
    };
  }, []);

  // Live exposure check whenever target localUrl or siteId changes
  useEffect(() => {
    const trimmed = localUrl.trim();
    if (!trimmed) {
      setExposure(null);
      return;
    }

    let cancelled = false;
    setCheckingExposure(true);
    const effectiveSiteId = selectedSiteId === '__custom__' ? null : selectedSiteId;

    void networkCheckSiteExposure(trimmed, effectiveSiteId).then((res) => {
      if (cancelled) return;
      setCheckingExposure(false);
      if (res.ok) {
        setExposure(res.data);
      } else {
        setExposure(null);
      }
    });

    return () => {
      cancelled = true;
    };
  }, [localUrl, selectedSiteId]);

  const selectedTunnel = useMemo(
    () => tunnels.find((item) => item.id === selectedTunnelId) ?? tunnels[0] ?? null,
    [tunnels, selectedTunnelId],
  );

  const selectedPublicUrl = selectedTunnel?.publicUrl ?? null;

  // Generate monochrome print-safe QR SVG whenever active tunnel public URL changes
  useEffect(() => {
    if (!selectedPublicUrl) {
      setQrResult(null);
      return;
    }

    let cancelled = false;
    void networkGenerateQrSvg(selectedPublicUrl).then((res) => {
      if (!cancelled && res.ok) {
        setQrResult(res.data);
      }
    });
    return () => {
      cancelled = true;
    };
  }, [selectedPublicUrl]);

  // Subscribe to TUNNEL STREAM for the selected tunnel session
  useEffect(() => {
    if (!selectedTunnel) {
      setStreamLines([]);
      return;
    }

    let active = true;
    let unsubscribe: (() => void) | null = null;
    setStreamLines([]);

    void networkTunnelStreamSubscribe(selectedTunnel.id, (event) => {
      if (!active) return;
      setStreamLines((prev) => [...prev.slice(-199), event]);
    }).then((res) => {
      if (!active) {
        if (res.ok) res.data();
        return;
      }
      if (res.ok) {
        unsubscribe = res.data;
      }
    });

    return () => {
      active = false;
      unsubscribe?.();
    };
  }, [selectedTunnel?.id]);

  // Clean up copy feedback timer on unmount
  useEffect(() => {
    return () => {
      if (copyTimerRef.current) {
        clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  const handleSiteSelectChange = (nextSiteId: string) => {
    setSelectedSiteId(nextSiteId);
    setAcknowledgeAppDebug(false);
    if (nextSiteId === '__custom__') {
      setLocalUrl('http://127.0.0.1:8080');
      return;
    }
    const found = sites.find((s) => s.id === nextSiteId);
    if (found) {
      setLocalUrl(`http://${found.domain}`);
    }
  };

  const handleSaveToken = async () => {
    const cleanProfile = newProfileName.trim();
    const cleanToken = newTokenSecret.trim();
    if (!cleanProfile || !cleanToken) {
      addToast({
        tone: 'error',
        title: t('network.tunnels.tokenSectionTitle'),
        description: t('network.tunnels.newTokenSecretPlaceholder'),
      });
      return;
    }

    setSavingToken(true);
    const res = await networkSaveTunnelToken(cleanProfile, cleanToken);
    setSavingToken(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    // Security invariant: immediately clear plaintext secret input after DPAPI storage
    setNewTokenSecret('');
    setShowTokenSecret(false);
    setNewProfileName('');

    setTokenProfiles((prev) => {
      const rest = prev.filter((item) => item.profileName !== res.data.profileName);
      return [res.data, ...rest];
    });
    setSelectedTokenProfile(res.data.profileName);

    addToast({
      tone: 'success',
      title: t('network.tunnels.tokenSavedTitle'),
      description: t('network.tunnels.tokenSavedDesc', {
        profile: res.data.profileName,
      }),
    });
  };

  const handleStartTunnel = async (event: FormEvent) => {
    event.preventDefault();
    const trimmedUrl = localUrl.trim();
    if (!trimmedUrl) return;

    const selectedSite =
      selectedSiteId === '__custom__'
        ? null
        : sites.find((s) => s.id === selectedSiteId) ?? null;

    setStarting(true);
    const res = await networkStartCloudflareTunnel({
      mode,
      localUrl: trimmedUrl,
      siteId: selectedSite?.id ?? null,
      siteDomain: selectedSite?.domain ?? exposure?.siteDomain ?? null,
      expiryMinutes: mode === 'quick' ? expiryMinutes : null,
      tokenProfileName: mode === 'named' ? selectedTokenProfile : null,
      acknowledgeAppDebug,
    });
    setStarting(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setTunnels((prev) => [res.data, ...prev]);
    setSelectedTunnelId(res.data.id);

    addToast({
      tone: 'success',
      title: t('network.tunnels.startedToastTitle'),
      description: t('network.tunnels.startedToastDesc', {
        url: res.data.publicUrl ?? res.data.localUrl,
      }),
    });
  };

  const handleStopTunnel = useCallback(
    async (session: TunnelSessionRecord) => {
      setStoppingId(session.id);
      const res = await networkStopTunnel(session.id);
      setStoppingId(null);

      if (!res.ok) {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }

      setTunnels((prev) =>
        prev.map((item) => (item.id === session.id ? res.data : item)),
      );
      addToast({
        tone: 'success',
        title: t('network.tunnels.stoppedToastTitle'),
        description: t('network.tunnels.stoppedToastDesc', {
          target: session.siteDomain ?? session.localUrl,
        }),
      });
    },
    [addToast, t],
  );

  const handleStopAllTunnels = useCallback(async () => {
    setStoppingAll(true);
    const res = await networkStopAllTunnels();
    setStoppingAll(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    const refreshed = await networkListTunnels();
    if (refreshed.ok) {
      setTunnels(refreshed.data);
    }

    addToast({
      tone: 'success',
      title: t('network.tunnels.stopAllToastTitle'),
      description: t('network.tunnels.stopAllToastDesc', { count: res.data }),
    });
  }, [addToast, t]);

  const handleCopyPublicUrl = useCallback(
    async (sessionId: string, url: string) => {
      const ok = await copyTextSafe(url);
      if (copyTimerRef.current) {
        clearTimeout(copyTimerRef.current);
      }

      let message = ok
        ? t('network.tunnels.copiedFeedback')
        : t('network.tunnels.copyFailedFeedback');
      if (message === lastCopyMessageRef.current) {
        message += '\u00A0';
      }
      lastCopyMessageRef.current = message;

      setCopiedTunnelId(ok ? sessionId : null);
      setCopyStatusText(message);

      copyTimerRef.current = setTimeout(() => {
        setCopiedTunnelId(null);
        setCopyStatusText('');
      }, 2000);
    },
    [t],
  );

  const blockedByDbPort = Boolean(exposure?.blockedDatabasePort);
  const requiresDebugAck = Boolean(exposure?.appDebugEnabled && !blockedByDbPort);
  const startDisabled =
    starting ||
    !localUrl.trim() ||
    blockedByDbPort ||
    (requiresDebugAck && !acknowledgeAppDebug) ||
    (mode === 'named' && !selectedTokenProfile.trim());

  const qrDataUri = useMemo(
    () => (qrResult ? toSafeSvgDataUri(qrResult.svgMarkup) : null),
    [qrResult],
  );

  return (
    <div className="space-y-4" data-testid="network-tunnels-tab">
      {/* Row 1: Launcher Form + Print-Safe Mobile QR Card */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(0,1.65fr)_minmax(280px,1fr)]">
        {/* Quick & Named Tunnel Launcher */}
        <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
          <div className="mb-4 space-y-1">
            <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
              {t('network.tunnels.launcherTitle')}
            </h3>
            <p className="text-xs leading-4 text-muted">
              {t('network.tunnels.launcherSubtitle')}
            </p>
          </div>

          <form
            onSubmit={(event) => {
              void handleStartTunnel(event);
            }}
            noValidate
            className="space-y-4"
            data-testid="tunnel-launcher-form"
          >
            {/* Tunnel Mode Selector (Quick vs Named Zero Trust DPAPI) */}
            <fieldset className="space-y-2">
              <legend className="text-xs leading-4 font-medium text-primary">
                {t('network.tunnels.modeLabel')}
              </legend>
              <div
                role="radiogroup"
                aria-label={t('network.tunnels.modeLabel')}
                className="grid grid-cols-1 gap-2 sm:grid-cols-2"
              >
                {(
                  [
                    {
                      id: 'quick',
                      title: t('network.tunnels.modeQuick'),
                      desc: t('network.tunnels.modeQuickDesc'),
                    },
                    {
                      id: 'named',
                      title: t('network.tunnels.modeNamed'),
                      desc: t('network.tunnels.modeNamedDesc'),
                    },
                  ] as const
                ).map((opt) => {
                  const selected = mode === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="radio"
                      aria-checked={selected}
                      data-testid={`tunnel-mode-${opt.id}`}
                      onClick={() => setMode(opt.id)}
                      className={[
                        'flex flex-col items-start gap-0.5 rounded-[var(--radius-control)] border px-3 py-2 text-start cursor-pointer',
                        'transition-colors duration-150 ease-[var(--ease-standard)]',
                        selected
                          ? 'border-brand-accent bg-brand-wash text-primary'
                          : 'border-border-strong bg-surface text-muted hover:bg-hover hover:text-primary',
                      ].join(' ')}
                    >
                      <span className="text-xs font-semibold text-primary">
                        {opt.title}
                      </span>
                      <span className="text-xs leading-4 text-muted">{opt.desc}</span>
                    </button>
                  );
                })}
              </div>
            </fieldset>

            {/* Target Site Selector & Loopback Origin URL */}
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <div className="flex flex-col">
                <label
                  htmlFor={siteSelectId}
                  className="mb-2 text-xs leading-4 font-medium text-primary"
                >
                  {t('network.tunnels.siteSelectLabel')}
                </label>
                <select
                  id={siteSelectId}
                  value={selectedSiteId}
                  data-testid="tunnel-site-select"
                  onChange={(event) => handleSiteSelectChange(event.target.value)}
                  className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
                >
                  {sites.map((site) => (
                    <option key={site.id} value={site.id}>
                      {site.domain} ({site.framework})
                    </option>
                  ))}
                  <option value="__custom__">
                    {t('network.tunnels.customLoopbackOption')}
                  </option>
                </select>
              </div>

              <div className="flex flex-col">
                <label
                  htmlFor={localUrlInputId}
                  className="mb-2 text-xs leading-4 font-medium text-primary"
                >
                  {t('network.tunnels.localUrlLabel')}
                </label>
                <input
                  id={localUrlInputId}
                  type="url"
                  dir="ltr"
                  value={localUrl}
                  autoComplete="off"
                  autoCorrect="off"
                  autoCapitalize="none"
                  spellCheck={false}
                  placeholder={t('network.tunnels.localUrlPlaceholder')}
                  data-testid="tunnel-local-url-input"
                  onChange={(event) => {
                    setLocalUrl(event.target.value);
                    setAcknowledgeAppDebug(false);
                  }}
                  className="font-mono-ops h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary placeholder:text-muted focus:border-brand-accent"
                />
                <p className="mt-1.5 text-xs leading-4 text-muted">
                  {checkingExposure
                    ? t('network.tunnels.checkingExposure')
                    : t('network.tunnels.localUrlHelper')}
                </p>
              </div>
            </div>

            {/* Quick Tunnel Auto-Expire Selector OR Named Tunnel DPAPI Profile */}
            {mode === 'quick' ? (
              <fieldset className="space-y-2">
                <legend className="flex items-center gap-1.5 text-xs leading-4 font-medium text-primary">
                  <Clock className="h-3.5 w-3.5 text-brand-accent" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('network.tunnels.expiryLabel')}</span>
                </legend>
                <div
                  role="radiogroup"
                  aria-label={t('network.tunnels.expiryLabel')}
                  className="flex flex-wrap items-center gap-2"
                >
                  {(
                    [
                      { id: '30m', value: 30, label: t('network.tunnels.expiry30m') },
                      { id: '2h', value: 120, label: t('network.tunnels.expiry2h') },
                      { id: 'manual', value: null, label: t('network.tunnels.expiryManual') },
                    ] as const
                  ).map((opt) => {
                    const selected = expiryMinutes === opt.value;
                    return (
                      <button
                        key={opt.id}
                        type="button"
                        role="radio"
                        aria-checked={selected}
                        data-testid={`tunnel-expiry-${opt.id}`}
                        onClick={() => setExpiryMinutes(opt.value)}
                        className={[
                          'rounded-[var(--radius-control)] border px-3 py-1.5 text-xs font-medium cursor-pointer',
                          'transition-colors duration-150 ease-[var(--ease-standard)]',
                          selected
                            ? 'border-brand-accent bg-brand-wash font-semibold text-primary'
                            : 'border-border-strong bg-elevated text-muted hover:bg-hover hover:text-primary',
                        ].join(' ')}
                      >
                        {opt.label}
                      </button>
                    );
                  })}
                </div>
              </fieldset>
            ) : (
              <div
                data-testid="tunnel-dpapi-token-panel"
                className="space-y-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5">
                    <KeyRound
                      className="h-3.5 w-3.5 text-brand-accent"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                    <span className="text-xs font-semibold text-primary">
                      {t('network.tunnels.tokenSectionTitle')}
                    </span>
                  </div>
                  <Badge tone="running" dot={false}>
                    <ShieldCheck
                      className="me-1 inline h-3 w-3"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                    {t('network.tunnels.tokenDpapiBadge')}
                  </Badge>
                </div>

                <div className="flex flex-col">
                  <label
                    htmlFor={tokenSelectId}
                    className="mb-1.5 text-xs font-medium text-primary"
                  >
                    {t('network.tunnels.tokenSelectLabel')}
                  </label>
                  <select
                    id={tokenSelectId}
                    value={selectedTokenProfile}
                    data-testid="tunnel-token-profile-select"
                    onChange={(event) => setSelectedTokenProfile(event.target.value)}
                    className="h-9 rounded-[var(--radius-control)] border border-border-strong bg-surface px-3 text-[13px] text-primary focus:border-brand-accent"
                  >
                    {tokenProfiles.map((profile) => (
                      <option key={profile.profileName} value={profile.profileName}>
                        {profile.profileName} (DPAPI)
                      </option>
                    ))}
                  </select>
                </div>

                <div className="grid grid-cols-1 gap-2 border-t border-border-subtle pt-3 sm:grid-cols-[1fr_1.4fr_auto] sm:items-end">
                  <div className="flex flex-col">
                    <label
                      htmlFor={tokenProfileInputId}
                      className="mb-1 text-xs font-medium text-muted"
                    >
                      {t('network.tunnels.newTokenProfileLabel')}
                    </label>
                    <input
                      id={tokenProfileInputId}
                      type="text"
                      value={newProfileName}
                      autoComplete="off"
                      autoCorrect="off"
                      autoCapitalize="none"
                      spellCheck={false}
                      placeholder={t('network.tunnels.newTokenProfilePlaceholder')}
                      data-testid="tunnel-new-profile-input"
                      onChange={(event) => setNewProfileName(event.target.value)}
                      className="h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                    />
                  </div>

                  <div className="flex flex-col">
                    <label
                      htmlFor={tokenSecretInputId}
                      className="mb-1 text-xs font-medium text-muted"
                    >
                      {t('network.tunnels.newTokenSecretLabel')}
                    </label>
                    <div className="flex items-center gap-1">
                      <input
                        id={tokenSecretInputId}
                        type={showTokenSecret ? 'text' : 'password'}
                        dir="ltr"
                        value={newTokenSecret}
                        autoComplete="new-password"
                        spellCheck={false}
                        placeholder={t('network.tunnels.newTokenSecretPlaceholder')}
                        data-testid="tunnel-new-token-input"
                        onChange={(event) => setNewTokenSecret(event.target.value)}
                        className="font-mono-ops h-8 min-w-0 flex-1 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                      />
                      <Button
                        type="button"
                        variant="outline"
                        size="icon"
                        aria-pressed={showTokenSecret}
                        aria-label={
                          showTokenSecret
                            ? t('network.tunnels.hideToken')
                            : t('network.tunnels.showToken')
                        }
                        onClick={() => setShowTokenSecret((prev) => !prev)}
                      >
                        {showTokenSecret ? (
                          <EyeOff className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        ) : (
                          <Eye className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        )}
                      </Button>
                    </div>
                  </div>

                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={savingToken || !newProfileName.trim() || !newTokenSecret.trim()}
                    data-testid="tunnel-save-token-btn"
                    onClick={() => {
                      void handleSaveToken();
                    }}
                  >
                    {savingToken
                      ? t('network.tunnels.savingToken')
                      : t('network.tunnels.saveTokenBtn')}
                  </Button>
                </div>
              </div>
            )}

            {/* Hard Database Port Block Banner */}
            {blockedByDbPort && exposure ? (
              <AlertBanner
                tone="error"
                code={`PORT :${exposure.targetPort}`}
                title={t('network.tunnels.dbPortBlockedTitle')}
                description={
                  exposure.blockedReason ??
                  t('network.tunnels.dbPortBlockedDesc', { port: exposure.targetPort })
                }
                data-testid="tunnel-db-port-blocked-banner"
              />
            ) : null}

            {/* APP_DEBUG=true Public Exposure Guard Banner with Mandatory Acknowledgment */}
            {requiresDebugAck && exposure ? (
              <AlertBanner
                tone="warning"
                code="APP_DEBUG=true"
                title={t('network.tunnels.appDebugTitle')}
                description={t('network.tunnels.appDebugDesc', {
                  target: exposure.siteDomain ?? exposure.localUrl,
                })}
                data-testid="tunnel-app-debug-warning-banner"
              >
                <div className="mt-2 flex items-start gap-2 pt-1">
                  <input
                    id={appDebugAckId}
                    type="checkbox"
                    checked={acknowledgeAppDebug}
                    data-testid="tunnel-app-debug-ack-checkbox"
                    onChange={(event) => setAcknowledgeAppDebug(event.target.checked)}
                    className="mt-0.5 h-4 w-4 shrink-0 cursor-pointer accent-[var(--brand-cta-fill)]"
                  />
                  <label
                    htmlFor={appDebugAckId}
                    className="cursor-pointer text-xs leading-4 font-medium text-primary"
                  >
                    {t('network.tunnels.appDebugAckLabel')}
                  </label>
                </div>
              </AlertBanner>
            ) : null}

            <div className="flex flex-wrap items-center justify-end gap-2 border-t border-border-subtle pt-3">
              <Button
                type="submit"
                variant="primary"
                disabled={startDisabled}
                data-testid="tunnel-start-btn"
              >
                <Play className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>
                  {starting
                    ? t('network.tunnels.startingTunnel')
                    : t('network.tunnels.startTunnelBtn')}
                </span>
              </Button>
            </div>
          </form>
        </section>

        {/* Mobile Device QR Share Card (Print-Safe .myenv-qr-frame Invariant) */}
        <section
          data-testid="tunnel-qr-card"
          className="flex flex-col justify-between gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
        >
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <QrCode
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.tunnels.qrTitle')}
              </h3>
            </div>
            <p className="text-xs leading-4 text-muted">
              {t('network.tunnels.qrSubtitle')}
            </p>
          </div>

          <div className="flex flex-col items-center justify-center gap-3 py-2">
            {selectedPublicUrl && qrDataUri ? (
              <>
                {/* Invariant: ALWAYS dark #0F1729 on #FFFFFF + 12px quiet zone in Light & Dark */}
                <div className="myenv-qr-frame" data-testid="tunnel-qr-frame">
                  <img
                    src={qrDataUri}
                    alt={t('network.tunnels.qrAlt', { url: selectedPublicUrl })}
                    width={160}
                    height={160}
                    data-testid="tunnel-qr-image"
                    className="block h-[160px] w-[160px]"
                  />
                </div>
                <MonoChip emphasis="primary" className="max-w-full truncate">
                  {selectedPublicUrl}
                </MonoChip>
              </>
            ) : (
              <div
                data-testid="tunnel-qr-empty"
                className="flex h-[184px] w-full flex-col items-center justify-center gap-2 rounded-[var(--radius-control)] border border-dashed border-border-strong bg-canvas p-4 text-center"
              >
                <QrCode className="h-6 w-6 text-muted" strokeWidth={1.5} aria-hidden="true" />
                <p className="max-w-[28ch] text-xs leading-4 text-muted">
                  {t('network.tunnels.qrEmpty')}
                </p>
              </div>
            )}
          </div>

          <p className="border-t border-border-subtle pt-2.5 text-xs leading-4 text-muted">
            {t('network.tunnels.qrInvariantNote')}
          </p>
        </section>
      </div>

      {/* Row 2: Active Tunnels List + Global Kill-Switch (Stop all tunnels) */}
      <section
        data-testid="tunnel-active-list-section"
        className="space-y-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2">
            <Radio
              className="h-4 w-4 text-running-text"
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
              {t('network.tunnels.activeListTitle')}
            </h3>
            <Badge tone={activeTunnelsCount > 0 ? 'running' : 'neutral'}>
              {t('network.activeTunnelsBadge', { count: activeTunnelsCount })}
            </Badge>
            {/* Dedicated live region outside copy buttons for screen readers */}
            <span
              role="status"
              aria-live="polite"
              data-testid="tunnel-copy-status"
              className={[
                'text-xs font-medium text-running-text transition-opacity duration-150',
                copyStatusText ? 'opacity-100' : 'opacity-0',
              ].join(' ')}
            >
              {copyStatusText}
            </span>
          </div>

          <Button
            variant="destructive"
            size="sm"
            disabled={stoppingAll || activeTunnelsCount === 0}
            data-testid="tunnel-stop-all-btn"
            onClick={() => {
              void handleStopAllTunnels();
            }}
          >
            <OctagonAlert className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            <span>
              {stoppingAll
                ? t('network.tunnels.stoppingAll')
                : t('network.tunnels.stopAllBtn')}
            </span>
          </Button>
        </div>

        {tunnels.length === 0 ? (
          <div
            data-testid="tunnels-empty-state"
            className="flex flex-col items-center justify-center gap-1.5 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-6 text-center"
          >
            <p className="text-[13px] font-semibold text-primary">
              {t('network.tunnels.emptyTunnelsTitle')}
            </p>
            <p className="max-w-[54ch] text-xs leading-4 text-muted">
              {t('network.tunnels.emptyTunnelsDesc')}
            </p>
          </div>
        ) : (
          <div className="space-y-2">
            {tunnels.map((session) => {
              const isSelected = selectedTunnel?.id === session.id;
              const isActive =
                session.state === 'active' || session.state === 'starting';
              const isCopied = copiedTunnelId === session.id;

              return (
                <div
                  key={session.id}
                  data-testid={`tunnel-session-${session.id}`}
                  className={[
                    'flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-control)] border p-3 transition-colors duration-150',
                    isSelected
                      ? 'border-brand-accent bg-brand-wash'
                      : 'border-border-subtle bg-canvas',
                  ].join(' ')}
                >
                  <button
                    type="button"
                    onClick={() => setSelectedTunnelId(session.id)}
                    className="flex min-w-0 flex-1 flex-col items-start gap-1 text-start cursor-pointer"
                  >
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge tone={tunnelStateTone(session.state)}>
                        {session.state}
                      </Badge>
                      <Badge tone="info" dot={false}>
                        {session.mode === 'quick'
                          ? t('network.tunnels.modeQuick')
                          : t('network.tunnels.modeNamed')}
                      </Badge>
                      {session.appDebugWarning ? (
                        <Badge tone="warning" dot={false}>
                          <ShieldAlert
                            className="me-1 inline h-3 w-3"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                          {t('network.tunnels.appDebugBadge')}
                        </Badge>
                      ) : null}
                      {session.pid ? <MonoChip>PID {session.pid}</MonoChip> : null}
                      <MonoChip>
                        {t('network.tunnels.expiresLabel')}:{' '}
                        {formatExpiryTime(
                          session.expiresAtUtc,
                          t('network.tunnels.manualExpiry'),
                        )}
                      </MonoChip>
                    </div>

                    <div className="flex flex-wrap items-center gap-2 text-xs">
                      {session.publicUrl ? (
                        <span className="font-mono-ops font-semibold text-brand-text">
                          <bdi dir="ltr">{session.publicUrl}</bdi>
                        </span>
                      ) : null}
                      <span className="text-muted">
                        <bdi dir="ltr">{session.localUrl}</bdi>
                      </span>
                    </div>
                  </button>

                  <div className="flex shrink-0 items-center gap-1.5">
                    {session.publicUrl ? (
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        data-copied={isCopied ? '' : undefined}
                        aria-label={t('network.tunnels.copyUrlAria', {
                          url: session.publicUrl,
                        })}
                        data-testid={`tunnel-copy-btn-${session.id}`}
                        onClick={() => {
                          if (session.publicUrl) {
                            void handleCopyPublicUrl(session.id, session.publicUrl);
                          }
                        }}
                      >
                        {isCopied ? (
                          <Check
                            className="h-3.5 w-3.5 text-running-text"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                        ) : (
                          <Copy
                            className="h-3.5 w-3.5"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                        )}
                        <span>
                          {isCopied
                            ? t('network.tunnels.copiedFeedback')
                            : t('network.tunnels.copyUrlBtn')}
                        </span>
                      </Button>
                    ) : null}

                    {isActive ? (
                      <Button
                        type="button"
                        variant="destructive"
                        size="sm"
                        disabled={stoppingId === session.id}
                        data-testid={`tunnel-stop-btn-${session.id}`}
                        onClick={() => {
                          void handleStopTunnel(session);
                        }}
                      >
                        <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('network.tunnels.stopBtn')}</span>
                      </Button>
                    ) : null}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </section>

      {/* Row 3: Live TUNNEL STREAM Console (CodeWellDark) */}
      <CodeWellDark
        title={
          selectedTunnel
            ? `${t('network.tunnels.streamTitle')} · ${selectedTunnel.siteDomain ?? selectedTunnel.localUrl}`
            : t('network.tunnels.streamTitle')
        }
        headerRight={
          <div className="flex items-center gap-2">
            {selectedTunnel ? <MonoChip>{selectedTunnel.id}</MonoChip> : null}
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={streamLines.length === 0}
              onClick={() => setStreamLines([])}
            >
              <Trash2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('network.tunnels.streamClear')}</span>
            </Button>
          </div>
        }
        data-testid="tunnel-stream-console"
      >
        {streamLines.length === 0 ? (
          <p className="text-xs text-muted">{t('network.tunnels.streamEmpty')}</p>
        ) : (
          <div className="max-h-[220px] space-y-1 overflow-y-auto">
            {streamLines.map((ev, index) => (
              <div
                key={`${ev.sessionId}-${index}`}
                className={[
                  'whitespace-pre-wrap break-all',
                  ev.stream === 'stderr'
                    ? 'text-warning-text'
                    : ev.stream === 'system'
                      ? 'text-info-text'
                      : 'text-primary',
                ].join(' ')}
              >
                <bdi dir="ltr">{ev.line}</bdi>
              </div>
            ))}
          </div>
        )}
      </CodeWellDark>
    </div>
  );
}
