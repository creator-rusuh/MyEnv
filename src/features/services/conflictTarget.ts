import type { ServiceCatalogItem } from '@/lib/phase2Ipc';

const PRIMARY_WEB_SERVERS = ['nginx', 'apache', 'caddy'] as const;

export function resolveConflictTargetService(
  expectedOwnerId: string | null | undefined,
  catalog: readonly ServiceCatalogItem[],
): {
  serviceId: string;
  service: ServiceCatalogItem | undefined;
  version: string;
} {
  const normalizedOwner = expectedOwnerId?.trim() || null;
  const isWebServerGroup =
    normalizedOwner === null ||
    normalizedOwner === 'web_server' ||
    normalizedOwner === 'web_server_primary';

  let targetSvc: ServiceCatalogItem | undefined;

  if (!isWebServerGroup) {
    targetSvc = catalog.find(
      (item) => item.id === normalizedOwner && item.platformSupport.status !== 'unsupported_native',
    );
  }

  if (!targetSvc && (isWebServerGroup || normalizedOwner?.startsWith('web_server'))) {
    const supportedWebServers = PRIMARY_WEB_SERVERS.map((id) =>
      catalog.find(
        (item) => item.id === id && item.platformSupport.status !== 'unsupported_native',
      ),
    ).filter((item): item is ServiceCatalogItem => item !== undefined);

    targetSvc =
      supportedWebServers.find((svc) => svc.runtimeState === 'running') ??
      supportedWebServers.find((svc) => Boolean(svc.activeVersion)) ??
      supportedWebServers.find((svc) => svc.installedVersions.length > 0) ??
      supportedWebServers[0];
  }

  const serviceId =
    targetSvc?.id ??
    (isWebServerGroup || normalizedOwner?.startsWith('web_server')
      ? 'nginx'
      : (normalizedOwner ?? 'nginx'));
  const version =
    targetSvc?.activeVersion ??
    targetSvc?.installedVersions[0]?.version ??
    (serviceId === 'nginx' ? '1.27.4' : 'default');

  return { serviceId, service: targetSvc, version };
}
