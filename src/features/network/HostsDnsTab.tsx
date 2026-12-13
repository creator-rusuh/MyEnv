import {
  useCallback,
  useEffect,
  useId,
  useState,
  type ChangeEvent,
  type FormEvent,
} from 'react';
import {
  Check,
  Download,
  FileCode2,
  Globe,
  Network,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  ShieldCheck,
  Trash2,
  Upload,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import { listHostsDocument } from '@/lib/phase1Ipc';
import {
  networkApplyHostsProfile,
  networkDeleteHostsProfile,
  networkDnsStatus,
  networkFlushDns,
  networkListHostsProfiles,
  networkRestoreNicDns,
  networkSaveHostsEntries,
  networkSaveHostsProfile,
  networkToggleLocalDns,
  type DnsQueryLogEntry,
  type EmbeddedDnsStatus,
  type HostsEntryPair,
  type HostsProfileRecord,
} from '@/lib/phase4Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

interface EditableHostRow {
  rowId: string;
  ip: string;
  hostname: string;
}

const IPV4_OR_IPV6_RE = /^(?:\d{1,3}(?:\.\d{1,3}){3}|[0-9a-fA-F:]+)$/;
const HOSTNAME_RE = /^[a-zA-Z0-9](?:[a-zA-Z0-9.-]*[a-zA-Z0-9])?$/;

let hostRowSeq = 0;
function toEditableRows(entries: readonly HostsEntryPair[]): EditableHostRow[] {
  return entries.map((entry) => {
    hostRowSeq += 1;
    return {
      rowId: `host-row-${hostRowSeq}`,
      ip: entry.ip,
      hostname: entry.hostname,
    };
  });
}

function isValidHostPair(ip: string, hostname: string): boolean {
  const cleanIp = ip.trim();
  const cleanHost = hostname.trim();
  if (!cleanIp || !cleanHost) return false;
  if (/[\s\r\n\0#]/.test(cleanIp) || /[\s\r\n\0#]/.test(cleanHost)) return false;
  return IPV4_OR_IPV6_RE.test(cleanIp) && HOSTNAME_RE.test(cleanHost);
}

function validateImportedProfileJson(
  rawJson: string,
):
  | {
      ok: true;
      data: {
        name: string;
        description: string;
        managedEntries: HostsEntryPair[];
        customEntries: HostsEntryPair[];
      };
    }
  | { ok: false; reason: 'json' | 'schema' } {
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    return { ok: false, reason: 'json' };
  }

  if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
    return { ok: false, reason: 'json' };
  }

  const record = parsed as Record<string, unknown>;
  if (!Array.isArray(record.managedEntries)) {
    return { ok: false, reason: 'json' };
  }
  const rawCustom = record.customEntries === undefined ? [] : record.customEntries;
  if (!Array.isArray(rawCustom)) {
    return { ok: false, reason: 'schema' };
  }

  const normalizeArray = (list: unknown[]): HostsEntryPair[] | null => {
    const out: HostsEntryPair[] = [];
    for (const item of list) {
      if (typeof item !== 'object' || item === null || Array.isArray(item)) {
        return null;
      }
      const entry = item as Record<string, unknown>;
      if (typeof entry.ip !== 'string' || typeof entry.hostname !== 'string') {
        return null;
      }
      if (!isValidHostPair(entry.ip, entry.hostname)) {
        return null;
      }
      out.push({
        ip: entry.ip.trim(),
        hostname: entry.hostname.trim().toLowerCase(),
      });
    }
    return out;
  };

  const managedEntries = normalizeArray(record.managedEntries);
  const customEntries = normalizeArray(rawCustom);
  if (!managedEntries || !customEntries) {
    return { ok: false, reason: 'schema' };
  }

  const name =
    typeof record.name === 'string' && record.name.trim().length > 0
      ? record.name.trim()
      : 'Imported hosts profile';
  const description =
    typeof record.description === 'string' ? record.description.trim() : '';

  return {
    ok: true,
    data: {
      name,
      description,
      managedEntries,
      customEntries,
    },
  };
}

function downloadJsonFile(filename: string, payload: unknown): void {
  if (typeof document === 'undefined' || typeof URL === 'undefined') return;
  const blob = new Blob([JSON.stringify(payload, null, 2)], {
    type: 'application/json;charset=utf-8',
  });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function querySourceTone(source: DnsQueryLogEntry['source']): BadgeTone {
  if (source === 'wildcard_local') return 'running';
  if (source === 'nxdomain') return 'warning';
  return 'error';
}

function formatUtcShort(iso: string | null | undefined): string {
  if (!iso) return '';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleTimeString([], {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

export function HostsDnsTab() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  const managedCaptionId = useId();
  const customCaptionId = useId();
  const nicCaptionId = useId();
  const profileNameId = useId();
  const profileDescId = useId();
  const importFileId = useId();
  const importTextId = useId();
  const dnsTldInputId = useId();

  // Hosts document state
  const [managedRows, setManagedRows] = useState<EditableHostRow[]>([]);
  const [customRows, setCustomRows] = useState<EditableHostRow[]>([]);
  const [rawLineCount, setRawLineCount] = useState(0);
  const [writeHostsEnabled, setWriteHostsEnabled] = useState(true);
  const [includeIpv6Loopback, setIncludeIpv6Loopback] = useState(false);
  const [pendingElevation, setPendingElevation] = useState(false);

  // Inline add rows
  const [newManagedIp, setNewManagedIp] = useState('127.0.0.1');
  const [newManagedHost, setNewManagedHost] = useState('');
  const [managedFormError, setManagedFormError] = useState<string | null>(null);

  const [newCustomIp, setNewCustomIp] = useState('127.0.0.1');
  const [newCustomHost, setNewCustomHost] = useState('');
  const [customFormError, setCustomFormError] = useState<string | null>(null);

  const [savingHosts, setSavingHosts] = useState(false);
  const [flushingDns, setFlushingDns] = useState(false);

  // Profiles state
  const [profiles, setProfiles] = useState<HostsProfileRecord[]>([]);
  const [profileName, setProfileName] = useState('');
  const [profileDesc, setProfileDesc] = useState('');
  const [savingProfile, setSavingProfile] = useState(false);
  const [busyProfileId, setBusyProfileId] = useState<string | null>(null);

  // JSON import state
  const [importOpen, setImportOpen] = useState(false);
  const [importText, setImportText] = useState('');
  const [importError, setImportError] = useState<string | null>(null);

  // Local Wildcard DNS :53 state
  const [dnsStatus, setDnsStatus] = useState<EmbeddedDnsStatus | null>(null);
  const [dnsTldDraft, setDnsTldDraft] = useState('test');
  const [togglingDns, setTogglingDns] = useState(false);
  const [restoringNic, setRestoringNic] = useState(false);

  // Parallel initial fetch (zero waterfalls)
  useEffect(() => {
    let active = true;
    void Promise.all([
      listHostsDocument(),
      networkListHostsProfiles(),
      networkDnsStatus(),
    ]).then(([hostsRes, profilesRes, dnsRes]) => {
      if (!active) return;
      if (hostsRes.ok) {
        setManagedRows(toEditableRows(hostsRes.data.managedEntries));
        setCustomRows(toEditableRows(hostsRes.data.customEntries));
        setRawLineCount(hostsRes.data.rawLineCount);
      }
      if (profilesRes.ok) {
        setProfiles(profilesRes.data);
      }
      if (dnsRes.ok) {
        setDnsStatus(dnsRes.data);
        setDnsTldDraft(dnsRes.data.tld);
      }
    });

    return () => {
      active = false;
    };
  }, []);

  const currentManagedPairs = (): HostsEntryPair[] =>
    managedRows
      .map((row) => ({ ip: row.ip.trim(), hostname: row.hostname.trim().toLowerCase() }))
      .filter((entry) => entry.ip.length > 0 && entry.hostname.length > 0);

  const currentCustomPairs = (): HostsEntryPair[] =>
    customRows
      .map((row) => ({ ip: row.ip.trim(), hostname: row.hostname.trim().toLowerCase() }))
      .filter((entry) => entry.ip.length > 0 && entry.hostname.length > 0);

  const handleAddManagedRow = (event: FormEvent) => {
    event.preventDefault();
    if (!isValidHostPair(newManagedIp, newManagedHost)) {
      setManagedFormError(t('network.hostsDns.errInvalidEntry'));
      return;
    }
    setManagedFormError(null);
    setManagedRows((prev) => [
      ...prev,
      ...toEditableRows([
        {
          ip: newManagedIp.trim(),
          hostname: newManagedHost.trim().toLowerCase(),
        },
      ]),
    ]);
    setNewManagedHost('');
  };

  const handleAddCustomRow = (event: FormEvent) => {
    event.preventDefault();
    if (!isValidHostPair(newCustomIp, newCustomHost)) {
      setCustomFormError(t('network.hostsDns.errInvalidEntry'));
      return;
    }
    setCustomFormError(null);
    setCustomRows((prev) => [
      ...prev,
      ...toEditableRows([
        {
          ip: newCustomIp.trim(),
          hostname: newCustomHost.trim().toLowerCase(),
        },
      ]),
    ]);
    setNewCustomHost('');
  };

  const handleSaveHosts = useCallback(async () => {
    setSavingHosts(true);
    const res = await networkSaveHostsEntries({
      managedEntries: currentManagedPairs(),
      customEntries: currentCustomPairs(),
      includeIpv6Loopback,
      writeHostsEnabled,
    });
    setSavingHosts(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setManagedRows(toEditableRows(res.data.document.managedEntries));
    setCustomRows(toEditableRows(res.data.document.customEntries));
    setRawLineCount(res.data.document.rawLineCount);
    setPendingElevation(res.data.pendingElevation);

    addToast({
      tone: 'success',
      title: t('network.hostsDns.savedToastTitle'),
      description: res.data.message,
    });
  }, [managedRows, customRows, includeIpv6Loopback, writeHostsEnabled, addToast, t]);

  const handleFlushDns = useCallback(async () => {
    setFlushingDns(true);
    const res = await networkFlushDns();
    setFlushingDns(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    addToast({
      tone: 'success',
      title: t('network.hostsDns.flushSuccessTitle'),
      description: res.data.message,
    });
  }, [addToast, t]);

  const handleSaveProfile = async (event: FormEvent) => {
    event.preventDefault();
    const cleanName = profileName.trim();
    if (!cleanName) return;

    setSavingProfile(true);
    const managedEntries = currentManagedPairs();
    const customEntries = currentCustomPairs();
    const res = await networkSaveHostsProfile({
      name: cleanName,
      description: profileDesc.trim(),
      managedEntries,
      customEntries,
    });
    setSavingProfile(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setProfiles((prev) => [
      res.data,
      ...prev.filter((item) => item.id !== res.data.id),
    ]);
    setProfileName('');
    setProfileDesc('');
    addToast({
      tone: 'success',
      title: t('network.hostsDns.profileSavedTitle'),
      description: t('network.hostsDns.profileSavedDesc', {
        name: res.data.name,
        count: res.data.managedEntries.length,
      }),
    });
  };

  const handleApplyProfile = useCallback(
    async (profile: HostsProfileRecord) => {
      setBusyProfileId(profile.id);
      const res = await networkApplyHostsProfile(profile.id);
      setBusyProfileId(null);

      if (!res.ok) {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }

      setManagedRows(toEditableRows(res.data.document.managedEntries));
      setCustomRows(toEditableRows(res.data.document.customEntries));
      setRawLineCount(res.data.document.rawLineCount);
      setPendingElevation(res.data.pendingElevation);
      addToast({
        tone: 'success',
        title: t('network.hostsDns.profileAppliedTitle'),
        description: res.data.message,
      });
    },
    [addToast, t],
  );

  const handleDeleteProfile = useCallback(
    async (profile: HostsProfileRecord) => {
      setBusyProfileId(profile.id);
      const res = await networkDeleteHostsProfile(profile.id);
      setBusyProfileId(null);

      if (!res.ok) {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }

      setProfiles((prev) => prev.filter((item) => item.id !== profile.id));
      addToast({
        tone: 'success',
        title: t('network.hostsDns.profileDeletedTitle'),
        description: profile.name,
      });
    },
    [addToast, t],
  );

  const handleExportProfile = (
    name: string,
    description: string,
    managedEntries: HostsEntryPair[],
    customEntries: HostsEntryPair[],
  ) => {
    const slug = name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '');
    downloadJsonFile(`myenv-hosts-${slug || 'profile'}.json`, {
      schemaVersion: 1,
      name,
      description,
      managedEntries,
      customEntries,
    });
    addToast({
      tone: 'success',
      title: t('network.hostsDns.profileExportedTitle'),
      description: t('network.hostsDns.profileExportedDesc', { name }),
    });
  };

  const handleImportFileChange = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setImportText(reader.result);
        setImportError(null);
      }
    };
    reader.readAsText(file);
  };

  const handleConfirmImport = async (event: FormEvent) => {
    event.preventDefault();
    const validated = validateImportedProfileJson(importText);
    if (!validated.ok) {
      setImportError(
        validated.reason === 'json'
          ? t('network.hostsDns.errImportInvalidJson')
          : t('network.hostsDns.errImportInvalidSchema'),
      );
      return;
    }

    setImportError(null);
    setSavingProfile(true);
    const res = await networkSaveHostsProfile(validated.data);
    setSavingProfile(false);

    if (!res.ok) {
      setImportError(res.error.message);
      return;
    }

    setProfiles((prev) => [res.data, ...prev]);
    setImportText('');
    setImportOpen(false);
    addToast({
      tone: 'success',
      title: t('network.hostsDns.profileSavedTitle'),
      description: t('network.hostsDns.profileSavedDesc', {
        name: res.data.name,
        count: res.data.managedEntries.length,
      }),
    });
  };

  const handleToggleLocalDns = useCallback(
    async (nextEnabled: boolean) => {
      setTogglingDns(true);
      const cleanTld = dnsTldDraft.trim().replace(/^\.+/, '') || 'test';
      const res = await networkToggleLocalDns(nextEnabled, cleanTld, dnsStatus?.port ?? 53);
      setTogglingDns(false);

      if (!res.ok) {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }

      setDnsStatus(res.data);
      setDnsTldDraft(res.data.tld);
      addToast({
        tone: 'success',
        title: t('network.hostsDns.dnsToggledTitle'),
        description: res.data.running
          ? `*.${res.data.tld} (${res.data.bindAddr}:${res.data.port})`
          : t('network.hostsDns.nicRestoredDesc'),
      });
    },
    [dnsTldDraft, dnsStatus?.port, addToast, t],
  );

  const handleRestoreNicDns = useCallback(async () => {
    setRestoringNic(true);
    const res = await networkRestoreNicDns();
    setRestoringNic(false);

    if (!res.ok) {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
      return;
    }

    setDnsStatus(res.data);
    addToast({
      tone: 'success',
      title: t('network.hostsDns.nicRestoredTitle'),
      description: t('network.hostsDns.nicRestoredDesc'),
    });
  }, [addToast, t]);

  return (
    <div className="space-y-4" data-testid="network-hosts-dns-tab">
      {/* Section 1: Visual Windows Hosts Editor */}
      <section
        data-testid="hosts-editor-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <FileCode2
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.hostsDns.editorTitle')}
              </h3>
              <MonoChip>C:\Windows\System32\drivers\etc\hosts</MonoChip>
              <Badge tone="neutral" dot={false}>
                {t('network.hostsDns.rawLinesBadge', { count: rawLineCount })}
              </Badge>
            </div>
            <p className="max-w-[74ch] text-xs leading-4 text-muted">
              {t('network.hostsDns.editorSubtitle')}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={flushingDns}
              data-testid="hosts-flush-dns-btn"
              onClick={() => {
                void handleFlushDns();
              }}
            >
              <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {flushingDns
                  ? t('network.hostsDns.flushingDns')
                  : t('network.hostsDns.flushDnsBtn')}
              </span>
            </Button>

            <Button
              type="button"
              variant="primary"
              size="sm"
              disabled={savingHosts}
              data-testid="hosts-save-btn"
              onClick={() => {
                void handleSaveHosts();
              }}
            >
              <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {savingHosts
                  ? t('network.hostsDns.savingHosts')
                  : t('network.hostsDns.saveHostsBtn')}
              </span>
            </Button>
          </div>
        </div>

        {pendingElevation ? (
          <AlertBanner
            tone="warning"
            code="HELPER_UAC"
            title={t('network.hostsDns.elevationNoticeTitle')}
            description={t('network.hostsDns.elevationNoticeDesc')}
            data-testid="hosts-pending-elevation-banner"
          />
        ) : null}

        {/* Write Hosts & IPv6 (::1) Switches */}
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas px-3 py-2.5">
            <div className="min-w-0">
              <p className="text-[13px] font-semibold text-primary">
                {t('network.hostsDns.writeHostsLabel')}
              </p>
              <p className="text-xs leading-4 text-muted">
                {t('network.hostsDns.writeHostsDesc')}
              </p>
            </div>
            <Switch
              accent="brand"
              checked={writeHostsEnabled}
              onCheckedChange={setWriteHostsEnabled}
              label={t('network.hostsDns.writeHostsLabel')}
              data-testid="hosts-write-switch"
            />
          </div>

          <div className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas px-3 py-2.5">
            <div className="min-w-0">
              <p className="text-[13px] font-semibold text-primary">
                {t('network.hostsDns.ipv6Label')}
              </p>
              <p className="text-xs leading-4 text-muted">
                {t('network.hostsDns.ipv6Desc')}
              </p>
            </div>
            <Switch
              accent="brand"
              checked={includeIpv6Loopback}
              onCheckedChange={setIncludeIpv6Loopback}
              label={t('network.hostsDns.ipv6Label')}
              data-testid="hosts-ipv6-switch"
            />
          </div>
        </div>

        {/* Strictly Separated Managed Block vs Custom User Entries */}
        <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
          {/* # BEGIN MYENV MANAGED Block */}
          <div
            data-testid="hosts-managed-block"
            className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-brand-border bg-canvas p-3"
          >
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-mono-ops text-xs font-semibold text-primary">
                  <bdi dir="ltr">{t('network.hostsDns.managedBlockTitle')}</bdi>
                </span>
                <Badge tone="info" dot={false}>
                  {t('network.hostsDns.managedBlockBadge', {
                    count: managedRows.length,
                  })}
                </Badge>
              </div>

              <div
                tabIndex={0}
                role="region"
                aria-labelledby={managedCaptionId}
                className="overflow-x-auto rounded-[var(--radius-control)] border border-border-subtle bg-surface"
              >
                <table className="w-full border-collapse text-start text-xs">
                  <caption id={managedCaptionId} className="sr-only">
                    {t('network.hostsDns.managedTableCaption')}
                  </caption>
                  <thead>
                    <tr className="border-b border-border-subtle bg-sidebar text-muted">
                      <th scope="col" className="px-2.5 py-2 text-start font-medium">
                        {t('network.hostsDns.colIp')}
                      </th>
                      <th scope="col" className="px-2.5 py-2 text-start font-medium">
                        {t('network.hostsDns.colHostname')}
                      </th>
                      <th scope="col" className="w-12 px-2.5 py-2 text-end font-medium">
                        {t('network.hostsDns.colActions')}
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border-subtle">
                    {managedRows.length === 0 ? (
                      <tr>
                        <td colSpan={3} className="px-3 py-4 text-center text-muted">
                          {t('network.hostsDns.emptyManaged')}
                        </td>
                      </tr>
                    ) : (
                      managedRows.map((row, idx) => (
                        <tr
                          key={row.rowId}
                          data-testid={`hosts-managed-row-${idx}`}
                          className="hover:bg-hover/50"
                        >
                          <td className="px-2 py-1.5">
                            <input
                              type="text"
                              dir="ltr"
                              value={row.ip}
                              spellCheck={false}
                              aria-label={t('network.hostsDns.editIpAria', {
                                index: idx + 1,
                              })}
                              onChange={(event) => {
                                const val = event.target.value;
                                setManagedRows((prev) =>
                                  prev.map((item) =>
                                    item.rowId === row.rowId ? { ...item, ip: val } : item,
                                  ),
                                );
                              }}
                              className="font-mono-ops h-7 w-full min-w-[100px] rounded-[var(--radius-chip)] border border-border-strong bg-surface px-2 text-xs text-primary focus:border-brand-accent"
                            />
                          </td>
                          <td className="px-2 py-1.5">
                            <input
                              type="text"
                              dir="ltr"
                              value={row.hostname}
                              spellCheck={false}
                              aria-label={t('network.hostsDns.editHostnameAria', {
                                index: idx + 1,
                              })}
                              onChange={(event) => {
                                const val = event.target.value;
                                setManagedRows((prev) =>
                                  prev.map((item) =>
                                    item.rowId === row.rowId
                                      ? { ...item, hostname: val }
                                      : item,
                                  ),
                                );
                              }}
                              className="font-mono-ops h-7 w-full min-w-[140px] rounded-[var(--radius-chip)] border border-border-strong bg-surface px-2 text-xs text-primary focus:border-brand-accent"
                            />
                          </td>
                          <td className="px-2 py-1.5 text-end">
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              aria-label={t('network.hostsDns.removeEntryAria', {
                                hostname: row.hostname || `#${idx + 1}`,
                              })}
                              onClick={() =>
                                setManagedRows((prev) =>
                                  prev.filter((item) => item.rowId !== row.rowId),
                                )
                              }
                            >
                              <Trash2
                                className="h-3.5 w-3.5"
                                strokeWidth={1.5}
                                aria-hidden="true"
                              />
                            </Button>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>

            <form
              onSubmit={handleAddManagedRow}
              noValidate
              className="space-y-1.5 border-t border-border-subtle pt-2.5"
            >
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  dir="ltr"
                  value={newManagedIp}
                  spellCheck={false}
                  aria-label={t('network.hostsDns.colIp')}
                  placeholder={t('network.hostsDns.ipPlaceholder')}
                  data-testid="hosts-new-managed-ip"
                  onChange={(event) => {
                    setNewManagedIp(event.target.value);
                    if (managedFormError) setManagedFormError(null);
                  }}
                  className="font-mono-ops h-8 w-[124px] rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                />
                <input
                  type="text"
                  dir="ltr"
                  value={newManagedHost}
                  spellCheck={false}
                  aria-label={t('network.hostsDns.colHostname')}
                  placeholder={t('network.hostsDns.hostnamePlaceholder')}
                  data-testid="hosts-new-managed-hostname"
                  onChange={(event) => {
                    setNewManagedHost(event.target.value);
                    if (managedFormError) setManagedFormError(null);
                  }}
                  className="font-mono-ops h-8 min-w-[140px] flex-1 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                />
                <Button
                  type="submit"
                  variant="outline"
                  size="sm"
                  data-testid="hosts-add-managed-btn"
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('network.hostsDns.addEntryBtn')}</span>
                </Button>
              </div>
              {managedFormError ? (
                <p role="alert" className="text-xs font-medium text-error-text">
                  {managedFormError}
                </p>
              ) : null}
            </form>
          </div>

          {/* Custom User Entries */}
          <div
            data-testid="hosts-custom-block"
            className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
          >
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs font-semibold text-primary">
                  {t('network.hostsDns.customBlockTitle')}
                </span>
                <Badge tone="neutral" dot={false}>
                  {t('network.hostsDns.customBlockBadge', { count: customRows.length })}
                </Badge>
              </div>

              <div
                tabIndex={0}
                role="region"
                aria-labelledby={customCaptionId}
                className="overflow-x-auto rounded-[var(--radius-control)] border border-border-subtle bg-surface"
              >
                <table className="w-full border-collapse text-start text-xs">
                  <caption id={customCaptionId} className="sr-only">
                    {t('network.hostsDns.customTableCaption')}
                  </caption>
                  <thead>
                    <tr className="border-b border-border-subtle bg-sidebar text-muted">
                      <th scope="col" className="px-2.5 py-2 text-start font-medium">
                        {t('network.hostsDns.colIp')}
                      </th>
                      <th scope="col" className="px-2.5 py-2 text-start font-medium">
                        {t('network.hostsDns.colHostname')}
                      </th>
                      <th scope="col" className="w-12 px-2.5 py-2 text-end font-medium">
                        {t('network.hostsDns.colActions')}
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border-subtle">
                    {customRows.length === 0 ? (
                      <tr>
                        <td colSpan={3} className="px-3 py-4 text-center text-muted">
                          {t('network.hostsDns.emptyCustom')}
                        </td>
                      </tr>
                    ) : (
                      customRows.map((row, idx) => (
                        <tr
                          key={row.rowId}
                          data-testid={`hosts-custom-row-${idx}`}
                          className="hover:bg-hover/50"
                        >
                          <td className="px-2 py-1.5">
                            <input
                              type="text"
                              dir="ltr"
                              value={row.ip}
                              spellCheck={false}
                              aria-label={t('network.hostsDns.editIpAria', {
                                index: idx + 1,
                              })}
                              onChange={(event) => {
                                const val = event.target.value;
                                setCustomRows((prev) =>
                                  prev.map((item) =>
                                    item.rowId === row.rowId ? { ...item, ip: val } : item,
                                  ),
                                );
                              }}
                              className="font-mono-ops h-7 w-full min-w-[100px] rounded-[var(--radius-chip)] border border-border-strong bg-surface px-2 text-xs text-primary focus:border-brand-accent"
                            />
                          </td>
                          <td className="px-2 py-1.5">
                            <input
                              type="text"
                              dir="ltr"
                              value={row.hostname}
                              spellCheck={false}
                              aria-label={t('network.hostsDns.editHostnameAria', {
                                index: idx + 1,
                              })}
                              onChange={(event) => {
                                const val = event.target.value;
                                setCustomRows((prev) =>
                                  prev.map((item) =>
                                    item.rowId === row.rowId
                                      ? { ...item, hostname: val }
                                      : item,
                                  ),
                                );
                              }}
                              className="font-mono-ops h-7 w-full min-w-[140px] rounded-[var(--radius-chip)] border border-border-strong bg-surface px-2 text-xs text-primary focus:border-brand-accent"
                            />
                          </td>
                          <td className="px-2 py-1.5 text-end">
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              aria-label={t('network.hostsDns.removeEntryAria', {
                                hostname: row.hostname || `#${idx + 1}`,
                              })}
                              onClick={() =>
                                setCustomRows((prev) =>
                                  prev.filter((item) => item.rowId !== row.rowId),
                                )
                              }
                            >
                              <Trash2
                                className="h-3.5 w-3.5"
                                strokeWidth={1.5}
                                aria-hidden="true"
                              />
                            </Button>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>

            <form
              onSubmit={handleAddCustomRow}
              noValidate
              className="space-y-1.5 border-t border-border-subtle pt-2.5"
            >
              <div className="flex flex-wrap items-center gap-2">
                <input
                  type="text"
                  dir="ltr"
                  value={newCustomIp}
                  spellCheck={false}
                  aria-label={t('network.hostsDns.colIp')}
                  placeholder={t('network.hostsDns.ipPlaceholder')}
                  data-testid="hosts-new-custom-ip"
                  onChange={(event) => {
                    setNewCustomIp(event.target.value);
                    if (customFormError) setCustomFormError(null);
                  }}
                  className="font-mono-ops h-8 w-[124px] rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                />
                <input
                  type="text"
                  dir="ltr"
                  value={newCustomHost}
                  spellCheck={false}
                  aria-label={t('network.hostsDns.colHostname')}
                  placeholder={t('network.hostsDns.customHostnamePlaceholder')}
                  data-testid="hosts-new-custom-hostname"
                  onChange={(event) => {
                    setNewCustomHost(event.target.value);
                    if (customFormError) setCustomFormError(null);
                  }}
                  className="font-mono-ops h-8 min-w-[140px] flex-1 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                />
                <Button
                  type="submit"
                  variant="outline"
                  size="sm"
                  data-testid="hosts-add-custom-btn"
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('network.hostsDns.addEntryBtn')}</span>
                </Button>
              </div>
              {customFormError ? (
                <p role="alert" className="text-xs font-medium text-error-text">
                  {customFormError}
                </p>
              ) : null}
            </form>
          </div>
        </div>
      </section>

      {/* Section 2: Hosts Profiles Manager + JSON Export/Import */}
      <section
        data-testid="hosts-profiles-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.hostsDns.profilesTitle')}
              </h3>
              <Badge tone="neutral" dot={false}>
                {t('network.hostsDns.profilesCountBadge', { count: profiles.length })}
              </Badge>
            </div>
            <p className="text-xs leading-4 text-muted">
              {t('network.hostsDns.profilesSubtitle')}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              data-testid="hosts-profile-export-btn"
              onClick={() =>
                handleExportProfile(
                  'active-hosts',
                  'Exported from MyEnv Visual Hosts Editor',
                  currentManagedPairs(),
                  currentCustomPairs(),
                )
              }
            >
              <Download className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('network.hostsDns.exportJsonBtn')}</span>
            </Button>

            <Button
              type="button"
              variant="outline"
              size="sm"
              aria-expanded={importOpen}
              data-testid="hosts-profile-import-toggle-btn"
              onClick={() => {
                setImportOpen((prev) => !prev);
                setImportError(null);
              }}
            >
              <Upload className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {importOpen
                  ? t('network.hostsDns.closeImportBtn')
                  : t('network.hostsDns.importJsonBtn')}
              </span>
            </Button>
          </div>
        </div>

        {/* Inline JSON Import Panel */}
        {importOpen ? (
          <form
            onSubmit={(event) => {
              void handleConfirmImport(event);
            }}
            data-testid="hosts-profile-import-panel"
            className="space-y-3 rounded-[var(--radius-control)] border border-brand-border bg-canvas p-3"
          >
            <p className="text-xs font-semibold text-primary">
              {t('network.hostsDns.importTitle')}
            </p>
            <div className="flex flex-col gap-1.5">
              <label htmlFor={importFileId} className="text-xs font-medium text-muted">
                {t('network.hostsDns.importFileLabel')}
              </label>
              <input
                id={importFileId}
                type="file"
                accept="application/json,.json"
                data-testid="hosts-import-file-input"
                onChange={handleImportFileChange}
                className="text-xs text-primary file:me-3 file:rounded-[var(--radius-control)] file:border file:border-border-strong file:bg-elevated file:px-3 file:py-1 file:text-xs file:font-medium file:text-primary"
              />
            </div>

            <div className="flex flex-col gap-1.5">
              <label htmlFor={importTextId} className="text-xs font-medium text-muted">
                {t('network.hostsDns.importTextareaLabel')}
              </label>
              <textarea
                id={importTextId}
                rows={4}
                dir="ltr"
                value={importText}
                spellCheck={false}
                placeholder={t('network.hostsDns.importPlaceholder')}
                data-testid="hosts-import-textarea"
                onChange={(event) => {
                  setImportText(event.target.value);
                  if (importError) setImportError(null);
                }}
                className="font-mono-ops w-full rounded-[var(--radius-control)] border border-border-strong bg-surface p-2.5 text-xs text-primary focus:border-brand-accent"
              />
            </div>

            {importError ? (
              <p
                role="alert"
                data-testid="hosts-import-error"
                className="text-xs font-medium text-error-text"
              >
                {importError}
              </p>
            ) : null}

            <div className="flex justify-end">
              <Button
                type="submit"
                variant="primary"
                size="sm"
                disabled={savingProfile || !importText.trim()}
                data-testid="hosts-import-confirm-btn"
              >
                <Check className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('network.hostsDns.importConfirmBtn')}</span>
              </Button>
            </div>
          </form>
        ) : null}

        {/* Save current hosts as new profile */}
        <form
          onSubmit={(event) => {
            void handleSaveProfile(event);
          }}
          className="grid grid-cols-1 gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3 sm:grid-cols-[1fr_1.4fr_auto] sm:items-end"
        >
          <div className="flex flex-col">
            <label htmlFor={profileNameId} className="mb-1 text-xs font-medium text-muted">
              {t('network.hostsDns.profileNameLabel')}
            </label>
            <input
              id={profileNameId}
              type="text"
              value={profileName}
              placeholder={t('network.hostsDns.profileNamePlaceholder')}
              data-testid="hosts-profile-name-input"
              onChange={(event) => setProfileName(event.target.value)}
              className="h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
            />
          </div>

          <div className="flex flex-col">
            <label htmlFor={profileDescId} className="mb-1 text-xs font-medium text-muted">
              {t('network.hostsDns.profileDescLabel')}
            </label>
            <input
              id={profileDescId}
              type="text"
              value={profileDesc}
              placeholder={t('network.hostsDns.profileDescPlaceholder')}
              data-testid="hosts-profile-desc-input"
              onChange={(event) => setProfileDesc(event.target.value)}
              className="h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
            />
          </div>

          <Button
            type="submit"
            variant="outline"
            size="sm"
            disabled={savingProfile || !profileName.trim()}
            data-testid="hosts-save-profile-btn"
          >
            <Save className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            <span>
              {savingProfile
                ? t('network.hostsDns.savingProfile')
                : t('network.hostsDns.saveProfileBtn')}
            </span>
          </Button>
        </form>

        {/* Saved profiles grid */}
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {profiles.map((profile) => {
            const busy = busyProfileId === profile.id;
            return (
              <div
                key={profile.id}
                data-testid={`hosts-profile-card-${profile.id}`}
                className="flex flex-col justify-between gap-2.5 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
              >
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <p className="text-[13px] font-semibold text-primary">
                      {profile.name}
                    </p>
                    <div className="flex items-center gap-1.5">
                      <MonoChip>
                        {t('network.hostsDns.managedBlockBadge', {
                          count: profile.managedEntries.length,
                        })}
                      </MonoChip>
                      <MonoChip>
                        {t('network.hostsDns.customBlockBadge', {
                          count: profile.customEntries.length,
                        })}
                      </MonoChip>
                    </div>
                  </div>
                  {profile.description ? (
                    <p className="text-xs leading-4 text-muted">{profile.description}</p>
                  ) : null}
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-2">
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    disabled={busy}
                    data-testid={`hosts-profile-apply-${profile.id}`}
                    onClick={() => {
                      void handleApplyProfile(profile);
                    }}
                  >
                    <Check className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('network.hostsDns.applyProfileBtn')}</span>
                  </Button>

                  <div className="flex items-center gap-1.5">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      disabled={busy}
                      onClick={() =>
                        handleExportProfile(
                          profile.name,
                          profile.description,
                          profile.managedEntries,
                          profile.customEntries,
                        )
                      }
                    >
                      <Download
                        className="h-3.5 w-3.5"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      <span>{t('network.hostsDns.exportProfileBtn')}</span>
                    </Button>
                    <Button
                      type="button"
                      variant="destructive"
                      size="sm"
                      disabled={busy}
                      data-testid={`hosts-profile-delete-${profile.id}`}
                      onClick={() => {
                        void handleDeleteProfile(profile);
                      }}
                    >
                      <Trash2
                        className="h-3.5 w-3.5"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      <span>{t('network.hostsDns.deleteProfileBtn')}</span>
                    </Button>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Section 3: Optional Local Wildcard DNS :53 + NIC Auto-Restore + Live Query Log */}
      <section
        data-testid="local-dns-section"
        className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <Globe
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.hostsDns.dnsTitle')}
              </h3>
              <Badge
                tone={dnsStatus?.running ? 'running' : 'neutral'}
                data-testid="dns-running-badge"
              >
                {dnsStatus?.running
                  ? t('network.hostsDns.dnsRunning')
                  : t('network.hostsDns.dnsStopped')}
              </Badge>
              <Badge tone="info" dot={false} data-testid="dns-precedence-badge">
                {t('network.hostsDns.dnsPrecedenceBadge')}
              </Badge>
            </div>
            <p className="max-w-[74ch] text-xs leading-4 text-muted">
              {t('network.hostsDns.dnsSubtitle', { tld: dnsTldDraft || 'test' })}
            </p>
          </div>

          <div className="flex items-center gap-2.5">
            <span className="text-xs font-medium text-primary">
              {t('network.hostsDns.dnsEnableLabel')}
            </span>
            <Switch
              accent="status"
              checked={Boolean(dnsStatus?.running)}
              disabled={togglingDns}
              onCheckedChange={(checked) => {
                void handleToggleLocalDns(checked);
              }}
              label={t('network.hostsDns.dnsEnableLabel')}
              data-testid="dns-toggle-switch"
            />
          </div>
        </div>

        {/* TLD & Precedence Rule Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3">
          <div className="flex flex-wrap items-center gap-3">
            <div className="flex items-center gap-2">
              <label htmlFor={dnsTldInputId} className="text-xs font-medium text-primary">
                {t('network.hostsDns.dnsTldLabel')}
              </label>
              <input
                id={dnsTldInputId}
                type="text"
                dir="ltr"
                value={dnsTldDraft}
                spellCheck={false}
                placeholder={t('network.hostsDns.dnsTldPlaceholder')}
                data-testid="dns-tld-input"
                onChange={(event) => setDnsTldDraft(event.target.value)}
                className="font-mono-ops h-8 w-[104px] rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
              />
            </div>

            <MonoChip emphasis="primary">
              {dnsStatus ? `${dnsStatus.bindAddr}:${dnsStatus.port}` : '127.0.0.1:53'}
            </MonoChip>
          </div>

          <p className="text-xs leading-4 text-muted">
            {dnsStatus?.precedenceRule ??
              'Windows hosts file entries take precedence over wildcard *.test local DNS responses.'}
          </p>
        </div>

        {/* NIC DNS Health & Auto-Restore Card */}
        <div
          data-testid="nic-dns-card"
          className="space-y-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-2">
              <Network
                className="h-4 w-4 text-brand-accent"
                strokeWidth={1.5}
                aria-hidden="true"
              />
              <p className="text-[13px] font-semibold text-primary">
                {t('network.hostsDns.nicCardTitle')}
              </p>
              <Badge
                tone={dnsStatus?.nicSnapshotArmed ? 'running' : 'neutral'}
                data-testid="dns-nic-snapshot-badge"
              >
                <ShieldCheck
                  className="me-1 inline h-3 w-3"
                  strokeWidth={1.5}
                  aria-hidden="true"
                />
                {dnsStatus?.nicSnapshotArmed
                  ? t('network.hostsDns.nicSnapshotArmed')
                  : t('network.hostsDns.nicSnapshotStandby')}
              </Badge>
              {dnsStatus?.nicSnapshotArmed && dnsStatus.nicSnapshotCapturedAt ? (
                <MonoChip>
                  {t('network.hostsDns.nicSnapshotAt', {
                    time: formatUtcShort(dnsStatus.nicSnapshotCapturedAt),
                  })}
                </MonoChip>
              ) : null}
            </div>

            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={restoringNic}
              data-testid="dns-restore-nic-btn"
              onClick={() => {
                void handleRestoreNicDns();
              }}
            >
              <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>
                {restoringNic
                  ? t('network.hostsDns.restoringNic')
                  : t('network.hostsDns.restoreNicBtn')}
              </span>
            </Button>
          </div>

          <div
            tabIndex={0}
            role="region"
            aria-labelledby={nicCaptionId}
            className="overflow-x-auto rounded-[var(--radius-control)] border border-border-subtle bg-surface"
          >
            <table className="w-full border-collapse text-start text-xs">
              <caption id={nicCaptionId} className="sr-only">
                {t('network.hostsDns.nicTableCaption')}
              </caption>
              <thead>
                <tr className="border-b border-border-subtle bg-sidebar text-muted">
                  <th scope="col" className="px-3 py-2 text-start font-medium">
                    {t('network.hostsDns.colAdapter')}
                  </th>
                  <th scope="col" className="px-3 py-2 text-start font-medium">
                    {t('network.hostsDns.colDnsServers')}
                  </th>
                  <th scope="col" className="px-3 py-2 text-start font-medium">
                    {t('network.hostsDns.colDhcp')}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border-subtle">
                {(dnsStatus?.adapters ?? []).map((adapter) => (
                  <tr
                    key={adapter.interfaceAlias}
                    data-testid={`nic-adapter-row-${adapter.interfaceAlias}`}
                  >
                    <th scope="row" className="px-3 py-2 text-start font-medium text-primary">
                      {adapter.interfaceAlias}
                    </th>
                    <td className="px-3 py-2">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {adapter.ipv4Servers.map((server) => (
                          <MonoChip
                            key={`${adapter.interfaceAlias}-${server}`}
                            emphasis={server === '127.0.0.1' ? 'primary' : 'muted'}
                          >
                            {server}
                          </MonoChip>
                        ))}
                      </div>
                    </td>
                    <td className="px-3 py-2">
                      <Badge tone={adapter.dhcpEnabled ? 'info' : 'neutral'} dot={false}>
                        {adapter.dhcpEnabled
                          ? t('network.hostsDns.dhcpBadge')
                          : t('network.hostsDns.staticBadge')}
                      </Badge>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        {/* Live DNS Query Log (CodeWellDark) */}
        <CodeWellDark
          title={t('network.hostsDns.queryLogTitle')}
          headerRight={
            <MonoChip>
              {t('network.hostsDns.queryCountBadge', {
                count: dnsStatus?.queriesHandled ?? 0,
              })}
            </MonoChip>
          }
          data-testid="dns-query-log-console"
        >
          {!dnsStatus || dnsStatus.recentQueries.length === 0 ? (
            <p className="text-xs text-muted">{t('network.hostsDns.queryLogEmpty')}</p>
          ) : (
            <div className="max-h-[180px] space-y-1.5 overflow-y-auto">
              {dnsStatus.recentQueries.map((entry, idx) => (
                <div
                  key={`${entry.timestampUtc}-${entry.queryName}-${idx}`}
                  className="flex flex-wrap items-center gap-2 text-xs"
                >
                  <span className="text-muted">
                    <bdi dir="ltr">{formatUtcShort(entry.timestampUtc)}</bdi>
                  </span>
                  <MonoChip>{entry.recordType}</MonoChip>
                  <span className="font-semibold text-primary">
                    <bdi dir="ltr">{entry.queryName}</bdi>
                  </span>
                  {entry.resolvedIp ? (
                    <MonoChip emphasis="primary">{entry.resolvedIp}</MonoChip>
                  ) : null}
                  <Badge tone={querySourceTone(entry.source)} dot={false}>
                    {entry.source}
                  </Badge>
                </div>
              ))}
            </div>
          )}
        </CodeWellDark>
      </section>
    </div>
  );
}
