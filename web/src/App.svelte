<script lang="ts">
  import { onMount } from 'svelte';
  import SessionFlowView from './components/SessionFlowView.svelte';
  import ParityMatrixView from './components/ParityMatrixView.svelte';
  import EditorView from './components/EditorView.svelte';
  import GraphView from './components/GraphView.svelte';
  import { idbGet, idbSet } from './lib/idb';
  import { formatBytes, formatTokens, getCheck, getInspect, getProjects, getSyncStatus } from './lib/api';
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
  }

  function cycleTheme() {
    const order: ThemeMode[] = ['auto', 'dark', 'light'];
    const next = order[(order.indexOf(theme) + 1) % order.length];
    applyTheme(next);
  }

  function themeLabel(mode: ThemeMode): string {
    if (mode === 'auto') return 'Theme: Auto';
    if (mode === 'dark') return 'Theme: Dark';
    return 'Theme: Light';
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
    // Reactively persist workspace settings to IndexedDB.
    void theme;
    void view;
    void agentFilter;
    void selectedProject;
    void search;
    persistPrefs();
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
        <svg class="w-6 h-6 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
          <rect x="2" y="2" width="20" height="20" rx="5" fill="var(--accent)" />
          <path d="M7 9h10M7 12h7M7 15h10" stroke="var(--accent-text)" stroke-width="1.8" stroke-linecap="round" />
        </svg>
        <span class="font-semibold text-[15px] tracking-tight whitespace-nowrap">Cissos</span>
        <span class="hidden sm:inline-flex pill pill-neutral mono">profile: {activeProfile}</span>
        {#if syncStatus}
          <span class="hidden md:inline-flex pill {syncStatus.label === 'synced' ? 'pill-ok' : syncStatus.label === 'conflict' ? 'pill-err' : syncStatus.label === 'offline' ? 'pill-neutral' : 'pill-warn'}">
            {syncStatus.label}
          </span>
        {/if}
      </div>

      <div class="flex items-center gap-2 shrink-0">
        <button class="btn" disabled={refreshing} onclick={() => void refreshProject(selectedProject)}>
          {refreshing ? 'Refreshing' : 'Refresh'}
        </button>
        <button class="btn" onclick={cycleTheme}>
          <span class="hidden sm:inline">{themeLabel(theme)}</span>
          <span class="sm:hidden">{theme}</span>
        </button>
      </div>
    </div>
  </header>

  <main class="flex-1 max-w-[1440px] mx-auto w-full px-4 md:px-6 py-4 space-y-4">
    <!-- Top metric strip + nav -->
    <div class="surface p-3 md:p-4 flex flex-col gap-3">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <nav class="flex flex-wrap items-center gap-1.5" aria-label="Views">
          {#each [
            { id: 'flow', label: 'Session Flow' },
            { id: 'parity', label: 'Parity & Drift' },
            { id: 'editor', label: 'Store Editor' },
            { id: 'graph', label: 'Graph' },
          ] as tab (tab.id)}
            <button
              class="btn !h-8 {view === tab.id ? 'btn-primary' : ''}"
              onclick={() => (view = tab.id as ViewId)}
            >{tab.label}</button>
          {/each}
        </nav>

        <div class="flex flex-wrap items-center gap-3 text-[12px] mono text-[var(--text-secondary)]">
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

      <!-- Filter toolbar -->
      <div class="grid gap-2 md:grid-cols-[minmax(220px,1.2fr)_1fr_auto_auto] items-center">
        <select
          class="h-9 px-2.5 w-full mono"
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
          class="h-9 px-3 w-full"
          placeholder="Filter files, modes, states"
          bind:value={search}
          aria-label="Filter context entries"
        />

        <div class="flex items-center gap-1">
          {#each ['all', 'claude', 'codex', 'antigravity'] as ag (ag)}
            <button
              class="btn !h-9 !px-2.5 {agentFilter === ag ? 'border-[var(--accent)] text-[var(--accent)] bg-[var(--accent-soft)]' : ''}"
              onclick={() => (agentFilter = ag)}
            >{ag === 'all' ? 'All' : ag[0].toUpperCase() + ag.slice(1)}</button>
          {/each}
        </div>

        <button class="btn !h-9" onclick={() => (confirmReset = true)} disabled={agentFilter === 'all' && search === ''}>
          Reset
        </button>
      </div>
    </div>

    {#if error}
      <div class="surface p-3 border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)] text-[13px]">
        {error}
      </div>
    {/if}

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
  </main>
</div>

{#if confirmReset}
  <div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/60" role="dialog" aria-modal="true">
    <div class="surface w-full max-w-sm p-5 space-y-4">
      <h3 class="text-[15px] font-semibold m-0">Reset filters?</h3>
      <p class="text-[13px] text-[var(--text-secondary)] m-0">
        This clears the active search query and resets the agent filter back to All.
      </p>
      <div class="flex items-center justify-end gap-2">
        <button class="btn" onclick={() => (confirmReset = false)}>Cancel</button>
        <button class="btn btn-primary" onclick={resetFilters}>Reset Filters</button>
      </div>
    </div>
  </div>
{/if}
