import type { HTMLAttributes, ReactElement } from 'react';

export const VENDOR_KEYS = [
  'nginx',
  'php',
  'mysql',
  'postgresql',
  'redis',
  'mailpit',
  'nodejs',
  'mongodb',
  'laravel',
  'wordpress',
  'nextjs',
  'vite',
  'apache',
  'caddy',
  'frankenphp',
  'meilisearch',
  'podman',
  'cloudflare',
  'frpc',
  'dns',
  'proxy',
  'localca',
  'composer',
  'claude',
  'antigravity',
  'cursor',
  'codex',
  'gemini',
  'opencode',
  'ollama',
  'llamacpp',
  'cliproxy',
  'mariadb',
  'sqlserver',
  'sqlite',
  'clickhouse',
  'neo4j',
  'qdrant',
] as const;

export type VendorKey = (typeof VENDOR_KEYS)[number];

export interface VendorTileProps extends HTMLAttributes<HTMLSpanElement> {
  vendor: VendorKey;
  size?: 24 | 32 | 40;
  label?: string;
}

interface VendorMeta {
  label: string;
  accentClass: string;
  renderSvg: () => ReactElement;
}

const VENDOR_META: Record<VendorKey, VendorMeta> = {
  nginx: {
    label: 'Nginx',
    accentClass: 'text-running-text',
    renderSvg: () => (
      <>
        <polygon
          points="12,2.5 20.5,7.2 20.5,16.8 12,21.5 3.5,16.8 3.5,7.2"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.75"
          strokeLinejoin="round"
        />
        <path
          d="M8.5 16V8l7 8V8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.8"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  php: {
    label: 'PHP',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <ellipse
          cx="12"
          cy="12"
          rx="9.5"
          ry="5.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M6.8 14.2V9.8h1.8a1.3 1.3 0 0 1 0 2.6H6.8M11 9.8v4.4M11 12h2M13 9.8v4.4M15.4 14.2V9.8h1.8a1.3 1.3 0 0 1 0 2.6h-1.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.4"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  mysql: {
    label: 'MySQL',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <ellipse
          cx="12"
          cy="6.5"
          rx="7"
          ry="2.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M5 6.5v11c0 1.55 3.13 2.8 7 2.8s7-1.25 7-2.8v-11"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M5 12c0 1.55 3.13 2.8 7 2.8s7-1.25 7-2.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        />
      </>
    ),
  },
  postgresql: {
    label: 'PostgreSQL',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <path
          d="M7.5 10.5a4.5 4.5 0 0 1 9 0v3.2c0 2.1-1.3 3.8-3.2 4.3"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
        <path
          d="M7.5 10.5c-2.2 0-3.5 1.3-3.5 3.3 0 1.9 1.2 3.2 3.2 3.2h1.3v3"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          d="M16.5 10.5c2 0 3.5 1.1 3.5 3 0 1.7-1.2 2.8-2.8 2.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
        <circle cx="11" cy="10.5" r="1" fill="currentColor" />
      </>
    ),
  },
  redis: {
    label: 'Redis',
    accentClass: 'text-error-text',
    renderSvg: () => (
      <>
        <polygon
          points="12,4 20,8 12,12 4,8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
        />
        <path
          d="M4 12l8 4 8-4M4 16l8 4 8-4"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  mailpit: {
    label: 'Mailpit',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <rect
          x="3.5"
          y="5.5"
          width="17"
          height="13"
          rx="2.2"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M4.5 7l7.5 5.5L19.5 7"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  nodejs: {
    label: 'Node.js',
    accentClass: 'text-running-text',
    renderSvg: () => (
      <>
        <polygon
          points="12,3 19.8,7.5 19.8,16.5 12,21 4.2,16.5 4.2,7.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.75"
          strokeLinejoin="round"
        />
        <circle cx="12" cy="12" r="2.8" fill="none" stroke="currentColor" strokeWidth="1.6" />
      </>
    ),
  },
  mongodb: {
    label: 'MongoDB',
    accentClass: 'text-running-text',
    renderSvg: () => (
      <>
        <path
          d="M12 3.2c3.8 3.6 5.2 6.8 5.2 9.8a5.2 5.2 0 0 1-10.4 0c0-3 1.4-6.2 5.2-9.8Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <path
          d="M12 9v11.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
      </>
    ),
  },
  laravel: {
    label: 'Laravel',
    accentClass: 'text-error-text',
    renderSvg: () => (
      <>
        <path
          d="M4.5 7.5 9 5l4.5 2.5v5.5L9 15.5l-4.5-2.5V7.5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
        />
        <path
          d="M13.5 10.5 17 8.5l2.5 1.5v4.5L13.5 18 9 15.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  wordpress: {
    label: 'WordPress',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" strokeWidth="1.7" />
        <path
          d="M6.8 9.2 9.4 16.5 12 10.2 14.6 16.5 17.2 9.2"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  nextjs: {
    label: 'Next.js',
    accentClass: 'text-primary',
    renderSvg: () => (
      <>
        <circle cx="12" cy="12" r="8.5" fill="none" stroke="currentColor" strokeWidth="1.7" />
        <path
          d="M9 15.5V8.5l7.5 9.2M15 8.5v4.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  vite: {
    label: 'Vite',
    accentClass: 'text-warning-text',
    renderSvg: () => (
      <>
        <path
          d="M13.5 3.5 6.5 13h5l-1 7.5 7-9.5h-5l1-7.5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  apache: {
    label: 'Apache HTTP Server',
    accentClass: 'text-error-text',
    renderSvg: () => (
      <>
        <path
          d="M18.5 4.5C13 5.5 8.5 10 5.5 19.5c4.5-1.5 9-4 11.5-8.5 1.3-2.2 1.8-4.4 1.5-6.5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <path
          d="M5.5 19.5 15 10"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="round"
        />
      </>
    ),
  },
  caddy: {
    label: 'Caddy',
    accentClass: 'text-running-text',
    renderSvg: () => (
      <>
        <rect
          x="5"
          y="10.5"
          width="14"
          height="9"
          rx="2"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
        <circle cx="12" cy="15" r="1.2" fill="currentColor" />
      </>
    ),
  },
  frankenphp: {
    label: 'FrankenPHP',
    accentClass: 'text-muted',
    renderSvg: () => (
      <>
        <rect
          x="6"
          y="5"
          width="12"
          height="14"
          rx="2.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M4 10h2M18 10h2M9.5 10.5h1M13.5 10.5h1M9 14.8h6"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
      </>
    ),
  },
  meilisearch: {
    label: 'Meilisearch',
    accentClass: 'text-error-text',
    renderSvg: () => (
      <>
        <path
          d="M5 17 8.5 7h2.5L7.5 17H5ZM10.5 17 14 7h2.5L13 17h-2.5ZM16 17l2.5-7h1.5l-2.5 7H16Z"
          fill="currentColor"
        />
      </>
    ),
  },
  podman: {
    label: 'Podman',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <circle cx="8" cy="13" r="3" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <circle cx="16" cy="13" r="3" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <circle cx="12" cy="8.5" r="3.2" fill="none" stroke="currentColor" strokeWidth="1.6" />
      </>
    ),
  },
  cloudflare: {
    label: 'Cloudflare Tunnel',
    accentClass: 'text-warning-text',
    renderSvg: () => (
      <>
        <path
          d="M7.5 17.5h10a3.5 3.5 0 0 0 .5-6.95A5 5 0 0 0 8.2 9.2 3.8 3.8 0 0 0 7.5 17.5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  frpc: {
    label: 'frpc',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <path
          d="M4 8h10l-2.5-2.5M20 16H10l2.5 2.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          d="M7 12h10"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeDasharray="2 2"
          strokeLinecap="round"
        />
      </>
    ),
  },
  dns: {
    label: 'Local DNS',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <ellipse
          cx="12"
          cy="12"
          rx="3.8"
          ry="8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.4"
        />
        <path d="M4.5 12h15" fill="none" stroke="currentColor" strokeWidth="1.4" />
      </>
    ),
  },
  proxy: {
    label: 'Network Proxy',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <rect
          x="4"
          y="5"
          width="6"
          height="5"
          rx="1"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <rect
          x="14"
          y="14"
          width="6"
          height="5"
          rx="1"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <path
          d="M10 7.5h4a2 2 0 0 1 2 2V14M14 16.5h-4a2 2 0 0 1-2-2V10"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
        />
      </>
    ),
  },
  localca: {
    label: 'Local Root CA',
    accentClass: 'text-running-text',
    renderSvg: () => (
      <>
        <path
          d="M12 3.5 19 6.5v5.2c0 4.2-2.9 7.6-7 8.8-4.1-1.2-7-4.6-7-8.8V6.5l7-3Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <path
          d="M9 12.2 11.2 14.4 15.5 10"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  composer: {
    label: 'Composer',
    accentClass: 'text-warning-text',
    renderSvg: () => (
      <>
        <path
          d="M6 18.5V9.5a6 6 0 0 1 12 0v9"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
        <path
          d="M9 13.5h6M9 16.5h6"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
        />
        <circle cx="12" cy="8.5" r="1.5" fill="currentColor" />
      </>
    ),
  },
  claude: {
    label: 'Claude Code',
    accentClass: 'text-warning-text',
    renderSvg: () => (
      <>
        <path
          d="M12 4v16M4 12h16M6.3 6.3l11.4 11.4M17.7 6.3 6.3 17.7"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
      </>
    ),
  },
  antigravity: {
    label: 'Antigravity',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <path
          d="M12 4 19 19h-3.4l-3.6-8-3.6 8H5L12 4Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <circle cx="12" cy="16.5" r="1.4" fill="currentColor" />
      </>
    ),
  },
  cursor: {
    label: 'Cursor',
    accentClass: 'text-primary',
    renderSvg: () => (
      <>
        <polygon
          points="12,3.5 19.5,7.8 19.5,16.2 12,20.5 4.5,16.2 4.5,7.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
        />
        <path
          d="M12 12 19.5 7.8M12 12v8.5M12 12 4.5 7.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        />
      </>
    ),
  },
  codex: {
    label: 'Codex CLI',
    accentClass: 'text-running-text',
    renderSvg: () => (
      <>
        <rect
          x="4"
          y="5"
          width="16"
          height="14"
          rx="2.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
        />
        <path
          d="M8 10l2.5 2L8 14M12.5 14H16"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  gemini: {
    label: 'Gemini CLI',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <path
          d="M12 3.5c.8 4.4 4.1 7.7 8.5 8.5-4.4.8-7.7 4.1-8.5 8.5-.8-4.4-4.1-7.7-8.5-8.5 4.4-.8 7.7-4.1 8.5-8.5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  opencode: {
    label: 'OpenCode',
    accentClass: 'text-primary',
    renderSvg: () => (
      <>
        <path
          d="M9 7.5 4.5 12 9 16.5M15 7.5 19.5 12 15 16.5M13 6l-2 12"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </>
    ),
  },
  ollama: {
    label: 'Ollama',
    accentClass: 'text-primary',
    renderSvg: () => (
      <>
        <path
          d="M8.5 9V5.5l2 2h3l2-2V9a5 5 0 0 1 1.5 3.6c0 3.2-2.2 5.9-5 5.9s-5-2.7-5-5.9A5 5 0 0 1 8.5 9Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
        />
        <circle cx="10.3" cy="12" r="0.9" fill="currentColor" />
        <circle cx="13.7" cy="12" r="0.9" fill="currentColor" />
      </>
    ),
  },
  llamacpp: {
    label: 'llama.cpp',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <rect
          x="4.5"
          y="4.5"
          width="15"
          height="15"
          rx="2.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
        />
        <path
          d="M8.5 15.5V8.5M8.5 15.5h3.5M14.5 10.5v3M13 12h3"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinecap="round"
        />
      </>
    ),
  },
  cliproxy: {
    label: 'CLIProxy',
    accentClass: 'text-muted',
    renderSvg: () => (
      <>
        <circle cx="6.5" cy="12" r="2.2" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <circle cx="17.5" cy="7.5" r="2.2" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <circle cx="17.5" cy="16.5" r="2.2" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <path
          d="M8.7 11.2 15.3 8.3M8.7 12.8l6.6 2.9"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
      </>
    ),
  },
  mariadb: {
    label: 'MariaDB',
    accentClass: 'text-warning-text',
    renderSvg: () => (
      <>
        <path
          d="M4.5 15.5c2.2-5 5.5-8 10.5-8 2 0 3.5.7 4.5 2-1.8.8-2.8 2-3.3 3.5-.8 2.4-2.8 3.5-5.7 3.5H4.5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <circle cx="14.5" cy="10.5" r="0.9" fill="currentColor" />
      </>
    ),
  },
  sqlserver: {
    label: 'SQL Server',
    accentClass: 'text-error-text',
    renderSvg: () => (
      <>
        <rect
          x="4.5"
          y="4.5"
          width="6.5"
          height="6.5"
          rx="1"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <rect
          x="13"
          y="4.5"
          width="6.5"
          height="6.5"
          rx="1"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <rect
          x="4.5"
          y="13"
          width="6.5"
          height="6.5"
          rx="1"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
        <rect
          x="13"
          y="13"
          width="6.5"
          height="6.5"
          rx="1"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
        />
      </>
    ),
  },
  sqlite: {
    label: 'SQLite',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <path
          d="M6 5h12v14H6V5Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.65"
          strokeLinejoin="round"
        />
        <path
          d="M9.5 15.5c1-3.5 3.5-6.5 6.5-8.5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
        <path
          d="M9 9.5h4.5M9 12.5h3"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="round"
        />
      </>
    ),
  },
  clickhouse: {
    label: 'ClickHouse',
    accentClass: 'text-warning-text',
    renderSvg: () => (
      <>
        <path
          d="M6 6v12M10 6v12M14 6v12M18 9v6"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.1"
          strokeLinecap="round"
        />
      </>
    ),
  },
  neo4j: {
    label: 'Neo4j',
    accentClass: 'text-brand-text',
    renderSvg: () => (
      <>
        <circle cx="7" cy="7.5" r="2.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <circle cx="17" cy="7.5" r="2.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <circle cx="12" cy="17" r="2.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
        <path
          d="M9.5 7.5h5M8.4 9.7l2.4 5M15.6 9.7l-2.4 5"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        />
      </>
    ),
  },
  qdrant: {
    label: 'Qdrant',
    accentClass: 'text-error-text',
    renderSvg: () => (
      <>
        <polygon
          points="12,3.5 19.2,7.6 19.2,15.8 12,19.9 4.8,15.8 4.8,7.6"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinejoin="round"
        />
        <polygon
          points="12,7.5 15.6,9.6 15.6,13.8 12,15.9 8.4,13.8 8.4,9.6"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinejoin="round"
        />
        <path
          d="M15.6 13.8 19.5 18"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        />
      </>
    ),
  },
};

const SIZE_STYLES: Record<24 | 32 | 40, { box: string; icon: number }> = {
  24: { box: 'h-6 w-6', icon: 14 },
  32: { box: 'h-8 w-8', icon: 18 },
  40: { box: 'h-10 w-10', icon: 22 },
};

export function VendorTile({ vendor, size = 32, label, className = '', ...rest }: VendorTileProps) {
  const meta = VENDOR_META[vendor];
  const dims = SIZE_STYLES[size];

  return (
    <span
      role="img"
      aria-label={label ?? meta.label}
      data-vendor={vendor}
      className={[
        'inline-flex shrink-0 items-center justify-center rounded-[var(--radius-control)] border border-border-subtle bg-subtle',
        dims.box,
        meta.accentClass,
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      {...rest}
    >
      <svg width={dims.icon} height={dims.icon} viewBox="0 0 24 24" fill="none" aria-hidden="true">
        {meta.renderSvg()}
      </svg>
    </span>
  );
}
