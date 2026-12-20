<script lang="ts">
  import { animate } from 'motion';
  import { onMount, tick } from 'svelte';
  import HalftoneCanvas from './components/HalftoneCanvas.svelte';
  import MorphTabs from './components/MorphTabs.svelte';
  import MobileTabBar from './components/MobileTabBar.svelte';
  import SelectMenu from './components/SelectMenu.svelte';
  import ProfileMenu from './components/ProfileMenu.svelte';
  import SyncSetupSheet from './components/SyncSetupSheet.svelte';
  import ThemeMenu from './components/ThemeMenu.svelte';
  import SessionFlowView from './components/SessionFlowView.svelte';
  import ParityMatrixView from './components/ParityMatrixView.svelte';
  import EditorView from './components/EditorView.svelte';
  import GraphView from './components/GraphView.svelte';
  import { idbGet, idbSet } from './lib/idb';
  import { subscribeContextEvents } from './lib/events';
  import { applyPwaUpdate, registerPwaUpdates, syncThemeColorMeta } from './lib/pwa';
  import {
    formatBytes,
    formatTokens,
    getCheck,
    getInspect,
    getProjects,
    getSyncStatus,
    prefersReducedMotion,
    syncDisplayLabel,
    syncTooltip,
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
  let profiles = $state<string[]>(['personal']);
  let activeProfile = $state<string>('personal');
  let report = $state<InspectReport | null>(null);
  let check = $state<CheckReport | null>(null);
  let syncStatus = $state<SyncStatus | null>(null);
  let error = $state<string | null>(null);
  let confirmReset = $state(false);
  let syncSheetOpen = $state(false);
  let prefsReady = $state(false);
  let updateReady = $state(false);
  let liveConnected = $state(false);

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
      selectedProfile: activeProfile,
      search,
    });
  }

  $effect(() => {
    void theme;
    void view;
    void agentFilter;
    void selectedProject;
    void activeProfile;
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

  $effect(() => {
    const project = selectedProject;
    if (!prefsReady || !project) {
      liveConnected = false;
      return;
    }
    return subscribeContextEvents(
      project,
      () => void refreshProject(project),
      (ok) => (liveConnected = ok)
    );
  });

  async function refreshProject(projectPath: string) {
    if (!projectPath) return;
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
    }
  }

  async function reloadStoreAndProjects() {
    try {
      const res = await getProjects();
      projects = res.projects;
      storeFiles = res.store_files;
      profiles = res.profiles && res.profiles.length > 0 ? res.profiles : [res.active_profile];
      if (!profiles.includes(activeProfile)) {
        activeProfile = res.active_profile;
      }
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
      if (prefs.selectedProfile) activeProfile = prefs.selectedProfile;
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
    <HalftoneCanvas background={true} heightClass="w-full h-full" />
  </div>

  <header class="cissos-header">
    <div
      class="cissos-header-inner max-w-[1440px] mx-auto w-full"
      style="padding-left: max(16px, env(safe-area-inset-left, 0px)); padding-right: max(16px, env(safe-area-inset-right, 0px));"
    >
      <div class="flex items-center gap-3 min-w-0 shrink">
        <!-- Cissos sculpted halftone ivy app icon -->
        <img
          src="/cissos-icon-192.png"
          alt="Cissos"
          class="w-8 h-8 rounded-[9px] shrink-0 block border border-[var(--border)] bg-white"
          width="32"
          height="32"
        />
        <span class="font-display font-bold text-[22px] tracking-tight whitespace-nowrap shrink-0">Cissos</span>
        <ProfileMenu
          {profiles}
          value={activeProfile}
          onChange={(next, updated) => {
            if (updated) profiles = updated;
            activeProfile = next;
          }}
        />
        {#if syncStatus}
          <button
            type="button"
            class="hidden lg:inline-flex pill shrink-0 cursor-pointer transition-colors hover:border-[var(--accent)] {syncStatus.label === 'synced' ? 'pill-ok' : syncStatus.label === 'conflict' ? 'pill-err' : syncStatus.label === 'local' || syncStatus.label === 'offline' ? 'pill-neutral' : 'pill-warn'}"
            title="Manage Git sync and backups"
            onclick={() => (syncSheetOpen = true)}
          >
            <span class="swatch-dot !w-1.5 !h-1.5" style="background: currentColor;"></span>
            {syncDisplayLabel(syncStatus.label)}
          </button>
        {/if}
      </div>

      <div class="flex items-center gap-2 shrink-0">
        {#if liveConnected}
          <span class="hidden sm:inline-flex pill pill-ok" title="Event-driven live updates active (zero polling)">
            <span class="swatch-dot !w-1.5 !h-1.5" style="background: currentColor;"></span>
            Live
          </span>
        {/if}
        <ThemeMenu value={theme} onchange={applyTheme} />
      </div>
    </div>
  </header>

  <main
    class="relative z-10 flex-1 max-w-[1440px] mx-auto w-full px-3 sm:px-4 md:px-7 pt-4 space-y-4 md:space-y-5"
    style="padding-bottom: calc(92px + env(safe-area-inset-bottom, 0px)); padding-left: max(12px, env(safe-area-inset-left, 0px)); padding-right: max(12px, env(safe-area-inset-right, 0px));"
  >
    {#if updateReady}
      <div class="surface px-4 py-3 flex items-center justify-between gap-3 border-[var(--ht-cyan)] bg-[var(--ht-cyan-soft)]">
        <span class="text-[14px] font-semibold">Fresh update available</span>
        <button class="btn btn-sm btn-primary" onclick={() => void applyPwaUpdate()}>Reload</button>
      </div>
    {/if}

  <!-- Mobile-only compact summary strip (clean single glance on iPhone SE) -->
    <div class="md:hidden surface px-4 py-3.5 flex items-center justify-between gap-2">
      <div class="min-w-0">
        <div class="print-label">{viewOptions.find((o) => o.id === view)?.label}</div>
        <div class="text-[14px] font-semibold num truncate mt-0.5">
          {summary.entries} entries · {formatTokens(summary.tokens)}
        </div>
      </div>
      {#if check}
        <span class="pill shrink-0 {check.ok ? 'pill-ok' : 'pill-err'}">
          {check.ok ? 'OK' : `${check.summary.errors} ${check.summary.errors === 1 ? 'error' : 'errors'}`}
        </span>
      {/if}
    </div>

    <!-- Navigation & Filters Card -->
    <section class="surface p-3.5 sm:p-4 md:p-5 space-y-3 md:space-y-4">
      <!-- Desktop-only morph view bar (mobile uses native floating bottom tab bar) -->
      <div class="hidden md:flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap items-center gap-3 min-w-0">
          <span class="print-label num">{viewIndex}/04</span>
          <MorphTabs
            options={viewOptions}
            value={view}
            onchange={(id) => void switchView(id)}
            variant="accent"
            ariaLabel="Workspace views"
          />
        </div>

        <div class="flex flex-wrap items-center gap-2.5 text-[13px] num text-[var(--text-secondary)]">
          <span>{summary.entries} entries</span>
          <span>·</span>
          <span>{formatBytes(summary.bytes)}</span>
          <span>·</span>
          <span>{formatTokens(summary.tokens)}</span>
          {#if check}
            <span class="pill {check.ok ? 'pill-ok' : 'pill-err'}">
              {check.ok ? 'Check OK' : `${check.summary.errors} ${check.summary.errors === 1 ? 'error' : 'errors'}`}
            </span>
          {/if}
        </div>
      </div>

      <!-- Responsive filter grid (symmetrical on iPhone SE 375px and desktop 1440px) -->
      <div class="grid gap-2.5 lg:grid-cols-[minmax(220px,1.1fr)_1fr_auto_auto] items-center">
        <SelectMenu
          ariaLabel="Project directory"
          options={projects.map((p) => ({
            value: p.path,
            label: p.repo_fingerprint ?? p.path,
            sublabel: p.repo_fingerprint ? p.path : undefined,
          }))}
          value={selectedProject}
          onchange={(next) => {
            selectedProject = next;
            void refreshProject(next);
          }}
        />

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
      <div class="surface px-4 py-3 border-[var(--ht-pink)] bg-[var(--ht-pink-soft)] text-[var(--err)] text-[14px] font-medium">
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
          {activeProfile}
          {search}
          onRefresh={() => void reloadStoreAndProjects()}
        />
      {:else if view === 'editor'}
        <EditorView
          files={storeFiles}
          {syncStatus}
          onOpenSync={() => (syncSheetOpen = true)}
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

<SyncSetupSheet
  open={syncSheetOpen}
  status={syncStatus}
  onClose={() => (syncSheetOpen = false)}
  onChange={(next) => (syncStatus = next)}
/>

{#if confirmReset}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div bind:this={resetDialogEl} class="surface w-full max-w-[min(24rem,calc(100vw-24px))] p-6 space-y-4">
      <div class="flex items-center justify-between">
        <span class="stamp">Confirm</span>
      </div>
      <h3 class="text-[20px] font-bold tracking-tight m-0">Reset filters?</h3>
      <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
        This clears your search query and switches the agent filter back to All.
      </p>
      <div class="flex items-center justify-end gap-2 pt-1">
        <button class="btn" onclick={() => (confirmReset = false)}>Cancel</button>
        <button class="btn btn-pink" onclick={resetFilters}>Reset Filters</button>
      </div>
    </div>
  </div>
{/if}
