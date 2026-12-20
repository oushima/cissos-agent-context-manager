<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import HalftoneCanvas from './components/HalftoneCanvas.svelte';
  import MorphTabs from './components/MorphTabs.svelte';
  import SessionFlowView from './components/SessionFlowView.svelte';
  import ParityMatrixView from './components/ParityMatrixView.svelte';
  import EditorView from './components/EditorView.svelte';
  import GraphView from './components/GraphView.svelte';
  import { idbGet, idbSet } from './lib/idb';
  import {
    formatBytes,
    formatTokens,
    getCheck,
    getInspect,
    getProjects,
    getSyncStatus,
    prefersReducedMotion,
  } from './lib/api';
  import type {
    CheckReport,
    InspectReport,
    ProjectReport,
    SyncStatus,
    ThemeMode,
    ViewId,
    WorkspacePrefs,
  } from './lib/types';

  const DEFAULT_PREFS: WorkspacePrefs = {
    theme: 'auto',
    view: 'flow',
    agentFilter: 'all',
    selectedProject: '',
    search: '',
  };

  let theme = $state<ThemeMode>('auto');
  let view = $state<ViewId>('flow');
  let agentFilter = $state<string>('all');
  let selectedProject = $state<string>('');
  let search = $state<string>('');
  let projects = $state<ProjectReport[]>([]);
  let storeFiles = $state<string[]>([]);
  let activeProfile = $state<string>('personal');
  let report = $state<InspectReport | null>(null);
  let check = $state<CheckReport | null>(null);
  let syncStatus = $state<SyncStatus | null>(null);
  let error = $state<string | null>(null);
  let refreshing = $state(false);
  let confirmReset = $state(false);
  let prefsReady = $state(false);

  // Halftone print animation state
  let printPaused = $state(false);
  let printPhase = $state(0.38);
  let halftoneRef = $state<{ scrubTo: (phase: number) => void } | null>(null);
  let viewContainer = $state<HTMLElement | null>(null);
  let resetDialogEl = $state<HTMLElement | null>(null);

  const viewOptions = [
    { id: 'flow', label: 'Session Flow' },
    { id: 'parity', label: 'Parity & Drift' },
    { id: 'editor', label: 'Store Editor' },
    { id: 'graph', label: 'Graph' },
  ];

  const viewIndex = $derived(
    String(Math.max(1, viewOptions.findIndex((o) => o.id === view) + 1)).padStart(2, '0')
  );

  const agentOptions = $derived.by(() => {
    const counts: Record<string, number> = {};
    if (report) {
      for (const a of report.agents) {
        counts[a.agent] = a.entry_count;
      }
    }
    return [
      { id: 'all', label: 'All' },
      { id: 'claude', label: 'Claude', dotColor: 'var(--claude)', count: counts.claude },
      { id: 'codex', label: 'Codex', dotColor: 'var(--codex)', count: counts.codex },
      { id: 'antigravity', label: 'Antigravity', dotColor: 'var(--antigravity)', count: counts.antigravity },
    ];
  });

  const summary = $derived.by(() => {
    if (!report) return { entries: 0, bytes: 0, tokens: 0, truncated: 0 };
    return report.agents.reduce(
      (acc, a) => ({
        entries: acc.entries + a.entry_count,
        bytes: acc.bytes + a.total_bytes,
        tokens: acc.tokens + a.total_est_tokens,
        truncated: acc.truncated + a.truncated_count,
      }),
      { entries: 0, bytes: 0, tokens: 0, truncated: 0 }
    );
  });

  const formattedClock = $derived.by(() => {
    const total = printPhase * 20;
    const secs = Math.floor(total);
    const tenths = Math.floor((total - secs) * 10);
    return `0:${String(secs).padStart(2, '0')}.${tenths}`;
  });

  function applyTheme(next: ThemeMode) {
    theme = next;
    document.documentElement.dataset.theme = next;
  }

  function cycleTheme() {
    const order: ThemeMode[] = ['auto', 'dark', 'light'];
    const next = order[(order.indexOf(theme) + 1) % order.length];
    applyTheme(next);
  }

  function themeLabel(mode: ThemeMode): string {
    if (mode === 'auto') return 'Auto';
    if (mode === 'dark') return 'Dark';
    return 'Light';
  }

  async function switchView(nextId: string) {
    if (nextId === view) return;
    view = nextId as ViewId;
    await tick();
    if (viewContainer && !prefersReducedMotion()) {
      animate(
        viewContainer,
        { opacity: [0.55, 1], transform: ['translateY(8px) scale(0.994)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 380, damping: 39, mass: 1 }
      );
    }
  }

  function persistPrefs() {
    if (!prefsReady) return;
    void idbSet<WorkspacePrefs>('workspace', {
      theme,
      view,
      agentFilter,
      selectedProject,
      search,
    });
  }

  $effect(() => {
    void theme;
    void view;
    void agentFilter;
    void selectedProject;
    void search;
    persistPrefs();
  });

  $effect(() => {
    if (confirmReset && resetDialogEl && !prefersReducedMotion()) {
      animate(
        resetDialogEl,
        { opacity: [0, 1], transform: ['scale(0.94) translateY(8px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 380, damping: 39, mass: 1 }
      );
    }
  });

  async function refreshProject(projectPath: string) {
    if (!projectPath) return;
    refreshing = true;
    error = null;
    try {
      const [insp, chk, sync] = await Promise.all([
        getInspect(projectPath, 'all'),
        getCheck(projectPath, 'all'),
        getSyncStatus(),
      ]);
      report = insp;
      check = chk;
      syncStatus = sync;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to load context';
    } finally {
      refreshing = false;
    }
  }

  async function reloadStoreAndProjects() {
    try {
      const res = await getProjects();
      projects = res.projects;
      storeFiles = res.store_files;
      activeProfile = res.active_profile;
      const valid = projects.some((p) => p.path === selectedProject);
      if (!valid && projects.length > 0) {
        selectedProject = projects[0].path;
      }
      if (selectedProject) {
        await refreshProject(selectedProject);
      }
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to connect to Cissos server';
    }
  }

  function resetFilters() {
    agentFilter = 'all';
    search = '';
    confirmReset = false;
  }

  onMount(async () => {
    const saved = await idbGet<WorkspacePrefs>('workspace');
    const prefs = { ...DEFAULT_PREFS, ...saved };
    applyTheme(prefs.theme);
    view = prefs.view;
    agentFilter = prefs.agentFilter;
    selectedProject = prefs.selectedProject;
    search = prefs.search;
    prefsReady = true;
    await reloadStoreAndProjects();
  });
</script>

<div class="min-h-screen flex flex-col">
  <header class="cissos-header">
    <div class="cissos-header-inner max-w-[1440px] mx-auto w-full">
      <div class="flex items-center gap-2.5 min-w-0">
        <!-- Sculpted circular Halftone brand mark -->
        <svg class="w-8 h-8 shrink-0" viewBox="0 0 32 32" aria-hidden="true">
          <circle cx="16" cy="16" r="15" fill="var(--ht-cobalt)" />
          <circle cx="12" cy="12" r="3.4" fill="var(--ht-pink)" />
          <circle cx="20" cy="12" r="2.6" fill="var(--ht-cyan)" />
          <circle cx="12" cy="20" r="2.4" fill="#EEF6FF" />
          <circle cx="20" cy="20" r="3.8" fill="var(--ht-cyan)" />
          <circle cx="16" cy="16" r="1.6" fill="#FFFFFF" />
        </svg>
        <span class="font-bold text-[16px] tracking-tight whitespace-nowrap">Cissos</span>
        <span class="hidden sm:inline-flex stamp">{activeProfile}</span>
        {#if syncStatus}
          <span class="hidden md:inline-flex pill {syncStatus.label === 'synced' ? 'pill-ok' : syncStatus.label === 'conflict' ? 'pill-err' : syncStatus.label === 'offline' ? 'pill-neutral' : 'pill-warn'}">
            <span class="swatch-dot !w-1.5 !h-1.5" style="background: currentColor;"></span>
            {syncStatus.label}
          </span>
        {/if}
      </div>

      <div class="flex items-center gap-2 shrink-0">
        <button class="btn btn-sm md:!h-9 md:!px-4" disabled={refreshing} onclick={() => void refreshProject(selectedProject)}>
          {refreshing ? 'Syncing' : 'Refresh'}
        </button>
        <button class="btn btn-sm md:!h-9 md:!px-4" onclick={cycleTheme} aria-label="Switch color theme">
          <span class="swatch-dot !w-2 !h-2" style="background: {theme === 'dark' ? 'var(--ht-cyan)' : theme === 'light' ? 'var(--ht-pink)' : 'var(--ht-cobalt)'};"></span>
          <span class="hidden sm:inline">Theme: {themeLabel(theme)}</span>
          <span class="sm:hidden">{themeLabel(theme)}</span>
        </button>
      </div>
    </div>
  </header>

  <main class="flex-1 max-w-[1440px] mx-auto w-full px-4 md:px-7 py-5 space-y-5">
    <!-- Editorial Halftone Print Hero Card -->
    <section class="surface overflow-hidden">
      <div class="px-5 pt-4 pb-3 flex items-center justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <span class="print-label">{viewIndex}/04</span>
          <span class="text-[12px] mono text-[var(--text-muted)] truncate hidden sm:inline">
            &lt;ContextManager /&gt;
          </span>
        </div>
        <div class="flex items-center gap-2">
          <button
            class="stamp cursor-pointer hover:border-[var(--ht-cyan)] transition-colors"
            onclick={() => (printPaused = !printPaused)}
            aria-label={printPaused ? 'Resume halftone print animation' : 'Pause halftone print animation'}
          >
            <span
              class="swatch-dot !w-1.5 !h-1.5"
              style="background: {printPaused ? 'var(--ht-pink)' : 'var(--ht-cyan)'};"
            ></span>
            <span>{printPaused ? 'Paused' : 'Halftone'}</span>
          </button>
        </div>
      </div>

      <div class="px-5 pb-3 flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 class="text-[28px] sm:text-[34px] font-bold tracking-[-0.035em] leading-[1.06] m-0">
            Halftone <span style="color: var(--ht-cyan);">Context</span>
          </h1>
          <p class="text-[13px] mono text-[var(--text-muted)] mt-1 m-0">
            {summary.entries} entries · {formatBytes(summary.bytes)} loaded · {formatTokens(summary.tokens)}
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          {#if check}
            <span class="pill {check.ok ? 'pill-ok' : 'pill-err'}">
              {check.ok ? 'Check OK' : `${check.summary.errors} errors`}
            </span>
          {/if}
          <span class="pill pill-neutral hidden sm:inline-flex">
            <span class="swatch-dot" style="background: var(--ht-pink);"></span>
            Claude
          </span>
          <span class="pill pill-neutral hidden sm:inline-flex">
            <span class="swatch-dot" style="background: var(--ht-cyan);"></span>
            Codex
          </span>
          <span class="pill pill-neutral hidden sm:inline-flex">
            <span class="swatch-dot" style="background: var(--antigravity);"></span>
            Antigravity
          </span>
        </div>
      </div>

      <!-- Animated procedural halftone dot print (ZERO gradients) -->
      <div class="relative border-y border-[var(--border)] overflow-hidden">
        <HalftoneCanvas
          bind:this={halftoneRef}
          paused={printPaused}
          onPhase={(p) => (printPhase = p)}
          heightClass="h-28 sm:h-36 md:h-40"
        />
      </div>

      <!-- Editorial scrubber & palette metadata bar -->
      <div class="px-5 py-3 flex flex-wrap items-center justify-between gap-3 bg-[var(--bg-card-tint)]">
        <div class="flex items-center gap-3 flex-1 min-w-[200px] max-w-md">
          <span class="mono text-[11px] text-[var(--text-muted)] w-11 shrink-0">{formattedClock}</span>
          <div class="relative flex-1 h-5 flex items-center">
            <div class="w-full h-[2px] rounded-full bg-[var(--border-strong)]"></div>
            <div
              class="absolute left-0 h-[2px] rounded-full"
              style="width: {Math.round(printPhase * 100)}%; background: var(--ht-cyan);"
            ></div>
            <input
              type="range"
              min="0"
              max="1"
              step="0.005"
              value={printPhase}
              oninput={(e) => {
                const v = Number((e.currentTarget as HTMLInputElement).value);
                halftoneRef?.scrubTo(v);
              }}
              aria-label="Scrub halftone print animation"
              class="absolute inset-0 w-full opacity-0 cursor-pointer"
            />
            <span
              class="absolute w-3 h-3 rounded-full pointer-events-none border-2 border-[var(--bg-surface)]"
              style="left: calc({printPhase * 100}% - 6px); background: var(--text-primary);"
            ></span>
          </div>
          <span class="mono text-[11px] text-[var(--text-muted)] shrink-0">0:20</span>
        </div>

        <div class="flex items-center gap-2 text-[11px] mono text-[var(--text-secondary)]">
          <span class="inline-flex items-center gap-1.5">
            <span class="swatch-dot" style="background: #EEF6FF; border: 1px solid var(--border-strong);"></span>
            <span class="hidden md:inline">#EEF6FF</span>
          </span>
          <span class="inline-flex items-center gap-1.5">
            <span class="swatch-dot" style="background: #FF5CAE;"></span>
            <span class="hidden md:inline">#FF5CAE</span>
          </span>
          <span class="inline-flex items-center gap-1.5">
            <span class="swatch-dot" style="background: #00A3D9;"></span>
            <span class="hidden md:inline">#00A3D9</span>
          </span>
          <span class="inline-flex items-center gap-1.5">
            <span class="swatch-dot" style="background: #0B3D91;"></span>
            <span class="hidden md:inline">#0B3D91</span>
          </span>
        </div>
      </div>
    </section>

    <!-- Rounded Navigation & Morphing Controls -->
    <div class="surface p-3 md:p-4 space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <MorphTabs
          options={viewOptions}
          value={view}
          onchange={(id) => void switchView(id)}
          variant="accent"
          ariaLabel="Workspace views"
        />

        <div class="flex items-center gap-2">
          <button
            class="btn btn-sm md:!h-9 md:!px-4"
            onclick={() => (confirmReset = true)}
            disabled={agentFilter === 'all' && search === ''}
          >
            Reset Filters
          </button>
        </div>
      </div>

      <div class="grid gap-2.5 lg:grid-cols-[minmax(220px,1.1fr)_1fr_auto] items-center">
        <select
          class="h-[var(--h-control)] px-4 w-full mono truncate"
          aria-label="Project directory"
          bind:value={selectedProject}
          onchange={() => void refreshProject(selectedProject)}
        >
          {#each projects as p (p.path)}
            <option value={p.path}>{p.repo_fingerprint ?? p.path}</option>
          {/each}
        </select>

        <input
          type="search"
          class="h-[var(--h-control)] px-4 w-full"
          placeholder="Filter files, modes, states"
          bind:value={search}
          aria-label="Filter context entries"
        />

        <MorphTabs
          options={agentOptions}
          value={agentFilter}
          onchange={(id) => (agentFilter = id)}
          variant="surface"
          ariaLabel="Agent filter"
        />
      </div>
    </div>

    {#if error}
      <div class="surface px-5 py-3.5 border-[var(--ht-pink)] bg-[var(--ht-pink-soft)] text-[var(--err)] text-[13px] font-medium">
        {error}
      </div>
    {/if}

    <div bind:this={viewContainer}>
      {#if view === 'flow'}
        <SessionFlowView {report} {agentFilter} {search} />
      {:else if view === 'parity'}
        <ParityMatrixView
          {report}
          {check}
          {agentFilter}
          {search}
          onRefresh={() => void reloadStoreAndProjects()}
        />
      {:else if view === 'editor'}
        <EditorView
          files={storeFiles}
          {syncStatus}
          onSyncChange={(s) => (syncStatus = s)}
          onSaved={() => void reloadStoreAndProjects()}
        />
      {:else if view === 'graph'}
        <GraphView {report} />
      {/if}
    </div>
  </main>
</div>

{#if confirmReset}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div bind:this={resetDialogEl} class="surface w-full max-w-sm p-6 space-y-4">
      <div class="flex items-center justify-between">
        <span class="stamp">Confirm</span>
      </div>
      <h3 class="text-[18px] font-bold tracking-tight m-0">Reset filters?</h3>
      <p class="text-[13px] text-[var(--text-secondary)] m-0">
        This clears your search query and switches the agent filter back to All.
      </p>
      <div class="flex items-center justify-end gap-2 pt-1">
        <button class="btn" onclick={() => (confirmReset = false)}>Cancel</button>
        <button class="btn btn-pink" onclick={resetFilters}>Reset Filters</button>
      </div>
    </div>
  </div>
{/if}
