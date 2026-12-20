<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import HalftoneCanvas from './components/HalftoneCanvas.svelte';
  import MorphTabs from './components/MorphTabs.svelte';
  import MobileTabBar from './components/MobileTabBar.svelte';
  import SessionFlowView from './components/SessionFlowView.svelte';
  import ParityMatrixView from './components/ParityMatrixView.svelte';
  import EditorView from './components/EditorView.svelte';
  import GraphView from './components/GraphView.svelte';
  import { idbGet, idbSet } from './lib/idb';
  import { applyPwaUpdate, registerPwaUpdates, syncThemeColorMeta } from './lib/pwa';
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
  let updateReady = $state(false);

  // Halftone print background animation state
  let printPaused = $state(false);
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

  function applyTheme(next: ThemeMode) {
    theme = next;
    document.documentElement.dataset.theme = next;
    syncThemeColorMeta(next);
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

  onMount(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => {
      if (theme === 'auto') syncThemeColorMeta('auto');
    };
    mq.addEventListener('change', onScheme);
    const cleanupPwa = registerPwaUpdates(() => (updateReady = true));

    void (async () => {
      const saved = await idbGet<WorkspacePrefs>('workspace');
      const prefs = { ...DEFAULT_PREFS, ...saved };
      applyTheme(prefs.theme);
      view = prefs.view;
      agentFilter = prefs.agentFilter;
      selectedProject = prefs.selectedProject;
      search = prefs.search;
      prefsReady = true;
      await reloadStoreAndProjects();
    })();

    return () => {
      mq.removeEventListener('change', onScheme);
      cleanupPwa();
    };
  });
</script>

