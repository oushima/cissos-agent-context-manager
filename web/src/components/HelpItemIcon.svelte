<script lang="ts">
  import {
    AlertCircle,
    ChartBar,
    CircleDot,
    CloudOff,
    FileCode2,
    FilePlus2,
    Filter,
    Folder,
    FolderInput,
    Gauge,
    GitBranch,
    GitCompareArrows,
    Globe,
    Layers,
    ListChecks,
    Lock,
    Save,
    ShieldCheck,
    Sparkles,
    Upload,
  } from '@lucide/svelte';
  import type { HelpIconName } from '../lib/helpTopics';

  interface Props {
    name: HelpIconName;
    size?: number;
  }

  let { name, size = 17 }: Props = $props();

  const ICONS: Record<HelpIconName, typeof Folder> = {
    globe: Globe,
    folder: Folder,
    layers: Layers,
    sparkles: Sparkles,
    gauge: Gauge,
    alert: AlertCircle,
    checklist: ListChecks,
    upload: Upload,
    'file-plus': FilePlus2,
    'folder-input': FolderInput,
    save: Save,
    'git-branch': GitBranch,
    shield: ShieldCheck,
    'cloud-off': CloudOff,
    'chart-bar': ChartBar,
    'circle-dot': CircleDot,
    filter: Filter,
    lock: Lock,
    'file-code': FileCode2,
    diff: GitCompareArrows,
  };

  const Icon = $derived(ICONS[name]);
</script>

<Icon {size} strokeWidth={1.9} class="shrink-0 text-[var(--text-secondary)] mt-0.5" />
