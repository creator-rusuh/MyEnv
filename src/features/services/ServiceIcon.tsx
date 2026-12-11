import {
  Bot,
  Box,
  Code2,
  Cpu,
  Database,
  FolderSync,
  Globe,
  HardDrive,
  Layers,
  Mail,
  Server,
  Workflow,
} from 'lucide-react';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import type { ServiceCategory } from '@/lib/phase2Ipc';

const SERVICE_TO_VENDOR: Record<string, VendorKey> = {
  nginx: 'nginx',
  apache: 'apache',
  caddy: 'caddy',
  frankenphp: 'frankenphp',
  dns: 'dns',
  php: 'php',
  node: 'nodejs',
  mysql: 'mysql',
  mariadb: 'mariadb',
  postgresql: 'postgresql',
  sqlite: 'sqlite',
  mongodb: 'mongodb',
  qdrant: 'qdrant',
  redis: 'redis',
  meilisearch: 'meilisearch',
  mailpit: 'mailpit',
  ollama: 'ollama',
  'llama-cpp': 'llamacpp',
};

const SIZE_CLASSES: Record<24 | 32 | 40, { box: string; icon: string }> = {
  24: { box: 'h-6 w-6', icon: 'h-3.5 w-3.5' },
  32: { box: 'h-8 w-8', icon: 'h-4 w-4' },
  40: { box: 'h-10 w-10', icon: 'h-5 w-5' },
};

export interface ServiceIconProps {
  serviceId: string;
  name: string;
  category: ServiceCategory;
  size?: 24 | 32 | 40;
  disabled?: boolean;
}

export function ServiceIcon({
  serviceId,
  name,
  category,
  size = 32,
  disabled = false,
}: ServiceIconProps) {
  const vendor = SERVICE_TO_VENDOR[serviceId];
  if (vendor) {
    return (
      <VendorTile
        vendor={vendor}
        size={size}
        label={name}
        className={disabled ? 'bg-disabled text-disabled-text' : ''}
      />
    );
  }

  const dims = SIZE_CLASSES[size];
  const Icon =
    serviceId === 'n8n'
      ? Workflow
      : serviceId === 'httpserver'
        ? Globe
        : serviceId === 'ftp-srv'
          ? FolderSync
          : serviceId === 'minio'
            ? HardDrive
            : serviceId === 'rabbitmq'
              ? Layers
              : serviceId === 'elasticsearch'
                ? Server
                : category === 'language_runtime'
                  ? Code2
                  : category === 'database'
                    ? Database
                    : category === 'mail'
                      ? Mail
                      : category === 'local_ai'
                        ? Bot
                        : category === 'cache_queue'
                          ? Cpu
                          : Box;

  return (
    <span
      role="img"
      aria-label={name}
      data-service-icon={serviceId}
      className={[
        'inline-flex shrink-0 items-center justify-center rounded-[var(--radius-control)] border border-border-subtle',
        disabled ? 'bg-disabled text-disabled-text' : 'bg-subtle text-brand-text',
        dims.box,
      ].join(' ')}
    >
      <Icon className={dims.icon} strokeWidth={1.5} aria-hidden="true" />
    </span>
  );
}