<div class="relative min-h-screen flex flex-col">
  <!-- Ambient animated Halftone κισσός (ivy) print behind the workspace (below safe area) -->
  <div
    class="fixed inset-x-0 bottom-0 pointer-events-none z-0 overflow-hidden"
    style="top: env(safe-area-inset-top, 0px);"
    aria-hidden="true"
  >
    <HalftoneCanvas background={true} paused={printPaused} heightClass="w-full h-full" />
  </div>

  <header class="cissos-header">
    <div
      class="cissos-header-inner max-w-[1440px] mx-auto w-full"
      style="padding-left: max(16px, env(safe-area-inset-left, 0px)); padding-right: max(16px, env(safe-area-inset-right, 0px));"
    >
      <div class="flex items-center gap-2 min-w-0">
        <!-- Minimalist ivy leaf (κισσός = cissos) emblem in halftone print colors -->
        <svg class="w-8 h-8 shrink-0" viewBox="0 0 32 32" aria-hidden="true">
          <circle cx="16" cy="16" r="15" fill="var(--ht-cobalt)" />
          <path
            d="M16 6.5 L18.4 12.2 L24.5 11.4 L20.8 16.5 L22.2 21.8 L16.8 19.6 L16 25.5 L15.2 19.6 L9.8 21.8 L11.2 16.5 L7.5 11.4 L13.6 12.2 Z"
            fill="var(--ht-cyan)"
          />
          <circle cx="16" cy="15.2" r="2.1" fill="#FFFFFF" />
          <circle cx="21.2" cy="9.8" r="1.8" fill="var(--ht-pink)" />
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

      <div class="flex items-center gap-1.5 sm:gap-2 shrink-0">
        <button
          class="hidden sm:inline-flex btn btn-sm md:!h-9 md:!px-4"
          onclick={() => (printPaused = !printPaused)}
          aria-label={printPaused ? 'Resume background ivy print' : 'Pause background ivy print'}
        >
          <span
            class="swatch-dot !w-2 !h-2"
            style="background: {printPaused ? 'var(--ht-pink)' : 'var(--ht-cyan)'};"
          ></span>
          <span>{printPaused ? 'Paused' : 'Ivy Print'}</span>
        </button>
        <button
          class="btn btn-sm !min-w-0 !px-3 md:!h-9 md:!px-4"
          disabled={refreshing}
          onclick={() => void refreshProject(selectedProject)}
          aria-label="Refresh context"
        >
          <svg class="w-4 h-4 md:hidden {refreshing ? 'animate-spin' : ''}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M21 12a9 9 0 1 1-2.64-6.36" />
            <path d="M21 3v6h-6" />
          </svg>
          <span class="hidden md:inline">{refreshing ? 'Syncing' : 'Refresh'}</span>
        </button>
        <button
          class="btn btn-sm !min-w-0 !px-3 md:!h-9 md:!px-4"
          onclick={cycleTheme}
          aria-label="Switch color theme"
        >
          <span class="swatch-dot !w-2 !h-2" style="background: {theme === 'dark' ? 'var(--ht-cyan)' : theme === 'light' ? 'var(--ht-pink)' : 'var(--ht-cobalt)'};"></span>
          <span class="hidden sm:inline">Theme: {themeLabel(theme)}</span>
          <span class="sm:hidden">{themeLabel(theme)}</span>
        </button>
      </div>
    </div>
  </header>

  <main
    class="relative z-10 flex-1 max-w-[1440px] mx-auto w-full px-3 sm:px-4 md:px-7 pt-4 space-y-4 md:space-y-5"
    style="padding-bottom: calc(92px + env(safe-area-inset-bottom, 0px)); padding-left: max(12px, env(safe-area-inset-left, 0px)); padding-right: max(12px, env(safe-area-inset-right, 0px));"
  >
    {#if updateReady}
      <div class="surface px-4 py-3 flex items-center justify-between gap-3 border-[var(--ht-cyan)] bg-[var(--ht-cyan-soft)]">
        <span class="text-[13px] font-semibold">Fresh update available</span>
        <button class="btn btn-sm btn-primary" onclick={() => void applyPwaUpdate()}>Reload</button>
      </div>
    {/if}

    <!-- Mobile-only compact summary strip (clean single glance on iPhone SE) -->
    <div class="md:hidden surface px-4 py-3 flex items-center justify-between gap-2">
      <div class="min-w-0">
        <div class="print-label">{viewOptions.find((o) => o.id === view)?.label}</div>
        <div class="text-[13px] font-semibold mono truncate mt-0.5">
          {summary.entries} entries · {formatTokens(summary.tokens)}
        </div>
      </div>
      {#if check}
        <span class="pill shrink-0 {check.ok ? 'pill-ok' : 'pill-err'}">
          {check.ok ? 'OK' : `${check.summary.errors} err`}
        </span>
      {/if}
    </div>

    <!-- Navigation & Filters Card -->
    <section class="surface p-3.5 sm:p-4 md:p-5 space-y-3 md:space-y-4">
      <!-- Desktop-only morph view bar (mobile uses native floating bottom tab bar) -->
      <div class="hidden md:flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-3 min-w-0">
          <span class="print-label">{viewIndex}/04</span>
          <MorphTabs
            options={viewOptions}
            value={view}
            onchange={(id) => void switchView(id)}
            variant="accent"
            ariaLabel="Workspace views"
          />
        </div>

        <div class="flex flex-wrap items-center gap-2.5 text-[12px] mono text-[var(--text-secondary)]">
          <span>{summary.entries} entries</span>
          <span>·</span>
          <span>{formatBytes(summary.bytes)}</span>
          <span>·</span>
          <span>{formatTokens(summary.tokens)}</span>
          {#if check}
            <span class="pill {check.ok ? 'pill-ok' : 'pill-err'}">
              {check.ok ? 'Check OK' : `${check.summary.errors} errors`}
            </span>
          {/if}
        </div>
      </div>

      <!-- Responsive filter grid (symmetrical on iPhone SE 375px and desktop 1440px) -->
      <div class="grid gap-2.5 lg:grid-cols-[minmax(220px,1.1fr)_1fr_auto_auto] items-center">
        <select
          class="h-[var(--h-control)] px-4 w-full min-w-0 mono truncate"
          aria-label="Project directory"
          bind:value={selectedProject}
          onchange={() => void refreshProject(selectedProject)}
        >
          {#each projects as p (p.path)}
            <option value={p.path}>{p.repo_fingerprint ?? p.path}</option>
          {/each}
        </select>

        <div class="flex items-center gap-2 min-w-0">
          <input
            type="search"
            class="h-[var(--h-control)] px-4 w-full min-w-0"
            placeholder="Filter entries"
            bind:value={search}
            aria-label="Filter context entries"
          />
          <button
            class="btn lg:hidden shrink-0 !min-w-0 !px-3.5"
            onclick={() => (confirmReset = true)}
            disabled={agentFilter === 'all' && search === ''}
          >Reset</button>
        </div>

        <!-- Horizontal scroll-snap safe margin pair on narrow phones (prevents chip #1 touching x=0) -->
        <div class="-mx-3.5 px-3.5 scroll-px-3.5 sm:mx-0 sm:px-0 overflow-x-auto flex items-center snap-strip">
          <MorphTabs
            options={agentOptions}
            value={agentFilter}
            onchange={(id) => (agentFilter = id)}
            variant="surface"
            ariaLabel="Agent filter"
          />
          <div class="shrink-0 w-1 sm:hidden" aria-hidden="true"></div>
        </div>

        <button
          class="hidden lg:inline-flex btn"
          onclick={() => (confirmReset = true)}
          disabled={agentFilter === 'all' && search === ''}
        >Reset</button>
      </div>
    </section>

    {#if error}
      <div class="surface px-4 py-3 border-[var(--ht-pink)] bg-[var(--ht-pink-soft)] text-[var(--err)] text-[13px] font-medium">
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

  <!-- Native mobile-only bottom floating tab bar -->
  <MobileTabBar
    value={view}
    onchange={(id) => void switchView(id)}
    errorCount={check?.summary.errors ?? 0}
  />
</div>

{#if confirmReset}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div bind:this={resetDialogEl} class="surface w-full max-w-[min(24rem,calc(100vw-24px))] p-6 space-y-4">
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
