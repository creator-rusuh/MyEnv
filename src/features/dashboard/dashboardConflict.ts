import type { DashboardServiceNode, DashboardTopologySnapshot } from '@/lib/phase3Ipc';

const PRIMARY_WEB_SERVERS = ['nginx', 'apache', 'caddy'] as const;

function isInstalledVersionString(version: string | null | undefined): version is string {
  const trimmed = version?.trim();
  if (!trimmed) return false;
  const lower = trimmed.toLowerCase();
  return lower !== 'not installed' && lower !== 'default';
}

export function normalizeWebServerServiceId(
  activeWebServer: string | null | undefined,
  services: readonly DashboardServiceNode[],
): string {
  const raw = activeWebServer?.trim();
  if (!raw) return 'nginx';
  const lower = raw.toLowerCase();
  const matched = services.find(
    (s) => s.id.toLowerCase() === lower || s.name.toLowerCase() === lower,
  );
  if (matched) return matched.id;
  if (lower.includes('apache')) return 'apache';
  if (lower.includes('caddy')) return 'caddy';
  if (lower.includes('nginx')) return 'nginx';
  return lower;
}

export function resolveInstalledServiceVersion(
  svc: DashboardServiceNode | undefined,
  fallbackVersion?: string | null,
): string | null {
  if (svc) {
    if (svc.installedVersions.length === 0) {
      return null;
    }
    if (isInstalledVersionString(svc.version) && svc.installedVersions.includes(svc.version)) {
      return svc.version;
    }
    const firstValid = svc.installedVersions.find((v) => isInstalledVersionString(v));
    return firstValid ?? null;
  }
  return isInstalledVersionString(fallbackVersion) ? fallbackVersion.trim() : null;
}

export function resolveDashboardConflictTarget(
  expectedOwnerId: string | null | undefined,
  topology: DashboardTopologySnapshot | null,
): {
  serviceId: string;
  service: DashboardServiceNode | undefined;
  version: string | null;
} {
  const normalizedOwner = expectedOwnerId?.trim() || null;
  const services = topology?.services ?? [];
  const isWebServerAlias =
    normalizedOwner === null ||
    normalizedOwner === 'web_server' ||
    normalizedOwner === 'web_server_primary' ||
    normalizedOwner.startsWith('web_server');

  if (!isWebServerAlias) {
    const targetSvc = services.find((item) => item.id === normalizedOwner);
    return {
      serviceId: targetSvc?.id ?? normalizedOwner,
      service: targetSvc,
      version: resolveInstalledServiceVersion(targetSvc),
    };
  }

  const preferredWebId = normalizeWebServerServiceId(topology?.activeWebServer, services);
  const preferredSvc = services.find((item) => item.id === preferredWebId);
  let targetSvc = preferredSvc;

  if (!targetSvc || targetSvc.installedVersions.length === 0) {
    const primaryWebServices = PRIMARY_WEB_SERVERS.map((id) =>
      services.find((item) => item.id === id),
    ).filter((item): item is DashboardServiceNode => item !== undefined);

    targetSvc =
      primaryWebServices.find((svc) => svc.running && svc.installedVersions.length > 0) ??
      primaryWebServices.find((svc) => svc.installedVersions.length > 0) ??
      preferredSvc ??
      primaryWebServices[0];
  }

  const serviceId = targetSvc?.id ?? preferredWebId;
  const fallbackWebVersion =
    !targetSvc && serviceId === preferredWebId ? topology?.activeWebServerVersion : null;
  const version = resolveInstalledServiceVersion(targetSvc, fallbackWebVersion);

  return { serviceId, service: targetSvc, version };
}
