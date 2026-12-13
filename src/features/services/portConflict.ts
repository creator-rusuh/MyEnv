const MIN_UNPRIVILEGED_PORT = 1024;
const MAX_TCP_PORT = 65535;
const FALLBACK_SAFE_PORT = 18080;

const RESERVED_PORT_BANDS: ReadonlyArray<readonly [number, number]> = [
  [9500, 9699], // MyEnv PHP FastCGI (9500-9599) + Xdebug (9600-9699)
  [13300, 13999], // Reserved v2.0 local clusters
  [23300, 23999], // Reserved v2.0 staging tunnels
  [33300, 33999], // Reserved v2.0 prod tunnels
];

function findBlockingReservedBand(port: number): readonly [number, number] | undefined {
  return RESERVED_PORT_BANDS.find(([start, end]) => port >= start && port <= end);
}

/**
 * Computes a valid non-privileged shift port (`1024..=65535`) that never overflows
 * `65535` and avoids MyEnv PHP pools (`9500..=9699`) plus reserved v2.0 bands
 * (`13300..=13999`, `23300..=23999`, `33300..=33999`).
 */
export function computeSafeShiftPort(port: number): number {
  if (port === 80) return 8080;
  if (port === 443) return 8443;

  const normalized = Number.isFinite(port) ? Math.trunc(port) : 8080;
  const preferredStarts: number[] = [];

  if (normalized >= MIN_UNPRIVILEGED_PORT && normalized + 1000 <= MAX_TCP_PORT) {
    preferredStarts.push(normalized + 1000);
  } else if (normalized < MIN_UNPRIVILEGED_PORT) {
    preferredStarts.push(Math.max(MIN_UNPRIVILEGED_PORT, normalized + 1000));
  }

  if (normalized - 1000 >= MIN_UNPRIVILEGED_PORT && normalized - 1000 <= MAX_TCP_PORT) {
    preferredStarts.push(normalized - 1000);
  }

  preferredStarts.push(FALLBACK_SAFE_PORT);

  for (const start of preferredStarts) {
    let candidate = Math.min(Math.max(start, MIN_UNPRIVILEGED_PORT), MAX_TCP_PORT);
    while (candidate <= MAX_TCP_PORT) {
      const blockingBand = findBlockingReservedBand(candidate);
      if (blockingBand) {
        candidate = blockingBand[1] + 1;
        continue;
      }
      if (candidate === normalized) {
        candidate += 1;
        continue;
      }
      return candidate;
    }
  }

  return normalized === FALLBACK_SAFE_PORT ? FALLBACK_SAFE_PORT + 1 : FALLBACK_SAFE_PORT;
}
