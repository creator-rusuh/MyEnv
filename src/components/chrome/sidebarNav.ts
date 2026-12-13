import type { ComponentType } from 'react';
import {
  Bug,
  Clock,
  Cpu,
  Database,
  Globe,
  Layers,
  LayoutDashboard,
  Network,
  SlidersHorizontal,
  Sparkles,
} from 'lucide-react';
import type { MainDestinationRoute } from '@/stores/useAppStore';

export interface NavItemDef {
  id: MainDestinationRoute;
  labelKey: string;
  icon: ComponentType<{ className?: string; strokeWidth?: number }>;
  showSiteCount?: boolean;
}

export interface NavGroupDef {
  id: string;
  eyebrowKey: string;
  items: NavItemDef[];
}

export const SIDEBAR_GROUPS: NavGroupDef[] = [
  {
    id: 'primary',
    eyebrowKey: 'nav.groupPrimary',
    items: [
      { id: 'dashboard', labelKey: 'nav.dashboard', icon: LayoutDashboard },
      { id: 'startup-groups', labelKey: 'nav.startupGroups', icon: Layers },
      { id: 'sites', labelKey: 'nav.sites', icon: Globe, showSiteCount: true },
    ],
  },
  {
    id: 'stack',
    eyebrowKey: 'nav.groupStack',
    items: [
      { id: 'services', labelKey: 'nav.services', icon: Cpu },
      { id: 'databases', labelKey: 'nav.databases', icon: Database },
      { id: 'network', labelKey: 'nav.network', icon: Network },
      { id: 'environment', labelKey: 'nav.environment', icon: SlidersHorizontal },
    ],
  },
  {
    id: 'debug',
    eyebrowKey: 'nav.groupDebug',
    items: [
      { id: 'debug', labelKey: 'nav.debug', icon: Bug },
      { id: 'cron', labelKey: 'nav.cron', icon: Clock },
      { id: 'ai-mcp', labelKey: 'nav.aiMcp', icon: Sparkles },
    ],
  },
];
