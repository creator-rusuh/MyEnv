import { useMemo, useState } from 'react';
import { Badge } from '@/components/ui/Badge';
import { MonoChip } from '@/components/ui/MonoChip';
import { Tabs, type TabItem } from '@/components/ui/Tabs';
import { VendorTile } from '@/components/ui/VendorTile';
import { HostsDnsTab } from '@/features/network/HostsDnsTab';
import { ProxyCaTab } from '@/features/network/ProxyCaTab';
import { TunnelsTab } from '@/features/network/TunnelsTab';
import { useI18n } from '@/lib/useI18n';

export type NetworkHubTabId = 'tunnels' | 'hosts-dns' | 'proxy-ca';

export function NetworkPage() {
  const { t } = useI18n();
  const [activeTab, setActiveTab] = useState<NetworkHubTabId>('tunnels');
  const [activeTunnelsCount, setActiveTunnelsCount] = useState<number>(0);

  const tabItems: TabItem[] = useMemo(
    () => [
      {
        id: 'tunnels',
        label: t('network.tabs.tunnels'),
        badge:
          activeTunnelsCount > 0 ? <MonoChip>{activeTunnelsCount}</MonoChip> : undefined,
      },
      {
        id: 'hosts-dns',
        label: t('network.tabs.hostsDns'),
      },
      {
        id: 'proxy-ca',
        label: t('network.tabs.proxyCa'),
      },
    ],
    [activeTunnelsCount, t],
  );

  return (
    <div
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
      data-testid="network-page"
    >
      {/* Unified Network Hub Header (Sole Owner — Zero Duplication in Settings) */}
      <section className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('network.title')}
              </h2>
              <Badge tone="info" dot={false}>
                {t('network.singleOwnerBadge')}
              </Badge>
              <Badge
                tone={activeTunnelsCount > 0 ? 'running' : 'neutral'}
                data-testid="network-active-tunnels-badge"
              >
                {t('network.activeTunnelsBadge', { count: activeTunnelsCount })}
              </Badge>
            </div>
            <p className="max-w-[78ch] text-xs leading-4 text-muted">
              {t('network.subtitle')}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <VendorTile vendor="cloudflare" size={32} />
            <VendorTile vendor="dns" size={32} />
            <VendorTile vendor="proxy" size={32} />
            <VendorTile vendor="localca" size={32} />
          </div>
        </div>

        <Tabs
          items={tabItems}
          value={activeTab}
          onValueChange={(id) => setActiveTab(id as NetworkHubTabId)}
          ariaLabel={t('network.tabsLabel')}
          idPrefix="network-tab"
        />
      </section>

      {/* Active Tab Panel */}
      {activeTab === 'tunnels' ? (
        <div role="tabpanel" aria-labelledby="network-tab-tunnels">
          <TunnelsTab onActiveCountChange={setActiveTunnelsCount} />
        </div>
      ) : null}

      {activeTab === 'hosts-dns' ? (
        <div role="tabpanel" aria-labelledby="network-tab-hosts-dns">
          <HostsDnsTab />
        </div>
      ) : null}

      {activeTab === 'proxy-ca' ? (
        <div role="tabpanel" aria-labelledby="network-tab-proxy-ca">
          <ProxyCaTab />
        </div>
      ) : null}
    </div>
  );
}
