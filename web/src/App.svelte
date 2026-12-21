<script lang="ts">
  import { animate } from 'motion';
  import {
    AlertCircle,
    CheckCircle2,
    Cloud,
    CloudAlert,
    FileCode2,
    GitCompareArrows,
    HardDrive,
    Menu,
    Network,
    RotateCcw,
    Search,
    Workflow,
    X,
  } from '@lucide/svelte';
  import { onMount, tick } from 'svelte';
  import HalftoneCanvas from './components/HalftoneCanvas.svelte';
  import MorphTabs from './components/MorphTabs.svelte';
  import MobileTabBar from './components/MobileTabBar.svelte';
  import SelectMenu from './components/SelectMenu.svelte';
  import ProfileMenu from './components/ProfileMenu.svelte';
  import ActionSheet from './components/ActionSheet.svelte';
  import FileEditorSheet from './components/FileEditorSheet.svelte';
  import FindingsSheet from './components/FindingsSheet.svelte';
  import BackupsSheet from './components/BackupsSheet.svelte';
  import SyncSetupSheet from './components/SyncSetupSheet.svelte';
  import LanguageMenu from './components/LanguageMenu.svelte';
  import ThemeMenu from './components/ThemeMenu.svelte';
  import MobileNavDrawer from './components/MobileNavDrawer.svelte';
  import BrandIcon from './components/BrandIcon.svelte';
  import LoadingPulse from './components/LoadingPulse.svelte';
  import Footer from './components/Footer.svelte';
  import DocPageView from './components/DocPageView.svelte';
  import InstallAppSheet from './components/InstallAppSheet.svelte';
  import SessionFlowView from './components/SessionFlowView.svelte';
  import ParityMatrixView from './components/ParityMatrixView.svelte';
  import EditorView from './components/EditorView.svelte';
  import GraphView from './components/GraphView.svelte';
  import { idbGet, idbSet } from './lib/idb';
  import { IS_DEMO } from './lib/demoData';
  import { subscribeContextEvents } from './lib/events';
  import { setLocalePreference, t } from './lib/i18n.svelte';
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
  } from './lib/api';
  import type {
    CheckReport,
    DocPageId,
    InspectReport,
    LocalePreference,
    ProjectReport,
    SyncStatus,
    ThemeMode,
    ViewId,
    WorkspacePrefs,
  } from './lib/types';

  interface BeforeInstallPromptEvent extends Event {
    prompt: () => Promise<void>;
    userChoice: Promise<{ outcome: 'accepted' | 'dismissed' }>;
  }

  const DOC_PATHS: Record<string, DocPageId> = {
    '/why': 'why',
    '/privacy': 'privacy',
    '/terms': 'terms',
    '/manual': 'manual',
    '/uninstall': 'uninstall',
  };

  function readDocFromUrl(): DocPageId | null {
    if (typeof window === 'undefined') return null;
    const clean = window.location.pathname.replace(/\/+$/, '');
    return DOC_PATHS[clean] ?? null;
  }

  function detectStandaloneInstalled(): boolean {
    if (typeof window === 'undefined') return false;
    return (
      window.matchMedia('(display-mode: standalone)').matches ||
      window.matchMedia('(display-mode: fullscreen)').matches ||
      Boolean((navigator as Navigator & { standalone?: boolean }).standalone)
    );
  }

  const DEFAULT_PREFS: WorkspacePrefs = {
    theme: 'auto',
    language: 'auto',
    view: 'flow',
    agentFilter: 'all',
    selectedProject: '',
    search: '',
  };

  let theme = $state<ThemeMode>('auto');
  let language = $state<LocalePreference>('auto');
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
  let findingsOpen = $state(false);
  let syncSheetOpen = $state(false);
  let backupsSheetOpen = $state(false);
  let activeDoc = $state<DocPageId | null>(readDocFromUrl());
  let isInstalled = $state(detectStandaloneInstalled());
  let installSheetOpen = $state(false);
  let mobileMenuOpen = $state(false);
  let profileMenuRef = $state<ReturnType<typeof ProfileMenu> | null>(null);
  let deferredPrompt = $state<BeforeInstallPromptEvent | null>(null);
  let editorSheet = $state<{ open: boolean; path: string | null; title?: string }>({
    open: false,
    path: null,
  });
  let prefsReady = $state(false);

  function openContextFile(path: string, title?: string) {
    editorSheet = { open: true, path, title };
  }
  let updateReady = $state(false);
  let liveConnected = $state(false);
  let initialLoading = $state(true);
  let switchingProject = $state(false);
  let summaryEl = $state<HTMLElement | null>(null);
  let mobileSummaryEl = $state<HTMLElement | null>(null);
  let viewLoading = $derived(initialLoading || switchingProject);
  let refreshSeq = 0;

  let viewContainer = $state<HTMLElement | null>(null);

  const viewOptions = $derived([
    { id: 'flow', label: t('nav.flow'), icon: Workflow },
    { id: 'parity', label: t('nav.parity'), icon: GitCompareArrows },
    { id: 'editor', label: t('nav.editor'), icon: FileCode2 },
    { id: 'graph', label: t('nav.graph'), icon: Network },
  ]);

  const agentOptions = $derived.by(() => {
    const counts: Record<string, number> = {};
    if (report) {
      for (const a of report.agents) {
        counts[a.agent] = a.entry_count;
      }
    }
    return [
      { id: 'all', label: t('common.all') },
      { id: 'claude', label: 'Claude', agent: 'claude', count: counts.claude },
      { id: 'codex', label: 'Codex', agent: 'codex', count: counts.codex },
      { id: 'antigravity', label: 'Antigravity', agent: 'antigravity', count: counts.antigravity },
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

  function applyLanguage(next: LocalePreference) {
    language = next;
    setLocalePreference(next);
  }

  async function openDoc(doc: DocPageId) {
    if (activeDoc === doc) {
      window.scrollTo({ top: 0, behavior: 'smooth' });
      return;
    }
    activeDoc = doc;
    if (!IS_DEMO) {
      const targetPath = `/${doc}`;
      if (window.location.pathname !== targetPath) {
        window.history.pushState({ doc }, '', targetPath);
      }
    }
    window.scrollTo({ top: 0 });
    await tick();
    if (viewContainer && !prefersReducedMotion()) {
      animate(
        viewContainer,
        { opacity: [0.55, 1], transform: ['translateY(10px) scale(0.994)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 380, damping: 38, mass: 1 }
      );
    }
  }

  async function closeDoc() {
    if (!activeDoc) return;
    activeDoc = null;
    if (!IS_DEMO && window.location.pathname !== '/') {
      window.history.pushState({}, '', '/');
    }
    window.scrollTo({ top: 0 });
    await tick();
    if (viewContainer && !prefersReducedMotion()) {
      animate(
        viewContainer,
        { opacity: [0.55, 1], transform: ['translateY(8px) scale(0.994)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 380, damping: 38, mass: 1 }
      );
    }
  }

  async function triggerInstall() {
    if (deferredPrompt) {
      try {
        await deferredPrompt.prompt();
        const choice = await deferredPrompt.userChoice;
        if (choice.outcome === 'accepted') {
          isInstalled = true;
          deferredPrompt = null;
        }
      } catch {
        installSheetOpen = true;
      }
      return;
    }
    installSheetOpen = true;
  }

  async function switchView(nextId: string) {
    if (activeDoc) {
      await closeDoc();
    }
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
      language,
      view,
      agentFilter,
      selectedProject,
      selectedProfile: activeProfile,
      search,
    });
  }

  $effect(() => {
    void theme;
    void language;
    void view;
    void agentFilter;
    void selectedProject;
    void activeProfile;
    void search;
    persistPrefs();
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

  async function animateSummaryIn() {
    if (prefersReducedMotion()) return;
    await tick();
    for (const el of [summaryEl, mobileSummaryEl]) {
      if (!el) continue;
      animate(
        el,
        { opacity: [0.35, 1], transform: ['translateY(4px)', 'translateY(0px)'] },
        { type: 'spring', stiffness: 420, damping: 34, mass: 0.8 }
      );
    }
  }

  let lastDataSig = '';

  function computeDataSig(
    insp: InspectReport | null,
    chk: CheckReport | null,
    sync: SyncStatus | null
  ): string {
    if (!insp) return '';
    const entries = insp.agents.reduce((n, a) => n + (a.entries?.length ?? 0), 0);
    const bytes = insp.agents.reduce((n, a) => n + (a.total_bytes ?? 0), 0);
    const pubs = insp.agents
      .flatMap((a) => a.entries.map((e) => `${e.publisher ?? ''}:${e.publisher_name ?? ''}:${e.sync_state}`))
      .join(',');
    return `${entries}|${bytes}|${chk?.summary.errors ?? 0}|${chk?.summary.warnings ?? 0}|${sync?.label ?? ''}|${pubs.length}:${pubs.slice(0, 120)}`;
  }

  async function animateLiveUpdate() {
    await tick();
    if (prefersReducedMotion()) return;
    for (const el of [summaryEl, mobileSummaryEl]) {
      if (!el) continue;
      animate(
        el,
        { opacity: [0.55, 1], transform: ['scale(0.975)', 'scale(1)'] },
        { type: 'spring', stiffness: 460, damping: 28, mass: 0.72 }
      );
    }
    if (viewContainer) {
      animate(
        viewContainer,
        { opacity: [0.72, 1], transform: ['translateY(6px) scale(0.994)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 400, damping: 32, mass: 0.85 }
      );
    }
  }

  async function refreshProject(projectPath: string, showLoading = false, forcePulse = false) {
    if (!projectPath) return;
    const mySeq = ++refreshSeq;
    error = null;
    if (showLoading) switchingProject = true;
    try {
      const [insp, chk, sync] = await Promise.all([
        getInspect(projectPath, 'all'),
        getCheck(projectPath, 'all'),
        getSyncStatus(),
      ]);
      if (mySeq !== refreshSeq) return;
      const nextSig = computeDataSig(insp, chk, sync);
      const changed = Boolean(lastDataSig && nextSig !== lastDataSig);
      lastDataSig = nextSig;
      report = insp;
      check = chk;
      syncStatus = sync;
      if (showLoading) {
        void animateSummaryIn();
      } else if (changed || forcePulse) {
        void animateLiveUpdate();
      }
    } catch (e) {
      if (mySeq !== refreshSeq) return;
      error = e instanceof Error ? e.message : 'Failed to load context';
    } finally {
      if (showLoading && mySeq === refreshSeq) {
        switchingProject = false;
      }
    }
  }

  async function reloadStoreAndProjects(isInitial = false) {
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
        await refreshProject(selectedProject, false);
      }
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to connect to Cissos server';
    } finally {
      if (isInitial) {
        initialLoading = false;
        void animateSummaryIn();
      }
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

    const standaloneMq = window.matchMedia('(display-mode: standalone)');
    const onStandalone = (ev: MediaQueryListEvent) => {
      if (ev.matches) isInstalled = true;
    };
    standaloneMq.addEventListener('change', onStandalone);

    const onBeforeInstall = (e: Event) => {
      e.preventDefault();
      deferredPrompt = e as BeforeInstallPromptEvent;
      isInstalled = false;
    };
    const onAppInstalled = () => {
      isInstalled = true;
      deferredPrompt = null;
      installSheetOpen = false;
    };
    const onPopState = () => {
      activeDoc = readDocFromUrl();
      window.scrollTo({ top: 0 });
    };

    window.addEventListener('beforeinstallprompt', onBeforeInstall);
    window.addEventListener('appinstalled', onAppInstalled);
    window.addEventListener('popstate', onPopState);

    const navAny = navigator as Navigator & { getInstalledRelatedApps?: () => Promise<unknown[]> };
    if (typeof navAny.getInstalledRelatedApps === 'function') {
      navAny
        .getInstalledRelatedApps()
        .then((apps) => {
          if (Array.isArray(apps) && apps.length > 0) {
            isInstalled = true;
          }
        })
        .catch(() => {});
    }

    const cleanupPwa = registerPwaUpdates(() => (updateReady = true));

    void (async () => {
      const saved = await idbGet<WorkspacePrefs>('workspace');
      const prefs = { ...DEFAULT_PREFS, ...saved };
      applyTheme(prefs.theme);
      applyLanguage(prefs.language ?? 'auto');
      view = prefs.view;
      agentFilter = prefs.agentFilter;
      selectedProject = prefs.selectedProject;
      if (prefs.selectedProfile) activeProfile = prefs.selectedProfile;
      search = prefs.search;
      prefsReady = true;
      await reloadStoreAndProjects(true);
    })();

    return () => {
      mq.removeEventListener('change', onScheme);
      standaloneMq.removeEventListener('change', onStandalone);
      window.removeEventListener('beforeinstallprompt', onBeforeInstall);
      window.removeEventListener('appinstalled', onAppInstalled);
      window.removeEventListener('popstate', onPopState);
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

  {#if IS_DEMO}
    <div
      class="cissos-demo-banner relative overflow-hidden w-full border-b border-black/10 text-[var(--err-text)] z-[41]"
      style="background: var(--err); padding-top: calc(env(safe-area-inset-top, 0px) + min(env(safe-area-inset-top, 0px) * 0.3, 18px));"
      role="status"
    >
      <span class="cissos-demo-shimmer pointer-events-none" aria-hidden="true"></span>
      <div
        class="relative z-10 max-w-[1440px] mx-auto px-4 md:px-7 py-2 flex flex-wrap items-center justify-center gap-x-2.5 gap-y-1.5 text-[13px] leading-snug text-center"
      >
        <span class="inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-bold uppercase tracking-[0.06em] border border-white/35 bg-white/10">
          {t('demo.badge')}
        </span>
        <span class="font-medium">{t('demo.text')}</span>
        <a
          href="https://github.com/oushima/cissos-agent-context-manager#quick-start"
          target="_blank"
          rel="noopener noreferrer"
          class="inline-flex items-center px-2.5 py-0.5 rounded-full text-[12px] font-semibold bg-white text-[#18181b] no-underline hover:opacity-90 transition-opacity shrink-0"
        >
          {t('demo.cta')}
        </a>
      </div>
    </div>
  {/if}

  <header class="cissos-header" data-demo={IS_DEMO ? 'true' : undefined}>
    <div
      class="cissos-header-inner max-w-[1440px] mx-auto w-full"
      style="padding-left: max(16px, env(safe-area-inset-left, 0px)); padding-right: max(16px, env(safe-area-inset-right, 0px));"
    >
      <div class="flex items-center gap-2 sm:gap-3 min-w-0 shrink">
        <!-- Cissos sculpted halftone ivy app icon (click returns to main workspace) -->
        <button
          type="button"
          class="flex items-center gap-2 sm:gap-2.5 border-0 bg-transparent p-0 cursor-pointer shrink-0 text-[var(--text-primary)]"
          onclick={() => void closeDoc()}
          aria-label="Cissos home"
        >
          <BrandIcon sizeClass="w-7 h-7 sm:w-8 sm:h-8" radiusClass="rounded-[8px] sm:rounded-[9px]" />
          <span class="font-display font-bold text-[19px] sm:text-[22px] tracking-tight whitespace-nowrap shrink-0">Cissos</span>
        </button>
        <div class="hidden sm:block shrink-0">
          <ProfileMenu
            bind:this={profileMenuRef}
            {profiles}
            value={activeProfile}
            onChange={(next, updated) => {
              if (updated) profiles = updated;
              activeProfile = next;
            }}
          />
        </div>
        {#if syncStatus}
          <button
            type="button"
            class="hidden lg:inline-flex btn !min-w-0 !px-4 shrink-0 text-[14px] font-medium"
            title="Manage Git sync and backups"
            onclick={() => (syncSheetOpen = true)}
          >
            {#if syncStatus.label === 'synced'}
              <Cloud size={18} strokeWidth={1.9} style="color: var(--ok);" class="shrink-0" />
            {:else if syncStatus.label === 'conflict'}
              <CloudAlert size={18} strokeWidth={1.9} style="color: var(--err);" class="shrink-0" />
            {:else if syncStatus.label === 'local' || syncStatus.label === 'offline'}
              <HardDrive size={18} strokeWidth={1.9} class="opacity-65 shrink-0" />
            {:else}
              <Cloud size={18} strokeWidth={1.9} style="color: var(--warn);" class="shrink-0" />
            {/if}
            {syncDisplayLabel(syncStatus.label)}
          </button>
        {/if}
      </div>

      <div class="flex items-center gap-1.5 sm:gap-2 shrink-0">
        {#if liveConnected}
          <span
            class="hidden xl:inline-flex pill pill-ok !h-[var(--h-control)] !px-3.5 !text-[length:var(--text-meta)] !font-semibold shrink-0"
            title="Event-driven live updates active (zero polling)"
          >
            <span class="swatch-dot !w-2 !h-2" style="background: currentColor;"></span>
            {t('nav.live')}
          </span>
        {/if}
        {#if !isInstalled}
          <button
            type="button"
            class="btn btn-primary !h-9 !w-auto !pl-2 !pr-3.5 sm:!pl-2.5 sm:!pr-4 md:!h-[var(--h-control)] md:!pl-2.5 md:!pr-4 shrink-0 gap-1.5 sm:gap-2"
            aria-label={t('pwa.installAria')}
            title={t('pwa.installAria')}
            onclick={() => void triggerInstall()}
          >
            <BrandIcon
              sizeClass="w-5 h-5 md:w-6 md:h-6"
              radiusClass="rounded-[6px] md:rounded-[7px]"
              alt=""
              px={24}
              border={false}
            />
            <span>{t('pwa.install')}</span>
          </button>
        {/if}
        <div class="hidden sm:flex items-center gap-2 shrink-0">
          <LanguageMenu value={language} onchange={applyLanguage} />
          <ThemeMenu value={theme} onchange={applyTheme} />
        </div>
        <button
          type="button"
          class="sm:hidden btn !h-9 !w-9 !p-0 !min-w-0 shrink-0"
          aria-label={t('nav.menu')}
          aria-expanded={mobileMenuOpen}
          onclick={() => (mobileMenuOpen = true)}
        >
          <Menu size={19} strokeWidth={2} />
        </button>
      </div>
    </div>
  </header>

  <main
    class="relative z-10 flex-1 max-w-[1440px] mx-auto w-full px-3 sm:px-4 md:px-7 pt-4 space-y-4 md:space-y-5"
    style="padding-bottom: calc(92px + env(safe-area-inset-bottom, 0px)); padding-left: max(12px, env(safe-area-inset-left, 0px)); padding-right: max(12px, env(safe-area-inset-right, 0px));"
  >
    {#if updateReady}
      <div class="surface-pill-card p-[var(--card-pad)] flex items-center justify-between gap-3 border-[var(--ht-cyan)] bg-[var(--ht-cyan-soft)]">
        <span class="text-[14px] font-semibold">{t('common.updateReady')}</span>
        <button class="btn btn-primary" onclick={() => void applyPwaUpdate()}>{t('common.reload')}</button>
      </div>
    {/if}

    {#if activeDoc}
      <div bind:this={viewContainer} class="min-w-0 w-full">
        <DocPageView
          docId={activeDoc}
          onBack={() => void closeDoc()}
          onSelectDoc={(doc) => void openDoc(doc)}
        />
      </div>
    {:else}
      <!-- Mobile-only compact summary strip (single clean row — Profile/Sync/Language/Theme live in the motion side menu) -->
      <div class="md:hidden surface px-4 py-3.5 min-w-0 w-full">
        <div class="flex items-center justify-between gap-2 min-w-0">
          <div class="min-w-0" bind:this={mobileSummaryEl}>
            <div class="print-label">{viewOptions.find((o) => o.id === view)?.label}</div>
            {#if viewLoading}
              <div class="mt-1">
                <LoadingPulse label={t('summary.loading')} size="sm" />
              </div>
            {:else}
              <div class="text-[14px] font-semibold num truncate mt-0.5">
                {t('summary.entries', { n: summary.entries })} · {formatTokens(summary.tokens)}
              </div>
            {/if}
          </div>
          {#if viewLoading}
            <span class="skel h-[var(--h-pill)] w-20 rounded-full shrink-0" aria-hidden="true"></span>
          {:else if check}
            <button
              type="button"
              class="pill shrink-0 cursor-pointer transition-opacity hover:opacity-85 {check.ok ? 'pill-ok' : 'pill-err'}"
              onclick={() => (findingsOpen = true)}
              title={t('findings.title')}
            >
              {check.ok ? t('summary.checkOk') : check.summary.errors === 1 ? t('summary.errorOne') : t('summary.errorMany', { n: check.summary.errors })}
            </button>
          {/if}
        </div>
      </div>

      <!-- Navigation & Filters Card -->
      <section class="surface-pill-card p-[var(--card-pad)] space-y-3 md:space-y-4 min-w-0 w-full">
        <!-- Desktop-only morph view bar (mobile uses native floating bottom tab bar) -->
        <div class="hidden md:flex flex-wrap items-center justify-between gap-3">
          <div class="flex flex-wrap items-center gap-3 min-w-0">
            <MorphTabs
              options={viewOptions}
              value={view}
              onchange={(id) => void switchView(id)}
              variant="accent"
              ariaLabel="Workspace views"
            />
          </div>

          <div bind:this={summaryEl} class="flex flex-wrap items-center gap-2.5 text-[14px] num text-[var(--text-secondary)]">
            {#if viewLoading}
              <LoadingPulse label={t('summary.loading')} size="sm" />
              <span class="skel h-[var(--h-control)] w-24 rounded-full" aria-hidden="true"></span>
            {:else}
              <span>{t('summary.entries', { n: summary.entries })}</span>
              <span>·</span>
              <span>{formatBytes(summary.bytes)}</span>
              <span>·</span>
              <span>{formatTokens(summary.tokens)}</span>
              {#if check}
                <button
                  type="button"
                  class="pill !h-[var(--h-control)] !px-4 !text-[length:var(--text-meta)] !font-semibold cursor-pointer transition-opacity hover:opacity-85 {check.ok ? 'pill-ok' : 'pill-err'}"
                  style="color: {check.ok ? 'var(--ok)' : 'var(--err)'};"
                  onclick={() => (findingsOpen = true)}
                  title={t('findings.title')}
                >
                  {#if check.ok}
                    <CheckCircle2 size={16} strokeWidth={2} class="shrink-0" />
                    {t('summary.checkOk')}
                  {:else}
                    <AlertCircle size={16} strokeWidth={2} class="shrink-0" />
                    {check.summary.errors === 1 ? t('summary.errorOne') : t('summary.errorMany', { n: check.summary.errors })}
                  {/if}
                </button>
              {/if}
            {/if}
          </div>
        </div>

        <!-- Responsive filter grid (symmetrical on iPhone SE 375px and desktop 1440px) -->
        <div class="grid gap-2.5 lg:grid-cols-[minmax(220px,1.1fr)_1fr_auto_auto] items-center min-w-0">
          <SelectMenu
            ariaLabel="Project directory"
            options={projects.map((p) => {
              const base = p.path.split(/[\\/]/).filter(Boolean).pop() ?? p.path;
              return {
                value: p.path,
                label: p.repo_fingerprint ?? base,
                sublabel: p.path,
              };
            })}
            value={selectedProject}
            onchange={(next) => {
              if (next === selectedProject) return;
              selectedProject = next;
              void refreshProject(next, true);
            }}
          />

          <div class="flex items-center gap-2 min-w-0">
            <div class="relative flex-1 min-w-0">
              <Search size={18} strokeWidth={1.9} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-muted)] pointer-events-none" />
              <input
                type="search"
                class="h-[var(--h-control)] !pl-10 {search ? '!pr-10' : '!pr-4'} w-full min-w-0"
                placeholder={t('common.filterEntries')}
                bind:value={search}
                aria-label={t('common.filterEntries')}
              />
              {#if search}
                <button
                  type="button"
                  class="absolute right-2 top-1/2 -translate-y-1/2 w-[26px] h-[26px] rounded-full flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--bg-subtle)] hover:text-[var(--text-primary)] cursor-pointer border-0 bg-transparent transition-colors"
                  aria-label={t('common.clearSearch')}
                  onclick={() => (search = '')}
                >
                  <X size={15} strokeWidth={2.1} />
                </button>
              {/if}
            </div>
            <button
              class="btn lg:hidden shrink-0 !min-w-0 !px-3.5"
              onclick={() => (confirmReset = true)}
              disabled={agentFilter === 'all' && search === ''}
            >
              <RotateCcw size={17} strokeWidth={1.9} />
              {t('common.reset')}
            </button>
          </div>

          <!-- Horizontal scroll-snap safe margin pair on narrow phones (prevents chip #1 touching x=0) -->
          <div class="-mx-[var(--card-pad)] px-[var(--card-pad)] scroll-px-[var(--card-pad)] sm:mx-0 sm:px-0 sm:scroll-px-0 items-center snap-strip min-w-0">
            <MorphTabs
              options={agentOptions}
              value={agentFilter}
              onchange={(id) => (agentFilter = id)}
              variant="surface"
              ariaLabel={t('flow.agent')}
            />
            <div class="shrink-0 w-[var(--card-pad)] sm:hidden" aria-hidden="true"></div>
          </div>

          <button
            class="hidden lg:inline-flex btn"
            onclick={() => (confirmReset = true)}
            disabled={agentFilter === 'all' && search === ''}
          >
            <RotateCcw size={17} strokeWidth={1.9} />
            {t('common.reset')}
          </button>
        </div>
      </section>

      {#if error}
        <div class="surface px-4 py-3 border-[var(--ht-pink)] bg-[var(--ht-pink-soft)] text-[var(--err)] text-[14px] font-medium">
          {error}
        </div>
      {/if}

      <div bind:this={viewContainer} class="min-w-0 w-full">
        {#if view === 'flow'}
          <SessionFlowView
            {report}
            loading={viewLoading}
            {agentFilter}
            {search}
            onOpenFile={(path, title) => openContextFile(path, title)}
          />
        {:else if view === 'parity'}
          <ParityMatrixView
            {report}
            {check}
            loading={viewLoading}
            {agentFilter}
            {activeProfile}
            {search}
            onOpenFile={(path, title) => openContextFile(path, title)}
            onOpenFindings={() => (findingsOpen = true)}
            onRefresh={() => void reloadStoreAndProjects()}
          />
        {:else if view === 'editor'}
          <EditorView
            files={storeFiles}
            loading={initialLoading}
            {syncStatus}
            onOpenSync={() => (syncSheetOpen = true)}
            onSyncChange={(s) => (syncStatus = s)}
            onSaved={() => void reloadStoreAndProjects()}
          />
        {:else if view === 'graph'}
          <GraphView
            {report}
            loading={viewLoading}
            project={selectedProject}
            onOpenFile={(path, title) => openContextFile(path, title)}
            onDeleted={() => void refreshProject(selectedProject, false)}
          />
        {/if}
      </div>

      <Footer {activeDoc} onOpenDoc={(doc) => void openDoc(doc)} />
    {/if}
  </main>

  <!-- Native mobile-only bottom floating tab bar (hidden on dedicated doc pages) -->
  {#if !activeDoc}
    <MobileTabBar
      value={view}
      onchange={(id) => void switchView(id)}
      errorCount={check?.summary.errors ?? 0}
    />
  {/if}
</div>

<MobileNavDrawer
  open={mobileMenuOpen}
  {profiles}
  {activeProfile}
  {language}
  {theme}
  {syncStatus}
  {isInstalled}
  onClose={() => (mobileMenuOpen = false)}
  onSelectProfile={(prof) => (activeProfile = prof)}
  onCreateProfile={() => profileMenuRef?.openCreate()}
  onSelectLanguage={applyLanguage}
  onSelectTheme={applyTheme}
  onOpenSync={() => (syncSheetOpen = true)}
  onInstall={() => void triggerInstall()}
  onOpenDoc={(doc) => void openDoc(doc)}
/>

<InstallAppSheet
  open={installSheetOpen}
  canPrompt={deferredPrompt !== null}
  onInstall={() => {
    installSheetOpen = false;
    void triggerInstall();
  }}
  onOpenUninstall={() => void openDoc('uninstall')}
  onClose={() => (installSheetOpen = false)}
/>

<FileEditorSheet
  open={editorSheet.open}
  project={selectedProject}
  path={editorSheet.path}
  title={editorSheet.title}
  onClose={() => (editorSheet = { ...editorSheet, open: false })}
  onSaved={() => void refreshProject(selectedProject)}
/>

<FindingsSheet
  open={findingsOpen}
  {check}
  projectPath={selectedProject}
  onClose={() => (findingsOpen = false)}
  onOpenFile={(path, title) => openContextFile(path, title)}
  onOpenParity={() => void switchView('parity')}
  onAutoFix={() => void switchView('editor')}
/>

<SyncSetupSheet
  open={syncSheetOpen}
  status={syncStatus}
  onClose={() => (syncSheetOpen = false)}
  onChange={(next) => (syncStatus = next)}
  onOpenBackups={() => (backupsSheetOpen = true)}
/>

<BackupsSheet
  open={backupsSheetOpen}
  onClose={() => (backupsSheetOpen = false)}
/>

<ActionSheet
  open={confirmReset}
  title={t('reset.title')}
  subtitle={t('reset.subtitle')}
  maxWidthClass="md:max-w-[24rem]"
  onClose={() => (confirmReset = false)}
>
  <p class="text-[15px] text-[var(--text-secondary)] leading-relaxed m-0">
    {t('reset.body')}
  </p>
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (confirmReset = false)}>
      <X size={16} strokeWidth={2} />
      {t('common.cancel')}
    </button>
    <button type="button" class="btn btn-pink" onclick={resetFilters}>
      <RotateCcw size={16} strokeWidth={1.9} />
      {t('reset.confirm')}
    </button>
  {/snippet}
</ActionSheet>
