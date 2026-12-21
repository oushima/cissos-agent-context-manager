<script lang="ts">
  import { animate } from 'motion';
  import {
    AlertCircle,
    Archive,
    ArchiveRestore,
    ArrowUp,
    Check,
    CheckCircle2,
    ChevronDown,
    ChevronRight,
    CornerDownLeft,
    Gauge,
    ListOrdered,
    LoaderCircle,
    MessageSquare,
    PanelLeft,
    Paperclip,
    Pause,
    Plus,
    RefreshCw,
    Shield,
    ShieldAlert,
    ShieldCheck,
    SlidersHorizontal,
    Square,
    Tag,
    Trash2,
    X,
  } from '@lucide/svelte';
  import { onDestroy, onMount, tick } from 'svelte';
  import AgentIcon from './AgentIcon.svelte';
  import ChatMobileSheet from './ChatMobileSheet.svelte';
  import ChatProse from './ChatProse.svelte';
  import ChatSettingsModal from './ChatSettingsModal.svelte';
  import ChatThinking from './ChatThinking.svelte';
  import ChatToolCalls from './ChatToolCalls.svelte';
  import {
    deleteAllChats,
    deleteChatThread,
    getActiveChatRuns,
    getChatProviders,
    getChatThread,
    getChats,
    postArchiveChat,
    postStopChat,
    prefersReducedMotion,
    putChatThread,
    streamChatRunEvents,
    streamChatTurn,
  } from '../lib/api';
  import {
    chatState,
    closeChat,
    consumePendingChatPrompt,
    loadChatPrefs,
    saveChatPrefs,
  } from '../lib/chatStore.svelte';
  import { t } from '../lib/i18n.svelte';
  import { createPillGlide } from '../lib/pillGlide';
  import type {
    ChatFollowUpMode,
    ChatImageUpload,
    ChatModelOption,
    ChatPermissionMode,
    ChatProviderId,
    ChatProviderInfo,
    ChatStoredMessage,
    ChatThread,
    ChatThreadSummary,
  } from '../lib/types';

  interface ToolCallItem {
    id: string;
    name: string;
    summary: string;
    done: boolean;
    ok: boolean;
  }

  type ChatSegment =
    | { id: string; kind: 'text'; text: string }
    | { id: string; kind: 'tools'; tools: ToolCallItem[]; open: boolean };

  interface PendingImage extends ChatImageUpload {
    id: string;
  }

  interface ChatMessage {
    id: string;
    role: 'user' | 'assistant';
    provider?: ChatProviderId;
    model?: string;
    effort?: string;
    text: string;
    thinking: string;
    tools: ToolCallItem[];
    toolsOpen: boolean;
    segments?: ChatSegment[];
    images?: PendingImage[];
    status: 'streaming' | 'done' | 'error';
    errorMsg?: string;
    durationMs?: number;
    costUsd?: number;
  }

  interface Props {
    projectPath: string;
    onTurnDone?: () => void;
  }

  let { projectPath, onTurnDone }: Props = $props();

  let rendered = $state(false);
  let backdropEl = $state<HTMLElement | null>(null);
  let panelEl = $state<HTMLElement | null>(null);
  let scrollEl = $state<HTMLElement | null>(null);
  let inputEl = $state<HTMLTextAreaElement | null>(null);
  let composerEl = $state<HTMLElement | null>(null);
  let tabTrackEl = $state<HTMLElement | null>(null);
  let tabPillEl = $state<HTMLElement | null>(null);
  let tabBtnEls: Record<string, HTMLButtonElement | undefined> = {};
  let draggingTab = $state(false);
  let hoverTab = $state<string | null>(null);
  let pendingTab = $state<string | null>(null);

  // Sidebar & saved threads
  let sidebarOpen = $state(true);
  let sidebarRendered = $state(true);
  let sidebarEl = $state<HTMLElement | null>(null);
  let sidebarInnerEl = $state<HTMLElement | null>(null);
  let sidebarScrimEl = $state<HTMLElement | null>(null);
  let sidebarAnimSeq = 0;
  let sidebarWCtrl: ReturnType<typeof animate> | null = null;
  let sidebarInnerCtrl: ReturnType<typeof animate> | null = null;
  let sidebarScrimCtrl: ReturnType<typeof animate> | null = null;
  let historyTab = $state<'active' | 'archived'>('active');
  let threads = $state<ChatThreadSummary[]>([]);
  let currentThreadId = $state<string | null>(null);
  let currentCreatedMs = $state(0);
  let currentTitle = $state('');
  let currentArchived = $state(false);
  let deleteAllOpen = $state(false);
  let deleteAllRendered = $state(false);
  let deleteAllIncludeArchived = $state(true);
  let deleteAllPhase = $state<'confirm' | 'deleting' | 'done' | 'error'>('confirm');
  let deleteAllError = $state<string | null>(null);
  let deleteAllRemovedCount = $state(0);
  let deleteAllBackdropEl = $state<HTMLElement | null>(null);
  let deleteAllCardEl = $state<HTMLElement | null>(null);
  let deleteAllSeq = 0;
  let deleteAllCloseTimer: ReturnType<typeof setTimeout> | null = null;

  let providers = $state<ChatProviderInfo[]>([]);
  let loadingProviders = $state(false);
  let providerError = $state<string | null>(null);

  // Composer popovers
  let modelMenuOpen = $state(false);
  let modelMenuRendered = $state(false);
  let hoveredModelId = $state<string | null>(null);
  let permMenuOpen = $state(false);
  let permMenuRendered = $state(false);
  let quickMenuOpen = $state(false);
  let quickMenuRendered = $state(false);
  let modelPopoverEl = $state<HTMLElement | null>(null);
  let permPopoverEl = $state<HTMLElement | null>(null);
  let quickPopoverEl = $state<HTMLElement | null>(null);
  let modelPopCtrl: ReturnType<typeof animate> | null = null;
  let permPopCtrl: ReturnType<typeof animate> | null = null;
  let quickPopCtrl: ReturnType<typeof animate> | null = null;
  let modelPopSeq = 0;
  let permPopSeq = 0;
  let quickPopSeq = 0;
  let modelListEl = $state<HTMLElement | null>(null);
  let hoverPillEl = $state<HTMLElement | null>(null);
  let sideMenuEl = $state<HTMLElement | null>(null);
  let sideMenuHeaderEl = $state<HTMLElement | null>(null);
  let sideMenuHeightEl = $state<HTMLElement | null>(null);
  let sideMenuContentEl = $state<HTMLElement | null>(null);
  let sideMenuRendered = $state(false);
  let renderedSideModelId = $state('');
  let renderedSideEfforts = $state<string[]>([]);
  let mobileEffortEl = $state<HTMLElement | null>(null);
  let mobileEffortInnerEl = $state<HTMLElement | null>(null);
  let mobileEffortRendered = $state(false);
  let renderedMobileModelId = $state('');
  let renderedMobileEfforts = $state<string[]>([]);
  let modelRowEls: Record<string, HTMLButtonElement | undefined> = {};
  let sideYCtrl: ReturnType<typeof animate> | null = null;
  let sideHCtrl: ReturnType<typeof animate> | null = null;
  let sideVisCtrl: ReturnType<typeof animate> | null = null;
  let sideFadeCtrl: ReturnType<typeof animate> | null = null;
  let hoverPillCtrl: ReturnType<typeof animate> | null = null;
  let mobileEffortHCtrl: ReturnType<typeof animate> | null = null;
  let sideSeq = 0;
  let mobileEffortSeq = 0;
  let lastSideModelId = '';
  let lastSideSignature = '';
  let lastMenuOpen = false;
  let lastPermOpen = false;
  let lastQuickOpen = false;
  let lastSideTargetY = 0;
  let threadRowEls: Record<string, HTMLElement | undefined> = {};

  let messages = $state<ChatMessage[]>([]);
  let activeConversationId = $state<string | null>(null);

  let draft = $state('');
  let streaming = $state(false);
  let stopping = $state(false);
  let activeRunId = $state<string | null>(null);
  let settingsOpen = $state(false);
  let elapsedSec = $state(0);
  let elapsedTimer: ReturnType<typeof setInterval> | null = null;
  let queuedPrompts = $state<Array<{ id: string; text: string; images: PendingImage[] }>>([]);
  let steerNextPayload: { text: string; images: PendingImage[] } | null = null;
  let manualStop = false;
  let pendingImages = $state<PendingImage[]>([]);
  let imageNotice = $state<string | null>(null);
  let imageNoticeTimer: ReturnType<typeof setTimeout> | null = null;
  let draggingImages = $state(false);
  let fileInputEl = $state<HTMLInputElement | null>(null);
  let thumbEls: Record<string, HTMLElement | undefined> = {};
  let stripRendered = $state(false);
  let stripEl = $state<HTMLElement | null>(null);
  let stripInnerEl = $state<HTMLElement | null>(null);
  let stripHCtrl: ReturnType<typeof animate> | null = null;
  let stripOpCtrl: ReturnType<typeof animate> | null = null;
  let stripSeq = 0;
  let lastHasImages = false;
  let lastStripH = 0;
  let removingIds = new Set<string>();
  let textareaHCtrl: ReturnType<typeof animate> | null = null;
  let lastTextareaH = 0;
  let syncFlash = $state(false);
  let syncFlashTimer: ReturnType<typeof setTimeout> | null = null;
  let abortCtrl: AbortController | null = null;
  let animSeq = 0;
  let msgSeq = 0;
  let emptyAnimKey = $state(0);

  const providerOrder: ChatProviderId[] = ['antigravity', 'claude', 'codex'];
  const permOrder: ChatPermissionMode[] = ['auto', 'accept_edits', 'plan', 'bypass'];

  const activeProvider = $derived(chatState.provider);
  const visualProvider = $derived(
    draggingTab && hoverTab
      ? (hoverTab as ChatProviderId)
      : ((pendingTab as ChatProviderId | null) ?? activeProvider)
  );
  const activeInfo = $derived(providers.find((p) => p.id === activeProvider) ?? null);

  const activeThreadCount = $derived(threads.filter((th) => !th.archived).length);
  const archivedThreadCount = $derived(threads.filter((th) => th.archived).length);
  const deleteAllTargetCount = $derived(
    deleteAllIncludeArchived ? threads.length : activeThreadCount
  );
  const visibleThreads = $derived(
    threads.filter((th) => (historyTab === 'archived' ? th.archived : !th.archived))
  );

  const modelList = $derived<ChatModelOption[]>(
    activeInfo?.models && activeInfo.models.length > 0
      ? activeInfo.models
      : [{ id: 'default', label: t('chat.defaultOpt'), efforts: activeInfo?.efforts ?? ['low', 'medium', 'high'] }]
  );

  const selectedModel = $derived.by(() => {
    const saved = chatState.modelByProvider[activeProvider];
    if (saved && modelList.some((m) => m.id === saved)) return saved;
    if (activeInfo?.default_model && modelList.some((m) => m.id === activeInfo.default_model)) {
      return activeInfo.default_model;
    }
    return modelList[0]?.id ?? 'default';
  });

  const activeModelMeta = $derived(modelList.find((m) => m.id === selectedModel) ?? modelList[0] ?? null);

  function effortsForModel(m: ChatModelOption | null): string[] {
    if (!m) return activeInfo?.efforts ?? ['low', 'medium', 'high'];
    if (m.efforts.length > 0) return m.efforts;
    // Antigravity orchestrator models have fixed built-in effort (no variants).
    if (activeProvider === 'antigravity' && m.id.toLowerCase().startsWith('orchestrator')) {
      return [];
    }
    return activeInfo?.efforts ?? ['low', 'medium', 'high'];
  }

  function iconAgentForModel(m: ChatModelOption): string {
    if (activeProvider === 'antigravity' && m.label.toLowerCase().startsWith('claude')) {
      return 'claude';
    }
    return activeProvider;
  }

  function stopSideMenuAnims() {
    sideYCtrl?.stop();
    sideHCtrl?.stop();
    sideVisCtrl?.stop();
    sideFadeCtrl?.stop();
    mobileEffortHCtrl?.stop();
  }

  function moveHoverPill(targetId: string, instant = false) {
    const row = modelRowEls[targetId];
    if (!row || !hoverPillEl) return;
    const pillY = row.offsetTop;
    const pillH = row.offsetHeight;
    hoverPillCtrl?.stop();
    hoverPillEl.style.height = `${pillH}px`;
    if (instant || prefersReducedMotion()) {
      hoverPillEl.style.opacity = '1';
      hoverPillEl.style.transform = `translate3d(0, ${pillY}px, 0)`;
    } else {
      hoverPillCtrl = animate(
        hoverPillEl,
        { opacity: 1, transform: `translate3d(0, ${pillY}px, 0)` },
        { type: 'spring', stiffness: 520, damping: 36, mass: 0.65 }
      );
    }
  }

  function computeSideMenuTop(targetId: string, subH: number): number {
    const row = modelRowEls[targetId];
    const list = modelListEl;
    if (!row || !list) return lastSideTargetY;
    const panelH = list.parentElement?.offsetHeight ?? list.offsetHeight;
    const headerH = list.offsetTop;
    const rowCenterInPanel = headerH + (row.offsetTop - list.scrollTop) + row.offsetHeight / 2;
    const rawTop = rowCenterInPanel - subH / 2;
    return Math.max(0, Math.min(panelH - subH, rawTop));
  }

  function positionSideMenuY(targetId: string, subH: number, instant = false) {
    if (!sideMenuEl || window.innerWidth < 640) return;
    const clampedTop = computeSideMenuTop(targetId, subH);
    lastSideTargetY = clampedTop;
    sideYCtrl?.stop();
    if (instant || prefersReducedMotion()) {
      sideMenuEl.style.transform = `translate3d(0, ${clampedTop}px, 0)`;
    } else {
      sideYCtrl = animate(
        sideMenuEl,
        { transform: `translate3d(0, ${clampedTop}px, 0)` },
        { type: 'spring', stiffness: 420, damping: 34, mass: 0.72 }
      );
    }
  }

  async function syncSideMenuForModel(
    targetId: string,
    prevContentH: number,
    prevMobileH: number,
    instant = false
  ) {
    const meta = modelList.find((m) => m.id === targetId) ?? null;
    const nextEfforts = effortsForModel(meta);
    const hasEfforts = meta !== null && nextEfforts.length > 0;
    const isDesktop = window.innerWidth >= 640;

    // Desktop floating Thinking effort submenu
    if (isDesktop) {
      const seq = ++sideSeq;
      if (!hasEfforts) {
        if (!sideMenuRendered) return;
        if (instant || prefersReducedMotion() || !sideMenuEl || !sideMenuHeightEl) {
          sideMenuRendered = false;
          lastSideModelId = '';
          return;
        }
        const fromH = prevContentH || sideMenuHeightEl.getBoundingClientRect().height;
        sideHCtrl?.stop();
        sideVisCtrl?.stop();
        sideFadeCtrl?.stop();
        sideYCtrl?.stop();
        sideMenuHeightEl.style.height = `${fromH}px`;
        sideHCtrl = animate(
          sideMenuHeightEl,
          { height: [`${fromH}px`, '0px'] },
          { type: 'spring', stiffness: 460, damping: 38, mass: 0.72 }
        );
        sideVisCtrl = animate(
          sideMenuEl,
          {
            opacity: [Number(getComputedStyle(sideMenuEl).opacity) || 1, 0],
            transform: [
              `translate3d(0, ${lastSideTargetY}px, 0) scale(1)`,
              `translate3d(-8px, ${lastSideTargetY}px, 0) scale(0.96)`,
            ],
          },
          { duration: 0.16, ease: 'easeIn' }
        );
        await sideVisCtrl.finished.catch(() => {});
        if (seq === sideSeq && modelMenuOpen) {
          sideMenuRendered = false;
          lastSideModelId = '';
          lastSideSignature = '';
        }
      } else {
        const wasRendered = sideMenuRendered;
        const nextSignature = `${nextEfforts.join('|')}:${displayedEffortForModel(targetId)}`;
        const effortsChanged =
          nextEfforts.length !== renderedSideEfforts.length ||
          nextEfforts.some((e, i) => e !== renderedSideEfforts[i]);
        const contentChanged = nextSignature !== lastSideSignature;
        renderedSideModelId = targetId;
        if (effortsChanged) renderedSideEfforts = nextEfforts;
        sideMenuRendered = true;
        await tick();
        if (seq !== sideSeq || !modelMenuOpen || !sideMenuEl || !sideMenuHeightEl || !sideMenuContentEl) return;

        const targetContentH = sideMenuContentEl.scrollHeight;
        const cardHeaderH = sideMenuHeaderEl?.offsetHeight ?? 48;
        // Include 2px for the top/bottom card border so centering matches final box height.
        const targetTotalH = cardHeaderH + targetContentH + 2;
        const clampedTop = computeSideMenuTop(targetId, targetTotalH);
        const startContentH = wasRendered ? prevContentH : 0;

        sideVisCtrl?.stop();

        if (instant || prefersReducedMotion()) {
          sideHCtrl?.stop();
          sideYCtrl?.stop();
          sideFadeCtrl?.stop();
          sideMenuHeightEl.style.height = `${targetContentH}px`;
          sideMenuEl.style.opacity = '1';
          sideMenuEl.style.transform = `translate3d(0, ${clampedTop}px, 0) scale(1)`;
          sideMenuContentEl.style.opacity = '1';
          sideMenuContentEl.style.transform = '';
          lastSideTargetY = clampedTop;
          lastSideModelId = targetId;
          lastSideSignature = nextSignature;
        } else if (!wasRendered) {
          sideHCtrl?.stop();
          sideYCtrl?.stop();
          sideFadeCtrl?.stop();
          lastSideTargetY = clampedTop;
          lastSideModelId = targetId;
          lastSideSignature = nextSignature;
          sideMenuHeightEl.style.height = '0px';
          sideMenuEl.style.opacity = '0';
          sideMenuEl.style.transform = `translate3d(-8px, ${clampedTop}px, 0) scale(0.97)`;
          sideHCtrl = animate(
            sideMenuHeightEl,
            { height: ['0px', `${targetContentH}px`] },
            { type: 'spring', stiffness: 420, damping: 34, mass: 0.72 }
          );
          sideVisCtrl = animate(
            sideMenuEl,
            {
              opacity: [0, 1],
              transform: [
                `translate3d(-8px, ${clampedTop}px, 0) scale(0.97)`,
                `translate3d(0px, ${clampedTop}px, 0) scale(1)`,
              ],
            },
            { type: 'spring', stiffness: 430, damping: 32, mass: 0.74 }
          );
        } else {
          const curOpacity = Number(getComputedStyle(sideMenuEl).opacity);
          if (Math.abs(startContentH - targetContentH) > 0.5) {
            sideHCtrl?.stop();
            sideMenuHeightEl.style.height = `${startContentH}px`;
            sideHCtrl = animate(
              sideMenuHeightEl,
              { height: [`${startContentH}px`, `${targetContentH}px`] },
              { type: 'spring', stiffness: 420, damping: 34, mass: 0.72 }
            );
          } else {
            sideMenuHeightEl.style.height = `${targetContentH}px`;
          }
          if (curOpacity < 0.99) {
            sideVisCtrl = animate(
              sideMenuEl,
              { opacity: [curOpacity, 1] },
              { duration: 0.16, ease: 'easeOut' }
            );
          }
          lastSideModelId = targetId;
          if (Math.abs(clampedTop - lastSideTargetY) >= 0.5) {
            sideYCtrl?.stop();
            lastSideTargetY = clampedTop;
            sideYCtrl = animate(
              sideMenuEl,
              { transform: `translate3d(0, ${clampedTop}px, 0) scale(1)` },
              { type: 'spring', stiffness: 420, damping: 34, mass: 0.72 }
            );
          }
          if (contentChanged) {
            lastSideSignature = nextSignature;
            sideFadeCtrl?.stop();
            sideFadeCtrl = animate(
              sideMenuContentEl,
              { opacity: [0.45, 1], transform: ['translateY(3px)', 'translateY(0px)'] },
              { type: 'spring', stiffness: 460, damping: 32, mass: 0.7 }
            );
          }
        }
      }
    }

    // Mobile inline effort section (smooth height shrink/expand)
    const mSeq = ++mobileEffortSeq;
    if (!hasEfforts) {
      if (!mobileEffortRendered) return;
      if (instant || prefersReducedMotion() || !mobileEffortEl) {
        mobileEffortRendered = false;
        return;
      }
      const fromH = prevMobileH || mobileEffortEl.getBoundingClientRect().height;
      mobileEffortHCtrl?.stop();
      mobileEffortEl.style.height = `${fromH}px`;
      mobileEffortHCtrl = animate(
        mobileEffortEl,
        { height: [`${fromH}px`, '0px'], opacity: [1, 0] },
        { type: 'spring', stiffness: 440, damping: 36, mass: 0.72 }
      );
      await mobileEffortHCtrl.finished.catch(() => {});
      if (mSeq === mobileEffortSeq && modelMenuOpen) {
        mobileEffortRendered = false;
      }
    } else {
      const wasRendered = mobileEffortRendered;
      renderedMobileModelId = targetId;
      renderedMobileEfforts = nextEfforts;
      mobileEffortRendered = true;
      await tick();
      if (mSeq !== mobileEffortSeq || !modelMenuOpen || !mobileEffortEl || !mobileEffortInnerEl) return;
      const targetH = mobileEffortInnerEl.scrollHeight;
      mobileEffortHCtrl?.stop();
      if (instant || prefersReducedMotion()) {
        mobileEffortEl.style.height = `${targetH}px`;
        mobileEffortEl.style.opacity = '1';
      } else {
        const startH = wasRendered ? prevMobileH : 0;
        mobileEffortEl.style.height = `${startH}px`;
        mobileEffortHCtrl = animate(
          mobileEffortEl,
          { height: [`${startH}px`, `${targetH}px`], opacity: [wasRendered ? 1 : 0, 1] },
          { type: 'spring', stiffness: 420, damping: 34, mass: 0.72 }
        );
      }
    }
  }

  function setFocusedModel(targetId: string) {
    if (hoveredModelId === targetId && lastSideModelId === targetId) {
      moveHoverPill(targetId);
      return;
    }
    const prevContentH = sideMenuHeightEl?.getBoundingClientRect().height ?? 0;
    const prevMobileH = mobileEffortEl?.getBoundingClientRect().height ?? 0;
    // Lock container height before Svelte flushes new effort rows to avoid any 1-frame snap.
    if (sideMenuHeightEl && sideMenuRendered && window.innerWidth >= 640) {
      sideMenuHeightEl.style.height = `${prevContentH}px`;
    }
    if (mobileEffortEl && mobileEffortRendered) {
      mobileEffortEl.style.height = `${prevMobileH}px`;
    }
    hoveredModelId = targetId;
    moveHoverPill(targetId);
    void syncSideMenuForModel(targetId, prevContentH, prevMobileH, false);
  }

  function defaultEffortForModel(m: ChatModelOption | null): string {
    const avail = effortsForModel(m);
    if (avail.includes('medium')) return 'medium';
    if (m?.default_effort && avail.includes(m.default_effort)) {
      return m.default_effort;
    }
    if (activeInfo?.default_effort && avail.includes(activeInfo.default_effort)) {
      return activeInfo.default_effort;
    }
    return avail[0] ?? 'medium';
  }

  const selectedEffort = $derived.by(() => {
    const avail = effortsForModel(activeModelMeta);
    const saved = chatState.effortByProvider[activeProvider];
    if (saved && avail.includes(saved)) return saved;
    return defaultEffortForModel(activeModelMeta);
  });

  function displayedEffortForModel(modelId: string): string {
    if (modelId === selectedModel) return selectedEffort;
    const meta = modelList.find((m) => m.id === modelId) ?? null;
    return defaultEffortForModel(meta);
  }

  const selectedPermission = $derived<ChatPermissionMode>(
    chatState.permissionByProvider[activeProvider] ?? 'auto'
  );

  const selectedFollowUpMode = $derived<ChatFollowUpMode>(
    chatState.followUpByProvider[activeProvider] ?? 'queue'
  );

  const composerPlaceholder = $derived(
    streaming
      ? selectedFollowUpMode === 'steer'
        ? t('chat.placeholderStreamingSteer')
        : t('chat.placeholderStreamingQueue')
      : t('chat.placeholder')
  );

  const starters = $derived([
    { id: 'tag', text: t('chat.starter.tag'), icon: Tag },
    { id: 'fix', text: t('chat.starter.fix'), icon: ShieldCheck },
    { id: 'backups', text: t('chat.starter.backups'), icon: Archive },
    { id: 'budget', text: t('chat.starter.budget'), icon: Gauge },
  ]);

  const glide = createPillGlide({
    getTrack: () => tabTrackEl,
    getPill: () => tabPillEl,
    getButton: (id) => tabBtnEls[id],
    getIds: () => providerOrder,
    getValue: () => activeProvider,
    onCommit: (id) => selectProvider(id as ChatProviderId),
    onVisualChange: (s) => {
      draggingTab = s.dragging;
      hoverTab = s.hoverId;
      pendingTab = s.pendingId;
    },
  });

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  function revealMsg(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { opacity: [0, 1], transform: ['translateY(10px) scale(0.985)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 420, damping: 32, mass: 0.78 }
      );
    }
    return {};
  }

  function revealIconMorph(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { opacity: [0, 1], transform: ['scale(0.55) rotate(-75deg)', 'scale(1) rotate(0deg)'] },
        { type: 'spring', stiffness: 460, damping: 28, mass: 0.68 }
      );
    }
    return {};
  }

  function revealPop(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { opacity: [0, 1], transform: ['translateY(5px) scale(0.96)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 480, damping: 30, mass: 0.7 }
      );
    }
    return {};
  }

  function revealEmpty(node: HTMLElement) {
    if (prefersReducedMotion()) return {};
    const icon = node.querySelector<HTMLElement>('[data-empty-icon]');
    const copy = node.querySelector<HTMLElement>('[data-empty-copy]');
    const cards = Array.from(node.querySelectorAll<HTMLElement>('[data-empty-card]'));
    if (icon) {
      animate(
        icon,
        { opacity: [0, 1], transform: ['scale(0.84) translateY(8px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 460, damping: 28, mass: 0.72 }
      );
    }
    if (copy) {
      animate(
        copy,
        { opacity: [0, 1], transform: ['translateY(10px)', 'translateY(0px)'] },
        { type: 'spring', stiffness: 420, damping: 32, mass: 0.78, delay: 0.04 }
      );
    }
    cards.forEach((card, i) => {
      animate(
        card,
        { opacity: [0, 1], transform: ['translateY(12px) scale(0.97)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 420, damping: 30, mass: 0.76, delay: 0.07 + i * 0.035 }
      );
    });
    return {};
  }

  function morphPillWidth(node: HTMLElement) {
    const inner = node.querySelector<HTMLElement>('[data-pill-inner]');
    if (!inner) return {};
    let ctrl: ReturnType<typeof animate> | null = null;
    let initialized = false;
    let lastW = 0;

    const sync = (forceInstant = false) => {
      const targetW = Math.ceil(inner.getBoundingClientRect().width) + 2;
      if (targetW <= 2) return;
      if (!initialized || forceInstant || prefersReducedMotion()) {
        ctrl?.stop();
        node.style.width = `${targetW}px`;
        lastW = targetW;
        initialized = true;
        return;
      }
      if (Math.abs(targetW - lastW) < 0.5) return;
      const fromW = node.getBoundingClientRect().width || lastW;
      ctrl?.stop();
      lastW = targetW;
      ctrl = animate(
        node,
        { width: [`${fromW}px`, `${targetW}px`] },
        { type: 'spring', stiffness: 440, damping: 34, mass: 0.72 }
      );
    };

    sync(true);
    const ro = new ResizeObserver(() => sync(false));
    ro.observe(inner);

    return {
      destroy: () => {
        ro.disconnect();
        ctrl?.stop();
      },
    };
  }

  function revealCollapse(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { opacity: [0, 1], transform: ['translateY(-4px) scale(0.99)', 'translateY(0px) scale(1)'] },
        { type: 'spring', stiffness: 440, damping: 34, mass: 0.75 }
      );
    }
    return {};
  }

  function makeThreadId(): string {
    return `chat-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
  }

  function relativeAge(ms: number): string {
    const diff = Math.max(0, Date.now() - ms);
    const min = Math.floor(diff / 60000);
    if (min < 1) return t('chat.now');
    if (min < 60) return `${min}m`;
    const hr = Math.floor(min / 60);
    if (hr < 24) return `${hr}h`;
    const day = Math.floor(hr / 24);
    return `${day}d`;
  }

  function flashWorkspaceUpdated() {
    syncFlash = true;
    if (syncFlashTimer) clearTimeout(syncFlashTimer);
    syncFlashTimer = setTimeout(() => {
      syncFlash = false;
    }, 2800);
  }

  function providerShortLabel(id: ChatProviderId): string {
    if (id === 'antigravity') return 'Antigravity';
    if (id === 'claude') return 'Claude';
    return 'Codex';
  }

  function providerColor(id: ChatProviderId): string {
    if (id === 'claude') return 'var(--claude)';
    if (id === 'codex') return 'var(--codex)';
    return 'var(--antigravity)';
  }

  function effortLabel(effort: string): string {
    const key = `chat.effort.${effort.toLowerCase()}` as Parameters<typeof t>[0];
    const localized = t(key);
    return localized !== key ? localized : effort.charAt(0).toUpperCase() + effort.slice(1);
  }

  function permLabel(mode: ChatPermissionMode): string {
    return t(`chat.perm.${mode}`);
  }

  function permDesc(mode: ChatPermissionMode): string {
    return t(`chat.perm.${mode}Desc`);
  }

  function closePopovers() {
    modelMenuOpen = false;
    hoveredModelId = null;
    permMenuOpen = false;
    quickMenuOpen = false;
  }

  function selectProvider(id: ChatProviderId) {
    if (streaming) return;
    chatState.provider = id;
    hoveredModelId = null;
    saveChatPrefs();
  }

  function pickModelAndEffort(modelId: string, effort?: string) {
    const switchingModel = modelId !== selectedModel;
    chatState.modelByProvider = { ...chatState.modelByProvider, [activeProvider]: modelId };
    if (effort) {
      chatState.effortByProvider = { ...chatState.effortByProvider, [activeProvider]: effort };
    } else {
      const meta = modelList.find((m) => m.id === modelId) ?? null;
      const avail = effortsForModel(meta);
      const currentEff = chatState.effortByProvider[activeProvider];
      if (switchingModel || !currentEff || !avail.includes(currentEff)) {
        chatState.effortByProvider = {
          ...chatState.effortByProvider,
          [activeProvider]: defaultEffortForModel(meta),
        };
      }
    }
    saveChatPrefs();
    modelMenuOpen = false;
    hoveredModelId = null;
  }

  function pickPermission(mode: ChatPermissionMode) {
    chatState.permissionByProvider = { ...chatState.permissionByProvider, [activeProvider]: mode };
    saveChatPrefs();
    permMenuOpen = false;
  }

  async function refreshProviders(force = false) {
    loadingProviders = true;
    providerError = null;
    try {
      const rep = await getChatProviders(force);
      providers = rep.providers;
    } catch (e) {
      providerError = e instanceof Error ? e.message : t('chat.loadProvidersError');
    } finally {
      loadingProviders = false;
    }
  }

  async function refreshThreads() {
    try {
      threads = await getChats(true);
    } catch {
      // Non-fatal.
    }
  }

  async function persistCurrentThread() {
    if (messages.length === 0) return;
    if (!currentThreadId) {
      currentThreadId = makeThreadId();
      currentCreatedMs = Date.now();
    }
    const firstUser = messages.find((m) => m.role === 'user')?.text ?? '';
    const title = currentTitle || firstUser.replace(/\s+/g, ' ').trim().slice(0, 60) || t('chat.newChat');
    currentTitle = title;
    const stored: ChatThread = {
      id: currentThreadId,
      title,
      provider: activeProvider,
      model: selectedModel === 'default' ? null : selectedModel,
      effort: selectedEffort === 'default' ? null : selectedEffort,
      permission: selectedPermission,
      project_path: projectPath || null,
      conversation_id: activeConversationId,
      archived: currentArchived,
      created_ms: currentCreatedMs || Date.now(),
      updated_ms: Date.now(),
      messages: messages.map((m): ChatStoredMessage => ({
        id: m.id,
        role: m.role,
        provider: m.provider ?? null,
        model: m.model ?? null,
        effort: m.effort ?? null,
        text: m.text,
        thinking: m.thinking,
        tools: m.tools.map((tc) => ({ ...tc })),
        status: m.status,
        error_msg: m.errorMsg ?? null,
        duration_ms: m.durationMs ?? null,
        cost_usd: m.costUsd ?? null,
      })),
    };
    try {
      await putChatThread(stored);
      await refreshThreads();
    } catch {
      // Ignore save error silently.
    }
  }

  async function openSavedThread(id: string) {
    if (streaming) return;
    closePopovers();
    try {
      const th = await getChatThread(id);
      currentThreadId = th.id;
      currentCreatedMs = th.created_ms;
      currentTitle = th.title;
      currentArchived = th.archived;
      activeConversationId = th.conversation_id ?? null;
      chatState.provider = th.provider;
      if (th.model) {
        chatState.modelByProvider = { ...chatState.modelByProvider, [th.provider]: th.model };
      }
      if (th.effort) {
        chatState.effortByProvider = { ...chatState.effortByProvider, [th.provider]: th.effort };
      }
      chatState.permissionByProvider = { ...chatState.permissionByProvider, [th.provider]: th.permission };
      messages = th.messages.map((m) => ({
        id: m.id,
        role: m.role,
        provider: m.provider ?? undefined,
        model: m.model ?? undefined,
        effort: m.effort ?? undefined,
        text: m.text,
        thinking: m.thinking,
        tools: m.tools ?? [],
        toolsOpen: false,
        status: m.status === 'streaming' ? 'done' : m.status,
        errorMsg: m.error_msg ?? undefined,
        durationMs: m.duration_ms ?? undefined,
        costUsd: m.cost_usd ?? undefined,
      }));
      if (window.innerWidth < 768) void setSidebarOpen(false);
      await tick();
      scrollToBottom();
    } catch {
      // Ignore missing thread.
    }
  }

  async function animateThreadRowOut(id: string): Promise<void> {
    const el = threadRowEls[id];
    if (!el || prefersReducedMotion()) return;
    const h = el.getBoundingClientRect().height;
    el.style.overflow = 'hidden';
    el.style.pointerEvents = 'none';
    const ctrl = animate(
      el,
      {
        opacity: [1, 0],
        transform: ['scale(1) translateX(0px)', 'scale(0.96) translateX(8px)'],
        height: [`${h}px`, '0px'],
        marginTop: ['0px', '-4px'],
      },
      { duration: 0.18, ease: [0.32, 0, 0.67, 0] }
    );
    await ctrl.finished.catch(() => {});
  }

  async function toggleArchiveThread(th: ChatThreadSummary, e: MouseEvent) {
    e.stopPropagation();
    try {
      const anim = animateThreadRowOut(th.id);
      const req = postArchiveChat(th.id, !th.archived);
      await Promise.all([anim, req]);
      if (currentThreadId === th.id) {
        currentArchived = !th.archived;
      }
      await refreshThreads();
    } catch {
      // Ignore.
    }
  }

  async function removeThread(th: ChatThreadSummary, e: MouseEvent) {
    e.stopPropagation();
    try {
      const anim = animateThreadRowOut(th.id);
      const req = deleteChatThread(th.id);
      await Promise.all([anim, req]);
      if (currentThreadId === th.id) {
        newConversation();
      }
      await refreshThreads();
    } catch {
      // Ignore.
    }
  }

  async function openDeleteAllModal() {
    if (threads.length === 0) return;
    closePopovers();
    if (deleteAllCloseTimer) {
      clearTimeout(deleteAllCloseTimer);
      deleteAllCloseTimer = null;
    }
    deleteAllIncludeArchived = archivedThreadCount === 0 ? true : historyTab === 'archived' || activeThreadCount === 0;
    deleteAllPhase = 'confirm';
    deleteAllError = null;
    deleteAllRemovedCount = 0;
    const seq = ++deleteAllSeq;
    deleteAllOpen = true;
    deleteAllRendered = true;
    await tick();
    if (seq !== deleteAllSeq || !deleteAllBackdropEl || !deleteAllCardEl) return;
    deleteAllBackdropEl.style.pointerEvents = '';
    deleteAllCardEl.style.pointerEvents = '';
    if (prefersReducedMotion()) {
      deleteAllBackdropEl.style.opacity = '1';
      deleteAllCardEl.style.opacity = '1';
      deleteAllCardEl.style.transform = 'scale(1) translateY(0px)';
      return;
    }
    animate(deleteAllBackdropEl, { opacity: [0, 1] }, { duration: 0.18, ease: 'easeOut' });
    animate(
      deleteAllCardEl,
      {
        opacity: [0, 1],
        transform: ['scale(0.94) translateY(12px)', 'scale(1) translateY(0px)'],
      },
      { type: 'spring', stiffness: 420, damping: 32, mass: 0.8 }
    );
  }

  async function closeDeleteAllModal(force = false) {
    if (!force && deleteAllPhase === 'deleting') return;
    if (deleteAllCloseTimer) {
      clearTimeout(deleteAllCloseTimer);
      deleteAllCloseTimer = null;
    }
    const seq = ++deleteAllSeq;
    deleteAllOpen = false;
    if (!deleteAllRendered) return;
    if (prefersReducedMotion() || !deleteAllBackdropEl || !deleteAllCardEl) {
      deleteAllRendered = false;
      return;
    }
    deleteAllBackdropEl.style.pointerEvents = 'none';
    deleteAllCardEl.style.pointerEvents = 'none';
    animate(deleteAllBackdropEl, { opacity: [1, 0] }, { duration: 0.14, ease: 'easeIn' });
    const ctrl = animate(
      deleteAllCardEl,
      {
        opacity: [1, 0],
        transform: ['scale(1) translateY(0px)', 'scale(0.96) translateY(8px)'],
      },
      { duration: 0.14, ease: [0.32, 0, 0.67, 0] }
    );
    await ctrl.finished.catch(() => {});
    if (seq === deleteAllSeq && !deleteAllOpen) {
      deleteAllRendered = false;
    }
  }

  async function confirmDeleteAllChats() {
    if (deleteAllPhase === 'deleting') return;
    deleteAllPhase = 'deleting';
    deleteAllError = null;
    const includeArchived = deleteAllIncludeArchived;
    try {
      const targetIds = threads
        .filter((th) => includeArchived || !th.archived)
        .map((th) => th.id);
      const rowAnims = targetIds.map((id) => animateThreadRowOut(id));
      const res = await deleteAllChats(includeArchived);
      await Promise.all(rowAnims);
      deleteAllRemovedCount = res.deleted;
      deleteAllPhase = 'done';
      if (currentThreadId && targetIds.includes(currentThreadId)) {
        newConversation();
      }
      await refreshThreads();
      deleteAllCloseTimer = setTimeout(() => {
        void closeDeleteAllModal(true);
      }, 850);
    } catch (e) {
      deleteAllError = e instanceof Error ? e.message : t('chat.failed');
      deleteAllPhase = 'error';
    }
  }

  function newConversation() {
    closePopovers();
    if (streaming) void stopStream();
    currentThreadId = null;
    currentCreatedMs = 0;
    currentTitle = '';
    currentArchived = false;
    activeConversationId = null;
    messages = [];
    queuedPrompts = [];
    steerNextPayload = null;
    pendingImages = [];
    emptyAnimKey += 1;
    if (scrollEl) scrollEl.scrollTop = 0;
    if (window.innerWidth < 768) {
      void setSidebarOpen(false);
    } else {
      inputEl?.focus();
    }
  }

  function scrollToBottom() {
    if (!scrollEl) return;
    scrollEl.scrollTop = scrollEl.scrollHeight;
  }

  async function setSidebarOpen(next: boolean) {
    if (sidebarOpen === next && sidebarRendered === next) return;
    sidebarOpen = next;
    const seq = ++sidebarAnimSeq;
    sidebarWCtrl?.stop();
    sidebarInnerCtrl?.stop();
    sidebarScrimCtrl?.stop();
    const isDesktop = window.innerWidth >= 768;

    if (next) {
      const wasRendered = sidebarRendered;
      const fromW = wasRendered && sidebarEl ? sidebarEl.getBoundingClientRect().width : 0;
      sidebarRendered = true;
      await tick();
      if (seq !== sidebarAnimSeq || !sidebarEl || !sidebarInnerEl) return;
      if (prefersReducedMotion()) {
        sidebarEl.style.width = isDesktop ? '272px' : '';
        sidebarEl.style.transform = '';
        sidebarEl.style.opacity = '1';
        sidebarInnerEl.style.opacity = '1';
        sidebarInnerEl.style.transform = '';
        if (sidebarScrimEl) sidebarScrimEl.style.opacity = isDesktop ? '0' : '1';
        return;
      }
      if (isDesktop) {
        sidebarEl.style.width = `${fromW}px`;
        sidebarEl.style.transform = '';
        sidebarEl.style.opacity = '1';
        sidebarInnerEl.style.opacity = wasRendered ? getComputedStyle(sidebarInnerEl).opacity : '0';
        sidebarWCtrl = animate(
          sidebarEl,
          { width: [`${fromW}px`, '272px'] },
          { type: 'spring', stiffness: 420, damping: 36, mass: 0.82 }
        );
        sidebarInnerCtrl = animate(
          sidebarInnerEl,
          { opacity: [wasRendered ? Number(getComputedStyle(sidebarInnerEl).opacity) || 0 : 0, 1], transform: ['translateX(-14px)', 'translateX(0px)'] },
          { type: 'spring', stiffness: 440, damping: 34, mass: 0.78 }
        );
      } else {
        sidebarEl.style.width = '';
        sidebarEl.style.opacity = '1';
        sidebarEl.style.transform = 'translateX(-100%)';
        if (sidebarScrimEl) {
          sidebarScrimEl.style.pointerEvents = '';
          sidebarScrimCtrl = animate(
            sidebarScrimEl,
            { opacity: [0, 1] },
            { duration: 0.2, ease: 'easeOut' }
          );
        }
        sidebarWCtrl = animate(
          sidebarEl,
          { opacity: [0.85, 1], transform: ['translateX(-100%)', 'translateX(0%)'] },
          { type: 'spring', stiffness: 400, damping: 36, mass: 0.82 }
        );
        sidebarInnerEl.style.opacity = '1';
        sidebarInnerEl.style.transform = '';
      }
    } else {
      if (!sidebarRendered || !sidebarEl || !sidebarInnerEl) {
        sidebarRendered = false;
        return;
      }
      if (prefersReducedMotion()) {
        sidebarRendered = false;
        return;
      }
      if (isDesktop) {
        const fromW = sidebarEl.getBoundingClientRect().width;
        sidebarInnerCtrl = animate(
          sidebarInnerEl,
          { opacity: [1, 0], transform: ['translateX(0px)', 'translateX(-14px)'] },
          { duration: 0.14, ease: 'easeIn' }
        );
        sidebarWCtrl = animate(
          sidebarEl,
          { width: [`${fromW}px`, '0px'] },
          { type: 'spring', stiffness: 460, damping: 38, mass: 0.78 }
        );
        await sidebarWCtrl.finished.catch(() => {});
      } else {
        if (sidebarScrimEl) {
          sidebarScrimEl.style.pointerEvents = 'none';
          sidebarScrimCtrl = animate(
            sidebarScrimEl,
            { opacity: [Number(getComputedStyle(sidebarScrimEl).opacity) || 1, 0] },
            { duration: 0.18, ease: 'easeIn' }
          );
        }
        sidebarWCtrl = animate(
          sidebarEl,
          { opacity: [1, 0.85], transform: ['translateX(0%)', 'translateX(-100%)'] },
          { duration: 0.2, ease: 'easeIn' }
        );
        await sidebarWCtrl.finished.catch(() => {});
      }
      if (seq === sidebarAnimSeq && !sidebarOpen) {
        sidebarRendered = false;
      }
    }
  }

  async function openDrawer() {
    const seq = ++animSeq;
    rendered = true;
    closePopovers();
    const startSidebar = window.innerWidth >= 768;
    sidebarOpen = startSidebar;
    sidebarRendered = startSidebar;
    await loadChatPrefs();
    await tick();
    if (sidebarEl && startSidebar) {
      sidebarEl.style.width = '272px';
    }
    glide.mount();
    if (seq !== animSeq) return;
    if (!prefersReducedMotion() && backdropEl && panelEl) {
      animate(backdropEl, { opacity: [0, 1] }, { duration: 0.2, ease: 'easeOut' });
      const isMobile = window.innerWidth < 768;
      animate(
        panelEl,
        isMobile
          ? { opacity: [0.6, 1], transform: ['translateY(28px)', 'translateY(0px)'] }
          : { opacity: [0, 1], transform: ['scale(0.975) translateY(10px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 390, damping: 34, mass: 0.85 }
      );
    }
    void refreshThreads();
    if (providers.length === 0 && !loadingProviders) {
      void refreshProviders(false);
    }
    await tick();
    if (window.innerWidth >= 768) {
      inputEl?.focus();
    }
    const pending = consumePendingChatPrompt();
    if (pending) {
      newConversation();
      draft = pending.prompt;
      if (pending.autoSend && !streaming) {
        await tick();
        void sendMessage();
      }
    } else if (!streaming) {
      void tryReconnectActiveRun();
    }
    if (messages.length === 0) {
      if (scrollEl) scrollEl.scrollTop = 0;
    } else {
      scrollToBottom();
    }
  }

  async function closeDrawer() {
    const seq = ++animSeq;
    closePopovers();
    if (!rendered) return;
    if (prefersReducedMotion() || !backdropEl || !panelEl) {
      rendered = false;
      return;
    }
    const isMobile = window.innerWidth < 768;
    animate(backdropEl, { opacity: [1, 0] }, { duration: 0.16, ease: 'easeIn' });
    const ctrl = animate(
      panelEl,
      isMobile
        ? { opacity: [1, 0.5], transform: ['translateY(0px)', 'translateY(24px)'] }
        : { opacity: [1, 0], transform: ['scale(1) translateY(0px)', 'scale(0.975) translateY(8px)'] },
      { duration: 0.16, ease: 'easeIn' }
    );
    await ctrl.finished.catch(() => {});
    if (seq === animSeq && !chatState.open) {
      rendered = false;
    }
  }

  function updateAssistant(id: string, fn: (m: ChatMessage) => void) {
    messages = messages.map((m) => {
      if (m.id !== id) return m;
      const copy: ChatMessage = {
        ...m,
        tools: m.tools.map((tc) => ({ ...tc })),
        segments: m.segments?.map((seg) =>
          seg.kind === 'tools'
            ? { ...seg, tools: seg.tools.map((tc) => ({ ...tc })) }
            : { ...seg }
        ),
      };
      fn(copy);
      return copy;
    });
  }

  function appendSegmentText(m: ChatMessage, text: string, block = false) {
    if (!m.segments) m.segments = [];
    const last = m.segments[m.segments.length - 1];
    if (last && last.kind === 'text') {
      last.text = block && last.text ? `${last.text}\n\n${text}` : `${last.text}${text}`;
    } else {
      m.segments.push({ id: `seg-${++msgSeq}`, kind: 'text', text });
    }
  }

  function upsertSegmentTool(m: ChatMessage, item: ToolCallItem) {
    if (!m.segments) m.segments = [];
    for (const seg of m.segments) {
      if (seg.kind !== 'tools') continue;
      const idx = seg.tools.findIndex((t) => t.id === item.id);
      if (idx !== -1) {
        seg.tools[idx] = { ...item };
        return;
      }
    }
    const last = m.segments[m.segments.length - 1];
    if (last && last.kind === 'tools') {
      last.tools.push({ ...item });
    } else {
      m.segments.push({ id: `seg-${++msgSeq}`, kind: 'tools', tools: [{ ...item }], open: false });
    }
  }

  function startElapsedTimer() {
    stopElapsedTimer();
    elapsedSec = 0;
    const started = Date.now();
    elapsedTimer = setInterval(() => {
      elapsedSec = Math.floor((Date.now() - started) / 1000);
    }, 500);
  }

  function stopElapsedTimer() {
    if (elapsedTimer) {
      clearInterval(elapsedTimer);
      elapsedTimer = null;
    }
  }

  async function stopStream(isUserStop = true) {
    if (isUserStop) {
      manualStop = true;
      stopping = true;
    }
    if (activeRunId) {
      const id = activeRunId;
      activeRunId = null;
      void postStopChat(id).catch(() => {});
    }
    if (isUserStop) {
      // Let the Stop -> Pause morph register visibly before the stream settles.
      await new Promise((r) => setTimeout(r, 260));
    }
    abortCtrl?.abort();
    abortCtrl = null;
  }

  function applyStreamEvent(asstId: string, ev: import('../lib/types').ChatStreamEvent) {
    if (ev.kind === 'session') {
      activeRunId = ev.run_id;
      if (ev.conversation_id) activeConversationId = ev.conversation_id;
    } else if (ev.kind === 'text_delta') {
      updateAssistant(asstId, (m) => {
        m.text += ev.text;
        appendSegmentText(m, ev.text, false);
      });
      scrollToBottom();
    } else if (ev.kind === 'text') {
      updateAssistant(asstId, (m) => {
        m.text = m.text ? `${m.text}\n\n${ev.text}` : ev.text;
        appendSegmentText(m, ev.text, true);
      });
      scrollToBottom();
    } else if (ev.kind === 'thinking') {
      updateAssistant(asstId, (m) => { m.thinking += ev.text; });
    } else if (ev.kind === 'tool_call') {
      updateAssistant(asstId, (m) => {
        const existing = m.tools.find((tc) => tc.id === ev.id);
        if (existing) {
          existing.name = ev.name;
          if (ev.summary) existing.summary = ev.summary;
          upsertSegmentTool(m, existing);
        } else {
          const item: ToolCallItem = { id: ev.id, name: ev.name, summary: ev.summary, done: false, ok: true };
          m.tools.push(item);
          upsertSegmentTool(m, item);
        }
      });
      scrollToBottom();
    } else if (ev.kind === 'tool_result') {
      updateAssistant(asstId, (m) => {
        const existing = m.tools.find((tc) => tc.id === ev.id);
        if (existing) {
          existing.done = true;
          existing.ok = ev.ok;
          if (ev.summary) existing.summary = ev.summary;
          upsertSegmentTool(m, existing);
        } else {
          const item: ToolCallItem = { id: ev.id, name: ev.name || 'tool', summary: ev.summary, done: true, ok: ev.ok };
          m.tools.push(item);
          upsertSegmentTool(m, item);
        }
      });
    } else if (ev.kind === 'error') {
      updateAssistant(asstId, (m) => {
        m.status = 'error';
        m.errorMsg = ev.message;
      });
    } else if (ev.kind === 'done') {
      if (ev.conversation_id) activeConversationId = ev.conversation_id;
      updateAssistant(asstId, (m) => {
        if (m.status === 'streaming') m.status = ev.ok ? 'done' : 'error';
        if (ev.duration_ms != null) m.durationMs = ev.duration_ms;
        if (ev.cost_usd != null) m.costUsd = ev.cost_usd;
      });
      onTurnDone?.();
      if (ev.ok) flashWorkspaceUpdated();
    }
  }

  async function tryReconnectActiveRun() {
    if (streaming) return;
    try {
      const { runs } = await getActiveChatRuns();
      const target =
        (currentThreadId ? runs.find((r) => r.thread_id === currentThreadId && !r.finished) : undefined) ??
        runs.find((r) => !r.finished);
      if (!target) return;
      if (target.thread_id && currentThreadId !== target.thread_id) {
        try {
          const th = await getChatThread(target.thread_id);
          currentThreadId = th.id;
          currentCreatedMs = th.created_ms;
          currentTitle = th.title;
          currentArchived = th.archived;
          activeConversationId = th.conversation_id ?? target.conversation_id;
          chatState.provider = th.provider;
          messages = th.messages.map((m) => ({
            id: m.id,
            role: m.role,
            provider: m.provider ?? undefined,
            model: m.model ?? undefined,
            effort: m.effort ?? undefined,
            text: m.text,
            thinking: m.thinking,
            tools: m.tools ?? [],
            toolsOpen: false,
            status: m.status === 'streaming' ? 'done' : m.status,
            errorMsg: m.error_msg ?? undefined,
            durationMs: m.duration_ms ?? undefined,
            costUsd: m.cost_usd ?? undefined,
          }));
        } catch {
          // Continue attaching live stream even if saved thread snapshot isn't readable yet.
        }
      }
      // Reuse the trailing empty assistant placeholder if present, else append one.
      let asstId: string;
      const last = messages[messages.length - 1];
      if (last && last.role === 'assistant' && !last.text && last.tools.length === 0) {
        asstId = last.id;
        updateAssistant(asstId, (m) => {
          m.status = 'streaming';
          m.provider = target.provider;
          m.segments = [];
        });
      } else {
        asstId = `m-${++msgSeq}`;
        messages = [
          ...messages,
          {
            id: asstId,
            role: 'assistant',
            provider: target.provider,
            text: '',
            thinking: '',
            tools: [],
            toolsOpen: false,
            segments: [],
            status: 'streaming',
          },
        ];
      }
      activeRunId = target.run_id;
      streaming = true;
      stopping = false;
      manualStop = false;
      startElapsedTimer();
      abortCtrl = new AbortController();
      await tick();
      scrollToBottom();
      try {
        await streamChatRunEvents(
          target.run_id,
          0,
          (ev) => applyStreamEvent(asstId, ev),
          abortCtrl.signal
        );
        updateAssistant(asstId, (m) => {
          if (m.status === 'streaming') m.status = 'done';
        });
      } catch (e) {
        const isAbort = e instanceof DOMException && e.name === 'AbortError';
        updateAssistant(asstId, (m) => {
          m.status = isAbort ? 'done' : 'error';
          if (!isAbort) m.errorMsg = e instanceof Error ? e.message : 'Stream disconnected.';
        });
      } finally {
        stopElapsedTimer();
        streaming = false;
        stopping = false;
        activeRunId = null;
        abortCtrl = null;
        await persistCurrentThread();
        await tick();
        scrollToBottom();
      }
    } catch {
      // Ignore if runs endpoint is unavailable.
    }
  }

  function showImageNotice(msg: string) {
    imageNotice = msg;
    if (imageNoticeTimer) clearTimeout(imageNoticeTimer);
    imageNoticeTimer = setTimeout(() => {
      imageNotice = null;
    }, 3000);
  }

  function readFileAsDataUrl(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result ?? ''));
      reader.onerror = () => reject(new Error('Failed to read image'));
      reader.readAsDataURL(file);
    });
  }

  async function addImageFiles(files: FileList | File[]) {
    const allowed = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];
    const list = Array.from(files).filter((f) => f.type.startsWith('image/') && (allowed.includes(f.type) || /\.(png|jpe?g|webp|gif)$/i.test(f.name)));
    if (list.length === 0) return;
    const room = 8 - pendingImages.length;
    if (room <= 0) {
      showImageNotice(t('chat.imageLimit'));
      return;
    }
    const next: PendingImage[] = [];
    for (const file of list.slice(0, room)) {
      if (file.size > 10 * 1024 * 1024) {
        showImageNotice(t('chat.imageTooLarge'));
        continue;
      }
      try {
        const data_base64 = await readFileAsDataUrl(file);
        if (data_base64) {
          next.push({
            id: `img-${++msgSeq}`,
            name: file.name || 'image.png',
            mime: file.type || 'image/png',
            data_base64,
          });
        }
      } catch {
        // Skip unreadable image.
      }
    }
    if (list.length > room) {
      showImageNotice(t('chat.imageLimit'));
    }
    if (next.length > 0) {
      pendingImages = [...pendingImages, ...next];
    }
  }

  function revealThumb(node: HTMLElement) {
    if (!prefersReducedMotion()) {
      animate(
        node,
        { opacity: [0, 1], transform: ['scale(0.76) translateY(4px)', 'scale(1) translateY(0px)'] },
        { type: 'spring', stiffness: 460, damping: 28, mass: 0.7 }
      );
    }
    return {};
  }

  function syncTextareaHeight() {
    if (!inputEl) return;
    const prevH = lastTextareaH || inputEl.getBoundingClientRect().height || 52;
    inputEl.style.height = 'auto';
    const nextH = Math.max(52, Math.min(160, inputEl.scrollHeight));
    if (Math.abs(nextH - prevH) < 1 || prefersReducedMotion()) {
      inputEl.style.height = `${nextH}px`;
      lastTextareaH = nextH;
      return;
    }
    lastTextareaH = nextH;
    textareaHCtrl?.stop();
    inputEl.style.height = `${prevH}px`;
    textareaHCtrl = animate(
      inputEl,
      { height: [`${prevH}px`, `${nextH}px`] },
      { type: 'spring', stiffness: 440, damping: 34, mass: 0.72 }
    );
  }

  async function animateStripOpen() {
    const seq = ++stripSeq;
    stripHCtrl?.stop();
    stripOpCtrl?.stop();
    const wasRendered = stripRendered;
    const fromH = wasRendered && stripEl ? stripEl.getBoundingClientRect().height : 0;
    const fromOp = wasRendered && stripEl ? Number(getComputedStyle(stripEl).opacity) || 0 : 0;
    stripRendered = true;
    await tick();
    if (seq !== stripSeq || pendingImages.length === 0 || !stripEl || !stripInnerEl) return;
    const targetH = stripInnerEl.scrollHeight;
    lastStripH = targetH;
    if (prefersReducedMotion()) {
      stripEl.style.height = 'auto';
      stripEl.style.opacity = '1';
      stripEl.style.overflow = 'visible';
      return;
    }
    stripEl.style.overflow = 'hidden';
    stripEl.style.height = `${fromH}px`;
    stripEl.style.opacity = `${fromOp}`;
    stripHCtrl = animate(
      stripEl,
      { height: [`${fromH}px`, `${targetH}px`] },
      { type: 'spring', stiffness: 400, damping: 32, mass: 0.78 }
    );
    stripOpCtrl = animate(stripEl, { opacity: [fromOp, 1] }, { duration: 0.2, ease: 'easeOut' });
    void stripOpCtrl.finished.catch(() => {}).then(() => {
      if (seq === stripSeq && pendingImages.length > 0 && stripEl) stripEl.style.opacity = '1';
    });
    void stripHCtrl.finished.catch(() => {}).then(() => {
      if (seq === stripSeq && pendingImages.length > 0 && stripEl) {
        stripEl.style.height = 'auto';
        stripEl.style.overflow = 'visible';
      }
    });
  }

  async function animateStripClose(explicitFromH?: number) {
    const seq = ++stripSeq;
    stripHCtrl?.stop();
    stripOpCtrl?.stop();
    if (!stripRendered) return;
    if (prefersReducedMotion() || !stripEl) {
      stripRendered = false;
      return;
    }
    const measuredH = stripEl.getBoundingClientRect().height;
    const fromH = explicitFromH || (measuredH > 24 ? measuredH : lastStripH);
    const fromOp = Number(getComputedStyle(stripEl).opacity);
    if (fromH <= 0) {
      stripRendered = false;
      return;
    }
    stripEl.style.overflow = 'hidden';
    stripEl.style.height = `${fromH}px`;
    stripHCtrl = animate(
      stripEl,
      { height: [`${fromH}px`, '0px'] },
      { type: 'spring', stiffness: 390, damping: 34, mass: 0.78 }
    );
    stripOpCtrl = animate(
      stripEl,
      { opacity: [Number.isFinite(fromOp) ? fromOp : 1, 0] },
      { duration: 0.2, ease: [0.22, 1, 0.36, 1] }
    );
    await stripHCtrl.finished.catch(() => {});
    if (seq === stripSeq && pendingImages.length === 0) {
      stripRendered = false;
      lastStripH = 0;
    }
  }

  $effect(() => {
    const has = pendingImages.length > 0;
    if (has && !lastHasImages) {
      lastHasImages = true;
      void animateStripOpen();
    } else if (!has && lastHasImages) {
      lastHasImages = false;
      void animateStripClose(lastStripH);
    }
  });

  $effect(() => {
    void draft;
    void tick().then(() => syncTextareaHeight());
  });

  async function removePendingImage(id: string) {
    if (removingIds.has(id)) return;
    removingIds.add(id);
    const el = thumbEls[id];
    const isLast = pendingImages.length === 1;
    // Capture full strip height BEFORE Svelte removes the last thumbnail from the DOM.
    if (stripEl) {
      const h = stripEl.getBoundingClientRect().height;
      if (h > 0) lastStripH = h;
    }
    try {
      if (isLast && el && stripEl && !prefersReducedMotion()) {
        // Keep the last thumbnail mounted while it gently scales down in sync with the strip collapsing.
        el.style.pointerEvents = 'none';
        lastHasImages = false;
        const thumbCtrl = animate(
          el,
          { opacity: [1, 0], transform: ['scale(1)', 'scale(0.84)'] },
          { duration: 0.22, ease: [0.22, 1, 0.36, 1] }
        );
        const stripDone = animateStripClose(lastStripH);
        await Promise.all([thumbCtrl.finished.catch(() => {}), stripDone]);
        pendingImages = pendingImages.filter((img) => img.id !== id);
        if (pendingImages.length === 0) {
          stripRendered = false;
          lastStripH = 0;
        }
        return;
      }
      if (el && !prefersReducedMotion()) {
        el.style.pointerEvents = 'none';
        const w = el.offsetWidth;
        const ctrl = animate(
          el,
          {
            opacity: [1, 0],
            transform: ['scale(1)', 'scale(0.78)'],
            width: [`${w}px`, '0px'],
            marginRight: ['0px', '-10px'],
          },
          { duration: 0.24, ease: [0.22, 1, 0.36, 1] }
        );
        await ctrl.finished.catch(() => {});
      }
      pendingImages = pendingImages.filter((img) => img.id !== id);
    } finally {
      removingIds.delete(id);
    }
  }

  function handlePaste(e: ClipboardEvent) {
    const items = e.clipboardData?.items;
    if (!items) return;
    const images: File[] = [];
    for (const item of Array.from(items)) {
      if (item.kind === 'file' && item.type.startsWith('image/')) {
        const f = item.getAsFile();
        if (f) images.push(f);
      }
    }
    if (images.length > 0) {
      void addImageFiles(images);
    }
  }

  function handleFilePick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    if (input.files && input.files.length > 0) {
      void addImageFiles(input.files);
    }
    input.value = '';
  }

  function handleDrop(e: DragEvent) {
    e.preventDefault();
    draggingImages = false;
    if (e.dataTransfer?.files && e.dataTransfer.files.length > 0) {
      void addImageFiles(e.dataTransfer.files);
    }
  }

  function openImagePicker() {
    quickMenuOpen = false;
    fileInputEl?.click();
  }

  async function submitFollowUp(rawText: string, mode: ChatFollowUpMode, images: PendingImage[] = pendingImages) {
    const text = rawText.trim();
    if (!text && images.length === 0) return;
    const attached = [...images];
    draft = '';
    pendingImages = [];
    if (mode === 'queue') {
      queuedPrompts = [...queuedPrompts, { id: `q-${++msgSeq}`, text, images: attached }];
      return;
    }
    // Steer: interrupt current run immediately and continue the same conversation.
    steerNextPayload = { text, images: attached };
    manualStop = false;
    await stopStream(false);
  }

  function steerQueuedItem(id: string) {
    const item = queuedPrompts.find((q) => q.id === id);
    if (!item) return;
    queuedPrompts = queuedPrompts.filter((q) => q.id !== id);
    if (!streaming) {
      void sendMessage(item.text, item.images);
      return;
    }
    steerNextPayload = { text: item.text, images: item.images };
    manualStop = false;
    void stopStream(false);
  }

  function removeQueuedItem(id: string) {
    queuedPrompts = queuedPrompts.filter((q) => q.id !== id);
  }

  async function sendMessage(overridePrompt?: string, overrideImages?: PendingImage[]) {
    const attached = overrideImages ? [...overrideImages] : [...pendingImages];
    const text = (overridePrompt ?? draft).trim();
    if (!text && attached.length === 0) return;
    if (streaming) {
      await submitFollowUp(text, selectedFollowUpMode, attached);
      return;
    }
    if (activeInfo && !activeInfo.available) return;
    closePopovers();

    const provider = activeProvider;
    const model = selectedModel === 'default' ? null : selectedModel;
    const effort = selectedEffort === 'default' ? null : selectedEffort;
    const permission = selectedPermission;
    const convId = activeConversationId;

    draft = '';
    if (!overrideImages) pendingImages = [];
    manualStop = false;
    stopping = false;
    if (!currentThreadId) {
      currentThreadId = makeThreadId();
      currentCreatedMs = Date.now();
    }
    const activeTid = currentThreadId;
    const userMsg: ChatMessage = {
      id: `m-${++msgSeq}`,
      role: 'user',
      text,
      thinking: '',
      tools: [],
      toolsOpen: false,
      images: attached.length > 0 ? attached : undefined,
      status: 'done',
    };
    const asstId = `m-${++msgSeq}`;
    const asstMsg: ChatMessage = {
      id: asstId,
      role: 'assistant',
      provider,
      model: model ?? undefined,
      effort: effort ?? undefined,
      text: '',
      thinking: '',
      tools: [],
      toolsOpen: false,
      status: 'streaming',
    };
    messages = [...messages, userMsg, asstMsg];
    streaming = true;
    startElapsedTimer();
    abortCtrl = new AbortController();
    void persistCurrentThread();
    await tick();
    scrollToBottom();

    try {
      await streamChatTurn(
        {
          provider,
          model,
          effort,
          permission,
          prompt: text,
          project_path: projectPath || null,
          conversation_id: convId,
          images: attached.length > 0
            ? attached.map(({ name, mime, data_base64 }) => ({ name, mime, data_base64 }))
            : undefined,
          thread_id: activeTid,
        },
        (ev) => applyStreamEvent(asstId, ev),
        abortCtrl.signal
      );
      updateAssistant(asstId, (m) => {
        if (m.status === 'streaming') m.status = 'done';
      });
    } catch (e) {
      const isAbort = e instanceof DOMException && e.name === 'AbortError';
      updateAssistant(asstId, (m) => {
        m.status = isAbort ? 'done' : 'error';
        if (!isAbort) m.errorMsg = e instanceof Error ? e.message : 'Request failed.';
      });
    } finally {
      stopElapsedTimer();
      streaming = false;
      stopping = false;
      activeRunId = null;
      abortCtrl = null;
      await persistCurrentThread();
      await tick();
      scrollToBottom();

      // Immediately continue with a steer message, or drain the FIFO queue if not manually stopped.
      if (steerNextPayload) {
        const nextPayload = steerNextPayload;
        steerNextPayload = null;
        void sendMessage(nextPayload.text, nextPayload.images);
      } else if (!manualStop && queuedPrompts.length > 0) {
        const [head, ...rest] = queuedPrompts;
        queuedPrompts = rest;
        if (head) void sendMessage(head.text, head.images);
      }
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key !== 'Enter' || e.shiftKey) return;
    e.preventDefault();
    if (!streaming) {
      void sendMessage();
      return;
    }
    const override = e.metaKey || e.ctrlKey;
    const mode: ChatFollowUpMode = override
      ? selectedFollowUpMode === 'steer'
        ? 'queue'
        : 'steer'
      : selectedFollowUpMode;
    void submitFollowUp(draft, mode);
  }

  function toolCountLabel(count: number): string {
    return count === 1 ? t('chat.toolsUsedOne') : t('chat.toolsUsed', { count });
  }

  $effect(() => {
    void activeProvider;
    glide.onParentValueChange(activeProvider);
  });

  $effect(() => {
    if (chatState.open) {
      if (!rendered) {
        void openDrawer();
      } else {
        const pending = consumePendingChatPrompt();
        if (pending) {
          newConversation();
          draft = pending.prompt;
          if (pending.autoSend && !streaming) void sendMessage();
        }
      }
    } else if (rendered) {
      void closeDrawer();
    }
  });

  onMount(() => {
    void loadChatPrefs();
    const onEsc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      if (settingsOpen) {
        e.stopPropagation();
        settingsOpen = false;
      } else if (deleteAllOpen) {
        e.stopPropagation();
        void closeDeleteAllModal();
      } else if (modelMenuOpen || permMenuOpen || quickMenuOpen) {
        e.stopPropagation();
        closePopovers();
      } else if (chatState.open) {
        closeChat();
      }
    };
    const onDocClick = (e: MouseEvent) => {
      if (!modelMenuOpen && !permMenuOpen && !quickMenuOpen) return;
      const target = e.target as Node | null;
      if (composerEl && target && !composerEl.contains(target)) {
        closePopovers();
      }
    };
    const mq = window.matchMedia('(min-width: 768px)');
    const onMqChange = (e: MediaQueryListEvent) => {
      sidebarWCtrl?.stop();
      sidebarInnerCtrl?.stop();
      sidebarScrimCtrl?.stop();
      if (e.matches) {
        sidebarOpen = true;
        sidebarRendered = true;
        void tick().then(() => {
          if (sidebarEl) {
            sidebarEl.style.width = '272px';
            sidebarEl.style.transform = '';
            sidebarEl.style.opacity = '1';
          }
          if (sidebarInnerEl) {
            sidebarInnerEl.style.opacity = '1';
            sidebarInnerEl.style.transform = '';
          }
        });
      } else {
        sidebarOpen = false;
        sidebarRendered = false;
        closePopovers();
      }
    };
    mq.addEventListener('change', onMqChange);
    window.addEventListener('keydown', onEsc);
    document.addEventListener('click', onDocClick);
    return () => {
      mq.removeEventListener('change', onMqChange);
      window.removeEventListener('keydown', onEsc);
      document.removeEventListener('click', onDocClick);
    };
  });

  async function animateSimplePopover(kind: 'perm' | 'quick', open: boolean) {
    const isPerm = kind === 'perm';
    const seq = isPerm ? ++permPopSeq : ++quickPopSeq;
    const isCurrent = () => (isPerm ? seq === permPopSeq : seq === quickPopSeq);
    const getCtrl = () => (isPerm ? permPopCtrl : quickPopCtrl);
    const setCtrl = (c: ReturnType<typeof animate> | null) => {
      if (isPerm) permPopCtrl = c;
      else quickPopCtrl = c;
    };
    const getEl = () => (isPerm ? permPopoverEl : quickPopoverEl);
    const setRendered = (v: boolean) => {
      if (isPerm) permMenuRendered = v;
      else quickMenuRendered = v;
    };
    const wasRendered = isPerm ? permMenuRendered : quickMenuRendered;

    getCtrl()?.stop();
    if (open) {
      setRendered(true);
      await tick();
      const el = getEl();
      if (!isCurrent() || !el) return;
      el.style.pointerEvents = '';
      if (prefersReducedMotion()) {
        el.style.opacity = '1';
        el.style.transform = 'translateY(0px) scale(1)';
        return;
      }
      const fromOp = wasRendered ? Number(getComputedStyle(el).opacity) || 0 : 0;
      setCtrl(
        animate(
          el,
          {
            opacity: [fromOp, 1],
            transform: ['translateY(8px) scale(0.965)', 'translateY(0px) scale(1)'],
          },
          { type: 'spring', stiffness: 440, damping: 32, mass: 0.76 }
        )
      );
    } else {
      const el = getEl();
      if (!wasRendered) return;
      if (prefersReducedMotion() || !el) {
        setRendered(false);
        return;
      }
      el.style.pointerEvents = 'none';
      const fromOp = Number(getComputedStyle(el).opacity);
      const ctrl = animate(
        el,
        {
          opacity: [Number.isFinite(fromOp) ? fromOp : 1, 0],
          transform: ['translateY(0px) scale(1)', 'translateY(6px) scale(0.965)'],
        },
        { duration: 0.14, ease: [0.32, 0, 0.67, 0] }
      );
      setCtrl(ctrl);
      await ctrl.finished.catch(() => {});
      if (isCurrent() && !(isPerm ? permMenuOpen : quickMenuOpen)) {
        setRendered(false);
      }
    }
  }

  $effect(() => {
    const isOpen = permMenuOpen;
    if (isOpen !== lastPermOpen) {
      lastPermOpen = isOpen;
      void animateSimplePopover('perm', isOpen);
    }
  });

  $effect(() => {
    const isOpen = quickMenuOpen;
    if (isOpen !== lastQuickOpen) {
      lastQuickOpen = isOpen;
      void animateSimplePopover('quick', isOpen);
    }
  });

  $effect(() => {
    const isOpen = modelMenuOpen;
    if (isOpen && !lastMenuOpen) {
      lastMenuOpen = true;
      const seq = ++modelPopSeq;
      const wasRendered = modelMenuRendered;
      modelPopCtrl?.stop();
      modelMenuRendered = true;
      const targetId = hoveredModelId ?? selectedModel;
      const meta = modelList.find((m) => m.id === targetId) ?? null;
      const nextEfforts = effortsForModel(meta);
      const hasEfforts = meta !== null && nextEfforts.length > 0;
      sideSeq++;
      mobileEffortSeq++;
      if (!wasRendered) {
        if (hasEfforts) {
          renderedSideModelId = targetId;
          renderedSideEfforts = nextEfforts;
          sideMenuRendered = true;
          renderedMobileModelId = targetId;
          renderedMobileEfforts = nextEfforts;
          mobileEffortRendered = true;
          lastSideModelId = targetId;
          lastSideSignature = `${nextEfforts.join('|')}:${displayedEffortForModel(targetId)}`;
        } else {
          sideMenuRendered = false;
          mobileEffortRendered = false;
          lastSideModelId = '';
          lastSideSignature = '';
        }
      }
      void (async () => {
        await tick();
        if (seq !== modelPopSeq || !modelMenuOpen || !modelPopoverEl) return;
        modelPopoverEl.style.pointerEvents = '';
        moveHoverPill(targetId, !wasRendered);
        if (!wasRendered && hasEfforts) {
          await syncSideMenuForModel(targetId, 0, 0, true);
        } else if (wasRendered) {
          const prevContentH = sideMenuHeightEl?.getBoundingClientRect().height ?? 0;
          const prevMobileH = mobileEffortEl?.getBoundingClientRect().height ?? 0;
          await syncSideMenuForModel(targetId, prevContentH, prevMobileH, false);
        }
        if (seq !== modelPopSeq || !modelMenuOpen || !modelPopoverEl) return;
        if (prefersReducedMotion()) {
          modelPopoverEl.style.opacity = '1';
          modelPopoverEl.style.transform = 'translateY(0px) scale(1)';
          if (sideMenuEl) {
            sideMenuEl.style.opacity = '1';
            sideMenuEl.style.transform = `translate3d(0px, ${lastSideTargetY}px, 0) scale(1)`;
          }
          return;
        }
        const fromOp = wasRendered ? Number(getComputedStyle(modelPopoverEl).opacity) || 0 : 0;
        modelPopCtrl = animate(
          modelPopoverEl,
          {
            opacity: [fromOp, 1],
            transform: ['translateY(8px) scale(0.965)', 'translateY(0px) scale(1)'],
          },
          { type: 'spring', stiffness: 440, damping: 32, mass: 0.76 }
        );
        if (!wasRendered && hasEfforts && sideMenuEl && window.innerWidth >= 640) {
          sideVisCtrl?.stop();
          sideVisCtrl = animate(
            sideMenuEl,
            {
              opacity: [0, 1],
              transform: [
                `translate3d(-8px, ${lastSideTargetY}px, 0) scale(0.97)`,
                `translate3d(0px, ${lastSideTargetY}px, 0) scale(1)`,
              ],
            },
            { type: 'spring', stiffness: 440, damping: 32, mass: 0.75 }
          );
        }
      })();
    } else if (!isOpen && lastMenuOpen) {
      lastMenuOpen = false;
      const seq = ++modelPopSeq;
      sideSeq++;
      mobileEffortSeq++;
      modelPopCtrl?.stop();
      if (prefersReducedMotion() || !modelPopoverEl) {
        modelMenuRendered = false;
        sideMenuRendered = false;
        mobileEffortRendered = false;
        lastSideModelId = '';
        lastSideSignature = '';
        hoverPillCtrl?.stop();
        stopSideMenuAnims();
        return;
      }
      modelPopoverEl.style.pointerEvents = 'none';
      const fromOp = Number(getComputedStyle(modelPopoverEl).opacity);
      const ctrl = animate(
        modelPopoverEl,
        {
          opacity: [Number.isFinite(fromOp) ? fromOp : 1, 0],
          transform: ['translateY(0px) scale(1)', 'translateY(6px) scale(0.965)'],
        },
        { duration: 0.14, ease: [0.32, 0, 0.67, 0] }
      );
      modelPopCtrl = ctrl;
      void ctrl.finished.catch(() => {}).then(() => {
        if (seq === modelPopSeq && !modelMenuOpen) {
          modelMenuRendered = false;
          sideMenuRendered = false;
          mobileEffortRendered = false;
          lastSideModelId = '';
          lastSideSignature = '';
          hoverPillCtrl?.stop();
          stopSideMenuAnims();
        }
      });
    }
  });

  onDestroy(() => {
    stopElapsedTimer();
    if (imageNoticeTimer) clearTimeout(imageNoticeTimer);
    if (syncFlashTimer) clearTimeout(syncFlashTimer);
    if (deleteAllCloseTimer) clearTimeout(deleteAllCloseTimer);
    modelPopCtrl?.stop();
    permPopCtrl?.stop();
    quickPopCtrl?.stop();
    hoverPillCtrl?.stop();
    stopSideMenuAnims();
    sidebarWCtrl?.stop();
    sidebarInnerCtrl?.stop();
    sidebarScrimCtrl?.stop();
    stripHCtrl?.stop();
    stripOpCtrl?.stop();
    textareaHCtrl?.stop();
    abortCtrl?.abort();
  });
</script>

{#if rendered}
  <div
    use:portal
    class="fixed inset-0 z-[110] flex items-end md:items-center justify-center md:p-4"
    role="dialog"
    aria-modal="true"
    aria-label={t('chat.title')}
  >
    <div
      bind:this={backdropEl}
      class="absolute inset-0 bg-black/40 backdrop-blur-[4px]"
      role="presentation"
      onclick={closeChat}
    ></div>

    <!-- Spacious two-column Antigravity-inspired Chat workspace (full-screen native shell on mobile) -->
    <div
      bind:this={panelEl}
      class="relative z-10 w-full h-[100dvh] md:h-[min(90dvh,56rem)] md:w-[min(76rem,calc(100vw-32px))] flex overflow-hidden bg-[var(--bg-surface)] border-0 md:border md:border-[var(--border-strong)] rounded-none md:rounded-[26px] shadow-[0_32px_90px_-20px_rgba(0,0,0,0.5)]"
      style="padding-bottom: env(safe-area-inset-bottom, 0px);"
    >
      <!-- Left History Sidebar (motion spring collapse/expand on desktop + slide-over with tap-to-dismiss scrim on mobile) -->
      {#if sidebarRendered}
        <div
          bind:this={sidebarScrimEl}
          class="md:hidden absolute inset-0 z-[19] bg-black/35 backdrop-blur-[2px] will-change-[opacity]"
          role="presentation"
          onclick={() => void setSidebarOpen(false)}
        ></div>
        <aside
          bind:this={sidebarEl}
          class="absolute md:relative inset-y-0 left-0 z-20 w-[17rem] max-w-[82vw] md:max-w-none shrink-0 overflow-hidden bg-[var(--bg-canvas)] shadow-xl md:shadow-none will-change-[width,transform]"
        >
          <div
            bind:this={sidebarInnerEl}
            class="w-[17rem] max-w-[82vw] md:max-w-none h-full flex flex-col border-r border-[var(--border)]"
          >
          <div class="p-3 border-b border-[var(--border)] space-y-2.5">
            <div class="flex items-center gap-1.5">
              <button
                type="button"
                class="flex-1 h-9 px-2.5 rounded-[10px] bg-transparent border-0 hover:bg-[var(--accent-soft)] text-[14.5px] font-medium text-[var(--text-primary)] flex items-center gap-2.5 cursor-pointer transition-colors"
                onclick={newConversation}
              >
                <Plus size={18} strokeWidth={1.8} class="shrink-0 text-[var(--text-secondary)]" />
                <span class="truncate">{t('chat.newConversation')}</span>
              </button>
              {#if threads.length > 0}
                <button
                  use:revealPop
                  type="button"
                  class="w-9 h-9 rounded-[10px] bg-transparent border-0 flex items-center justify-center shrink-0 cursor-pointer text-[var(--text-muted)] transition-colors duration-150 hover:bg-[var(--err-soft)] hover:text-[var(--err)]"
                  title={t('chat.deleteAll')}
                  aria-label={t('chat.deleteAll')}
                  onclick={() => void openDeleteAllModal()}
                >
                  <Trash2 size={16} strokeWidth={1.9} />
                </button>
              {/if}
              <button
                type="button"
                class="md:hidden btn !h-10 !w-10 !p-0 !min-w-0 shrink-0"
                aria-label={t('common.close')}
                onclick={() => void setSidebarOpen(false)}
              >
                <X size={16} strokeWidth={2} />
              </button>
            </div>

            <div class="grid grid-cols-2 p-1 rounded-full border border-[var(--border)] bg-[var(--bg-surface)]">
              <button
                type="button"
                class="h-8 rounded-full text-[13px] font-semibold border-0 cursor-pointer transition-colors {historyTab === 'active' ? 'bg-[var(--accent)] text-[var(--accent-text)]' : 'bg-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                onclick={() => (historyTab = 'active')}
              >
                {t('chat.historyActive')}
              </button>
              <button
                type="button"
                class="h-8 rounded-full text-[13px] font-semibold border-0 cursor-pointer transition-colors {historyTab === 'archived' ? 'bg-[var(--accent)] text-[var(--accent-text)]' : 'bg-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                onclick={() => (historyTab = 'archived')}
              >
                {t('chat.historyArchived')}
              </button>
            </div>
          </div>

          <div class="flex-1 overflow-y-auto p-2 min-h-0">
            {#key historyTab}
              <div use:revealCollapse class="space-y-1">
                {#if visibleThreads.length === 0}
                  <div class="px-3 py-8 text-center text-[13px] text-[var(--text-muted)]">
                    {historyTab === 'archived' ? t('chat.historyArchivedEmpty') : t('chat.historyEmpty')}
                  </div>
                {:else}
                  {#each visibleThreads as th (th.id)}
                    {@const isCurr = th.id === currentThreadId}
                    <div
                      bind:this={threadRowEls[th.id]}
                      role="button"
                      tabindex="0"
                      class="group h-11 px-2.5 rounded-[12px] flex items-center gap-2 cursor-pointer transition-colors duration-150 ease-out {isCurr ? 'bg-[var(--accent-soft)] text-[var(--text-primary)]' : 'text-[var(--text-secondary)] hover:bg-[var(--accent-soft)] hover:text-[var(--text-primary)]'}"
                      onclick={() => void openSavedThread(th.id)}
                      onkeydown={(e) => {
                        if (e.key === 'Enter' || e.key === ' ') {
                          e.preventDefault();
                          void openSavedThread(th.id);
                        }
                      }}
                    >
                      <AgentIcon agent={th.provider} size={15} className="shrink-0" />
                      <div class="min-w-0 flex-1">
                        <div class="text-[13.5px] font-medium truncate">{th.title}</div>
                      </div>
                      <div class="relative shrink-0 h-7 w-[3.75rem] flex items-center justify-end">
                        <span
                          class="hidden md:inline text-[11.5px] text-[var(--text-muted)] pointer-events-none transition-all duration-150 ease-out opacity-100 scale-100 group-hover:opacity-0 group-hover:scale-95 group-focus-within:opacity-0 group-focus-within:scale-95"
                        >
                          {relativeAge(th.updated_ms)}
                        </span>
                        <div
                          class="flex items-center gap-0.5 md:absolute md:inset-y-0 md:right-0 md:pointer-events-none md:opacity-0 md:translate-x-1 md:scale-95 md:transition-all md:duration-180 md:ease-[cubic-bezier(0.22,1,0.36,1)] md:group-hover:pointer-events-auto md:group-hover:opacity-100 md:group-hover:translate-x-0 md:group-hover:scale-100 md:group-focus-within:pointer-events-auto md:group-focus-within:opacity-100 md:group-focus-within:translate-x-0 md:group-focus-within:scale-100"
                        >
                          <button
                            type="button"
                            class="w-7 h-7 rounded-full flex items-center justify-center bg-transparent border-0 cursor-pointer text-[var(--text-muted)] transition-colors duration-150 hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
                            title={th.archived ? t('chat.unarchive') : t('chat.archive')}
                            aria-label={th.archived ? t('chat.unarchive') : t('chat.archive')}
                            onclick={(e) => void toggleArchiveThread(th, e)}
                          >
                            {#if th.archived}
                              <ArchiveRestore size={15} strokeWidth={1.9} />
                            {:else}
                              <Archive size={15} strokeWidth={1.9} />
                            {/if}
                          </button>
                          <button
                            type="button"
                            class="w-7 h-7 rounded-full flex items-center justify-center bg-transparent border-0 cursor-pointer text-[var(--text-muted)] transition-colors duration-150 hover:bg-[var(--err-soft)] hover:text-[var(--err)]"
                            title={t('chat.deleteChat')}
                            aria-label={t('chat.deleteChat')}
                            onclick={(e) => void removeThread(th, e)}
                          >
                            <Trash2 size={15} strokeWidth={1.9} />
                          </button>
                        </div>
                      </div>
                    </div>
                  {/each}
                {/if}
              </div>
            {/key}
          </div>

          <div class="shrink-0 px-4 py-3.5 border-t border-[var(--border)] flex items-center justify-center gap-2 text-[var(--text-secondary)] select-none">
            <MessageSquare size={16} strokeWidth={1.9} class="shrink-0" />
            <span class="text-[14px] font-semibold text-[var(--text-primary)] truncate">
              {t('chat.title')}
            </span>
          </div>
          </div>
        </aside>
      {/if}

      <!-- Main Chat Column -->
      <section class="flex-1 flex flex-col min-w-0 min-h-0">
        <!-- Minimal Header (with balanced safe-area clearance on notched mobile devices) -->
        <header
          class="shrink-0 px-3 sm:px-4 pb-2.5 sm:py-3 border-b border-[var(--border)] flex items-center justify-between gap-2.5"
          style="padding-top: max(10px, env(safe-area-inset-top, 0px));"
        >
          <button
            type="button"
            class="btn !h-9 !w-9 !p-0 !min-w-0 shrink-0"
            aria-label={t('chat.toggleSidebar')}
            title={t('chat.toggleSidebar')}
            onclick={() => void setSidebarOpen(!sidebarOpen)}
          >
            <PanelLeft size={17} strokeWidth={1.9} />
          </button>

          <div class="flex items-center justify-end gap-2 shrink-0">
            <!-- Provider gliding pill (fixed --accent-text contrast!) -->
            <div
              bind:this={tabTrackEl}
              role="tablist"
              tabindex="-1"
              aria-label="Provider"
              class="relative grid grid-cols-3 p-0.5 rounded-full border border-[var(--border)] bg-[var(--bg-canvas)] select-none"
              style="touch-action: none;"
              onpointerdown={glide.onPointerDown}
              onpointermove={glide.onPointerMove}
              onpointerup={glide.onPointerUp}
              onpointercancel={glide.onPointerCancel}
            >
              <span
                bind:this={tabPillEl}
                class="absolute top-0.5 bottom-0.5 left-0 rounded-full pointer-events-none will-change-transform bg-[var(--accent)]"
                style="opacity: 0; z-index: 0;"
                aria-hidden="true"
              ></span>
              {#each providerOrder as pid (pid)}
                {@const isActive = pid === visualProvider}
                <button
                  bind:this={tabBtnEls[pid]}
                  type="button"
                  role="tab"
                  aria-selected={isActive}
                  disabled={streaming}
                  class="relative z-10 h-8 px-2.5 sm:px-3 rounded-full flex items-center justify-center gap-1.5 text-[13px] font-semibold bg-transparent border-0 cursor-pointer transition-colors {isActive ? 'text-[var(--accent-text)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                  style="touch-action: none;"
                >
                  <AgentIcon agent={pid} size={15} className="pointer-events-none" />
                  <span class="hidden sm:inline truncate pointer-events-none">{providerShortLabel(pid)}</span>
                </button>
              {/each}
            </div>

            <button
              type="button"
              class="btn !h-9 !w-9 !p-0 !min-w-0 shrink-0"
              aria-label={t('chat.settings')}
              title={t('chat.settings')}
              onclick={() => {
                closePopovers();
                settingsOpen = true;
              }}
            >
              <SlidersHorizontal size={16} strokeWidth={1.9} />
            </button>

            <button
              type="button"
              class="btn !h-9 !w-9 !p-0 !min-w-0 shrink-0"
              aria-label={t('common.close')}
              onclick={closeChat}
            >
              <X size={18} strokeWidth={2} />
            </button>
          </div>
        </header>

        <!-- Messages -->
        <div
          bind:this={scrollEl}
          class="flex-1 overflow-y-auto overscroll-contain px-4 sm:px-6 py-4 sm:py-5 min-h-0 flex flex-col"
        >
          <div class="max-w-[46rem] mx-auto w-full flex-1 flex flex-col {messages.length === 0 ? '' : 'space-y-5'}">
            {#if providerError}
              <div class="surface-soft p-3 text-[13px] text-[var(--err)] border-[var(--err)] bg-[var(--err-soft)] flex items-center gap-2">
                <AlertCircle size={15} strokeWidth={2} class="shrink-0" />
                <span>{providerError}</span>
              </div>
            {:else if activeInfo && !activeInfo.available}
              <div class="surface-soft p-3 text-[13px] text-[var(--warn)] flex items-center gap-2">
                <AlertCircle size={15} strokeWidth={2} class="shrink-0" />
                <span>{t('chat.unavailable')}</span>
              </div>
            {/if}

            {#if messages.length === 0}
              {#key emptyAnimKey}
                <div use:revealEmpty class="my-auto pt-2 pb-3 sm:py-6 flex flex-col items-center text-center space-y-3.5 sm:space-y-5">
                  <span
                    data-empty-icon
                    class="w-12 h-12 sm:w-14 sm:h-14 rounded-[16px] sm:rounded-[18px] flex items-center justify-center border border-[var(--border)] bg-[var(--bg-canvas)] will-change-transform"
                    style="color: {providerColor(activeProvider)};"
                  >
                    {#key activeProvider}
                      <span use:revealPop class="inline-flex items-center justify-center">
                        <AgentIcon agent={activeProvider} size={26} />
                      </span>
                    {/key}
                  </span>
                  <div data-empty-copy class="space-y-1 sm:space-y-1.5 max-w-md will-change-transform">
                    <div class="text-[18px] sm:text-[20px] font-bold tracking-tight text-[var(--text-primary)]">{t('chat.emptyTitle')}</div>
                    <p class="text-[13.5px] sm:text-[14.5px] text-[var(--text-secondary)] leading-relaxed m-0">
                      {t('chat.emptyBody')}
                    </p>
                  </div>
                  <div class="grid grid-cols-1 sm:grid-cols-2 gap-2 sm:gap-2.5 w-full max-w-xl pt-0.5 sm:pt-1">
                    {#each starters as s (s.id)}
                      {@const StarterIcon = s.icon}
                      <button
                        data-empty-card
                        type="button"
                        class="group surface-soft min-h-[3.75rem] sm:min-h-[5.25rem] px-3.5 sm:px-4 py-3 sm:py-3.5 flex sm:flex-col items-center sm:justify-center gap-2.5 sm:gap-2 text-left sm:text-center text-[13.5px] sm:text-[14px] text-[var(--text-primary)] leading-snug sm:[text-wrap:balance] hover:bg-[var(--accent-soft)] hover:border-[var(--border-strong)] cursor-pointer transition-colors duration-150 will-change-transform"
                        disabled={activeInfo ? !activeInfo.available : false}
                        onclick={() => void sendMessage(s.text)}
                      >
                        <StarterIcon
                          size={18}
                          strokeWidth={1.8}
                          class="shrink-0 text-[var(--text-secondary)] transition-colors duration-150 group-hover:text-[var(--text-primary)]"
                        />
                        <span>{s.text}</span>
                      </button>
                    {/each}
                  </div>
                </div>
              {/key}
            {:else}
              {#each messages as msg (msg.id)}
                <div
                  use:revealMsg
                  class="flex {msg.role === 'user' ? 'justify-end' : 'justify-start'}"
                >
                  {#if msg.role === 'user'}
                    <div class="max-w-[82%] space-y-2 flex flex-col items-end">
                      {#if msg.images && msg.images.length > 0}
                        <div class="flex flex-wrap justify-end gap-1.5">
                          {#each msg.images as img (img.id)}
                            <img
                              src={img.data_base64}
                              alt={img.name}
                              class="w-24 h-16 sm:w-28 sm:h-20 rounded-[12px] object-cover border border-[var(--border-strong)]"
                            />
                          {/each}
                        </div>
                      {/if}
                      {#if msg.text}
                        <div class="rounded-[20px] rounded-br-[6px] px-4 py-3 bg-[var(--accent)] text-[var(--accent-text)] text-[15px] leading-relaxed whitespace-pre-wrap break-words">
                          {msg.text}
                        </div>
                      {/if}
                    </div>
                  {:else}
                    <div class="w-full space-y-2.5">
                      <div class="flex flex-wrap items-center gap-1.5 text-[12.5px] text-[var(--text-muted)]">
                        <AgentIcon agent={msg.provider ?? activeProvider} size={15} />
                        <span class="font-semibold text-[var(--text-secondary)]">
                          {providerShortLabel(msg.provider ?? activeProvider)}
                        </span>
                        {#if msg.model}
                          <span>· {msg.model}</span>
                        {/if}
                        {#if msg.effort}
                          <span>· {effortLabel(msg.effort)}</span>
                        {/if}
                        {#if msg.durationMs != null}
                          <span>· {t('chat.workedFor', { sec: Math.max(1, Math.round(msg.durationMs / 1000)) })}</span>
                        {/if}
                        {#if msg.status === 'streaming'}
                          <span use:revealPop class="inline-flex items-center gap-1 ml-1 text-[var(--info)] font-medium">
                            <LoaderCircle size={14} strokeWidth={2.2} class="animate-spin" />
                            {elapsedSec > 0 ? t('chat.workingFor', { sec: elapsedSec }) : t('chat.running')}
                          </span>
                        {:else if msg.status === 'done'}
                          <span use:revealPop class="inline-flex items-center gap-1 ml-1 text-[var(--ok)] font-medium">
                            <CheckCircle2 size={14} strokeWidth={2} />
                            {t('chat.done')}
                          </span>
                        {:else}
                          <span use:revealPop class="inline-flex items-center gap-1 ml-1 text-[var(--err)] font-medium">
                            <AlertCircle size={14} strokeWidth={2} />
                            {t('chat.failed')}
                          </span>
                        {/if}
                      </div>

                      {#if msg.thinking || (msg.status === 'streaming' && !msg.text)}
                        <ChatThinking
                          thinking={msg.thinking}
                          active={msg.status === 'streaming'}
                          label={msg.status === 'streaming'
                            ? elapsedSec > 0
                              ? t('chat.thinkingFor', { sec: elapsedSec })
                              : t('chat.thinking')
                            : t('chat.thoughtProcess')}
                        />
                      {/if}

                      {#if msg.segments && msg.segments.length > 0}
                        {#each msg.segments as seg, segIdx (seg.id)}
                          {#if seg.kind === 'tools'}
                            <ChatToolCalls
                              tools={seg.tools}
                              label={toolCountLabel(seg.tools.length)}
                              bind:open={seg.open}
                            />
                          {:else if seg.text}
                            <ChatProse
                              text={seg.text}
                              streaming={msg.status === 'streaming' && segIdx === msg.segments.length - 1}
                            />
                          {/if}
                        {/each}
                      {:else}
                        {#if msg.tools.length > 0}
                          <ChatToolCalls
                            tools={msg.tools}
                            label={toolCountLabel(msg.tools.length)}
                            bind:open={msg.toolsOpen}
                          />
                        {/if}

                        {#if msg.text}
                          <ChatProse text={msg.text} streaming={msg.status === 'streaming'} />
                        {/if}
                      {/if}

                      {#if msg.errorMsg}
                        <div class="surface-soft px-4 py-3 border-[var(--err)] bg-[var(--err-soft)] text-[var(--err)] text-[14px] break-words">
                          {msg.errorMsg}
                        </div>
                      {/if}
                    </div>
                  {/if}
                </div>
              {/each}
            {/if}
          </div>
        </div>

        <!-- Centered Antigravity-style composer -->
        <div class="shrink-0 px-3 sm:px-6 pt-2 pb-3 bg-[var(--bg-surface)]">
          <div bind:this={composerEl} class="relative max-w-[46rem] mx-auto w-full space-y-2">
            {#if syncFlash}
              <div
                use:revealPop
                class="flex items-center justify-center gap-1.5 text-[12.5px] font-semibold text-[var(--ok)] bg-[var(--ok-soft)] border border-[var(--ok)] rounded-full py-1 px-3.5 mx-auto w-fit"
              >
                <CheckCircle2 size={15} strokeWidth={2.2} />
                <span>{t('chat.workspaceUpdated')}</span>
              </div>
            {/if}

            <!-- Desktop: Fixed wide Model + spring-tracked cascading Thinking Effort Popover -->
            {#if modelMenuRendered}
              <div
                bind:this={modelPopoverEl}
                style="opacity: 0;"
                class="hidden sm:flex absolute bottom-[calc(100%+8px)] left-0 z-30 flex-row items-start gap-2 max-w-[calc(100vw-24px)] will-change-[transform,opacity]"
              >
                <div class="w-[min(21.5rem,calc(100vw-24px))] shrink-0 rounded-[20px] border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[0_24px_60px_-14px_rgba(0,0,0,0.45)] overflow-hidden flex flex-col max-h-[30rem]">
                  <div class="px-4 py-3 border-b border-[var(--border)] flex items-center justify-between gap-2 shrink-0">
                    <span class="text-[14.5px] font-semibold text-[var(--text-secondary)]">{t('chat.model')}</span>
                    <button
                      type="button"
                      class="w-8 h-8 rounded-full flex items-center justify-center bg-transparent border-0 cursor-pointer text-[var(--text-secondary)] hover:bg-[var(--bg-card-tint)] hover:text-[var(--text-primary)]"
                      title={t('chat.refreshProviders')}
                      aria-label={t('chat.refreshProviders')}
                      onclick={() => void refreshProviders(true)}
                    >
                      <RefreshCw size={15} strokeWidth={2} class={loadingProviders ? 'animate-spin' : ''} />
                    </button>
                  </div>
                  <div
                    bind:this={modelListEl}
                    class="relative overflow-y-auto py-1.5 px-1.5 space-y-0.5"
                    onscroll={() => {
                      if (!sideMenuEl || !sideMenuRendered || window.innerWidth < 640) return;
                      const targetId = hoveredModelId ?? selectedModel;
                      const cardHeaderH = sideMenuHeaderEl?.offsetHeight ?? 48;
                      const contentH =
                        sideMenuHeightEl?.getBoundingClientRect().height ??
                        sideMenuContentEl?.scrollHeight ??
                        0;
                      positionSideMenuY(targetId, cardHeaderH + contentH + 2, true);
                    }}
                  >
                    <span
                      bind:this={hoverPillEl}
                      class="absolute left-1.5 right-1.5 top-0 rounded-[12px] bg-[var(--bg-card-tint)] pointer-events-none will-change-transform"
                      style="opacity: 0; height: 42px; z-index: 0;"
                      aria-hidden="true"
                    ></span>
                    {#each modelList as m (m.id)}
                      {@const isSelected = m.id === selectedModel}
                      {@const rowEfforts = effortsForModel(m)}
                      <button
                        bind:this={modelRowEls[m.id]}
                        type="button"
                        class="relative z-10 w-full px-3 py-2.5 rounded-[12px] flex items-center justify-between gap-3 text-left border-0 bg-transparent cursor-pointer"
                        onmouseenter={() => setFocusedModel(m.id)}
                        onfocus={() => setFocusedModel(m.id)}
                        onclick={() => pickModelAndEffort(m.id)}
                      >
                        <span class="flex items-center gap-2.5 min-w-0">
                          <AgentIcon agent={iconAgentForModel(m)} size={17} className="shrink-0" />
                          <span class="text-[15px] font-medium truncate text-[var(--text-primary)]">{m.label}</span>
                          {#if isSelected && rowEfforts.length > 0}
                            <span class="text-[13.5px] text-[var(--text-muted)] shrink-0">{effortLabel(selectedEffort)}</span>
                          {/if}
                        </span>
                        <span class="flex items-center shrink-0 text-[var(--text-muted)]">
                          {#if isSelected}
                            <Check size={16} strokeWidth={2.4} class="text-[var(--text-primary)]" />
                          {:else if rowEfforts.length > 1}
                            <ChevronRight size={16} strokeWidth={2} />
                          {/if}
                        </span>
                      </button>
                    {/each}
                  </div>
                  {#if mobileEffortRendered}
                    <div
                      bind:this={mobileEffortEl}
                      class="sm:hidden overflow-hidden will-change-[height,opacity]"
                    >
                      <div bind:this={mobileEffortInnerEl} class="border-t border-[var(--border)] p-3 space-y-1.5">
                        <div class="text-[12.5px] font-semibold text-[var(--text-muted)]">{t('chat.thinkingEffort')}</div>
                        <div class="flex flex-wrap gap-1.5">
                          {#each renderedMobileEfforts as eff (eff)}
                            {@const targetModelId = renderedMobileModelId || selectedModel}
                            {@const effActive = eff === displayedEffortForModel(targetModelId)}
                            <button
                              type="button"
                              class="h-8 px-3 rounded-full text-[13.5px] font-medium border cursor-pointer transition-colors {effActive ? 'bg-[var(--accent)] text-[var(--accent-text)] border-[var(--accent)]' : 'bg-[var(--bg-canvas)] text-[var(--text-secondary)] border-[var(--border)]'}"
                              onclick={() => pickModelAndEffort(targetModelId, eff)}
                            >
                              {effortLabel(eff)}
                            </button>
                          {/each}
                        </div>
                      </div>
                    </div>
                  {/if}
                </div>

                {#if sideMenuRendered}
                  <div
                    bind:this={sideMenuEl}
                    class="hidden sm:flex flex-col w-[12rem] shrink-0 rounded-[20px] border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[0_24px_60px_-14px_rgba(0,0,0,0.45)] overflow-hidden will-change-[transform,opacity]"
                  >
                    <div
                      bind:this={sideMenuHeaderEl}
                      class="shrink-0 px-4 py-3 border-b border-[var(--border)] text-[14.5px] font-semibold text-[var(--text-secondary)]"
                    >
                      {t('chat.thinkingEffort')}
                    </div>
                    <div bind:this={sideMenuHeightEl} class="overflow-hidden will-change-[height]">
                      <div bind:this={sideMenuContentEl} class="py-1.5 px-1.5 space-y-0.5">
                        {#each renderedSideEfforts as eff (eff)}
                          {@const effActive = eff === displayedEffortForModel(renderedSideModelId)}
                          <button
                            type="button"
                            class="w-full px-3 py-2.5 rounded-[12px] flex items-center justify-between gap-2 text-left text-[15px] border-0 cursor-pointer transition-colors {effActive ? 'bg-[var(--bg-card-tint)] font-semibold text-[var(--text-primary)]' : 'bg-transparent font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-card-tint)] hover:text-[var(--text-primary)]'}"
                            onclick={() => pickModelAndEffort(renderedSideModelId, eff)}
                          >
                            <span>{effortLabel(eff)}</span>
                            {#if effActive}
                              <Check size={16} strokeWidth={2.4} class="text-[var(--text-primary)]" />
                            {/if}
                          </button>
                        {/each}
                      </div>
                    </div>
                  </div>
                {/if}
              </div>
            {/if}

            <!-- Desktop: Permissions Popover -->
            {#if permMenuRendered}
              <div
                bind:this={permPopoverEl}
                style="opacity: 0;"
                class="hidden sm:block absolute bottom-[calc(100%+8px)] right-0 z-30 w-[min(21rem,calc(100vw-24px))] rounded-[20px] border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[0_24px_60px_-14px_rgba(0,0,0,0.45)] overflow-hidden will-change-[transform,opacity]"
              >
                <div class="px-4 py-3 border-b border-[var(--border)] text-[14.5px] font-semibold text-[var(--text-secondary)]">
                  {t('chat.perm.title')}
                </div>
                <div class="py-1.5 px-1.5 space-y-0.5">
                  {#each permOrder as mode (mode)}
                    {@const active = mode === selectedPermission}
                    <button
                      type="button"
                      class="w-full px-3 py-2.5 rounded-[12px] flex items-start justify-between gap-2.5 text-left border-0 cursor-pointer transition-colors {active ? 'bg-[var(--bg-card-tint)]' : 'bg-transparent hover:bg-[var(--bg-card-tint)]'}"
                      onclick={() => pickPermission(mode)}
                    >
                      <span class="flex items-start gap-2.5 min-w-0">
                        {#if mode === 'bypass'}
                          <ShieldAlert size={17} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--warn)]" />
                        {:else if mode === 'plan'}
                          <Shield size={17} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--info)]" />
                        {:else}
                          <ShieldCheck size={17} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--ok)]" />
                        {/if}
                        <span class="min-w-0">
                          <span class="block text-[14.5px] font-semibold text-[var(--text-primary)]">{permLabel(mode)}</span>
                          <span class="block text-[12.5px] text-[var(--text-muted)] leading-snug mt-0.5">{permDesc(mode)}</span>
                        </span>
                      </span>
                      {#if active}
                        <Check size={16} strokeWidth={2.4} class="shrink-0 mt-0.5 text-[var(--text-primary)]" />
                      {/if}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}

            <!-- Desktop: Quick Actions (+) Popover -->
            {#if quickMenuRendered}
              <div
                bind:this={quickPopoverEl}
                style="opacity: 0;"
                class="hidden sm:block absolute bottom-[calc(100%+8px)] left-0 z-30 w-[min(21rem,calc(100vw-24px))] rounded-[20px] border border-[var(--border-strong)] bg-[var(--bg-surface)] shadow-[0_24px_60px_-14px_rgba(0,0,0,0.45)] overflow-hidden will-change-[transform,opacity]"
              >
                <div class="px-4 py-3 border-b border-[var(--border)] text-[14.5px] font-semibold text-[var(--text-secondary)]">
                  {t('chat.quickActions')}
                </div>
                <div class="p-1.5 border-b border-[var(--border)]">
                  <button
                    type="button"
                    class="w-full px-3 py-2.5 rounded-[12px] flex items-center gap-2.5 text-left text-[14.5px] font-medium text-[var(--text-primary)] bg-transparent border-0 cursor-pointer hover:bg-[var(--accent-soft)] transition-colors"
                    onclick={openImagePicker}
                  >
                    <Paperclip size={16} strokeWidth={1.9} class="shrink-0 text-[var(--text-secondary)]" />
                    <span>{t('chat.attachImages')}</span>
                  </button>
                </div>
                <div class="py-1.5 px-1.5 space-y-0.5">
                  {#each starters as s (s.id)}
                    {@const QuickIcon = s.icon}
                    <button
                      type="button"
                      class="w-full px-3 py-2.5 rounded-[12px] flex items-center gap-2.5 text-left text-[14px] text-[var(--text-primary)] bg-transparent border-0 cursor-pointer hover:bg-[var(--bg-card-tint)] leading-snug transition-colors"
                      onclick={() => {
                        quickMenuOpen = false;
                        void sendMessage(s.text);
                      }}
                    >
                      <QuickIcon size={16} strokeWidth={1.8} class="shrink-0 text-[var(--text-secondary)]" />
                      <span>{s.text}</span>
                    </button>
                  {/each}
                </div>
              </div>
            {/if}

            {#if queuedPrompts.length > 0}
              <div
                use:revealPop
                class="rounded-[18px] border border-[var(--border)] bg-[var(--bg-canvas)] overflow-hidden"
              >
                <div class="px-3.5 py-2 border-b border-[var(--border)] flex items-center gap-2 text-[12px] font-semibold text-[var(--text-secondary)]">
                  <ListOrdered size={14} strokeWidth={2} class="shrink-0" />
                  <span>
                    {queuedPrompts.length === 1
                      ? t('chat.queueCountOne')
                      : t('chat.queueCount', { count: queuedPrompts.length })}
                  </span>
                </div>
                <div class="divide-y divide-[var(--border)]">
                  {#each queuedPrompts as q (q.id)}
                    <div use:revealPop class="px-3.5 py-2 flex items-center gap-2.5">
                      <span class="min-w-0 flex-1 text-[13.5px] text-[var(--text-primary)] truncate">
                        {q.text}
                      </span>
                      <button
                        type="button"
                        class="h-7 px-2.5 rounded-full border border-[var(--border)] bg-[var(--bg-surface)] text-[12px] font-medium text-[var(--text-primary)] inline-flex items-center gap-1 cursor-pointer shrink-0 transition-colors hover:bg-[var(--accent-soft)]"
                        title={t('chat.steerNow')}
                        onclick={() => steerQueuedItem(q.id)}
                      >
                        <CornerDownLeft size={13} strokeWidth={2} />
                        <span class="hidden sm:inline">{t('chat.steerNow')}</span>
                      </button>
                      <button
                        type="button"
                        class="w-7 h-7 rounded-full border-0 bg-transparent text-[var(--text-muted)] inline-flex items-center justify-center cursor-pointer shrink-0 transition-colors hover:bg-[var(--err-soft)] hover:text-[var(--err)]"
                        title={t('chat.removeQueued')}
                        aria-label={t('chat.removeQueued')}
                        onclick={() => removeQueuedItem(q.id)}
                      >
                        <X size={14} strokeWidth={2} />
                      </button>
                    </div>
                  {/each}
                </div>
              </div>
            {/if}

            <!-- Hidden native image picker (triggered by + -> Attach images) -->
            <input
              bind:this={fileInputEl}
              type="file"
              accept="image/png,image/jpeg,image/webp,image/gif"
              multiple
              class="hidden"
              onchange={handleFilePick}
            />

            {#if imageNotice}
              <div
                use:revealPop
                class="flex items-center justify-center gap-1.5 text-[12.5px] font-medium text-[var(--warn)] bg-[var(--bg-canvas)] border border-[var(--warn)] rounded-full py-1 px-3 mx-auto w-fit"
              >
                <AlertCircle size={14} strokeWidth={2} />
                <span>{imageNotice}</span>
              </div>
            {/if}

            <!-- Unified Borderless Composer (supports CMD+V paste, drag & drop, and file picker) -->
            <form
              class="relative rounded-[24px] border bg-[var(--bg-canvas)] p-2.5 space-y-1.5 transition-colors duration-150 {draggingImages ? 'border-[var(--accent)] border-dashed bg-[var(--accent-soft)]' : 'border-[var(--border-strong)]'}"
              onsubmit={(e) => {
                e.preventDefault();
                void sendMessage();
              }}
              ondragover={(e) => {
                e.preventDefault();
                draggingImages = true;
              }}
              ondragleave={() => (draggingImages = false)}
              ondrop={handleDrop}
            >
              {#if draggingImages}
                <div class="absolute inset-0 z-20 rounded-[23px] flex items-center justify-center gap-2 bg-[var(--accent-soft)]/90 text-[14px] font-semibold text-[var(--text-primary)] pointer-events-none">
                  <Paperclip size={16} strokeWidth={2} />
                  <span>{t('chat.dropImages')}</span>
                </div>
              {/if}

              {#if stripRendered}
                <div
                  bind:this={stripEl}
                  style="height: 0px; opacity: 0;"
                  class="overflow-hidden will-change-[height,opacity]"
                >
                  <div
                    bind:this={stripInnerEl}
                    class="flex items-center gap-2.5 overflow-x-auto px-2 pt-3 pb-2"
                    style="scrollbar-width: none; mask-image: linear-gradient(to right, black 90%, transparent 100%); -webkit-mask-image: linear-gradient(to right, black 90%, transparent 100%);"
                  >
                    {#each pendingImages as img (img.id)}
                      <div
                        bind:this={thumbEls[img.id]}
                        use:revealThumb
                        class="group relative shrink-0 w-[5.5rem] h-[4rem] rounded-[14px] overflow-visible will-change-[transform,opacity,width]"
                      >
                        <img
                          src={img.data_base64}
                          alt={img.name}
                          class="w-full h-full object-cover rounded-[14px] border border-[var(--border-strong)] bg-[var(--bg-surface)]"
                        />
                        <button
                          type="button"
                          class="absolute -top-1.5 -right-1.5 w-6 h-6 rounded-full bg-[var(--bg-surface)] border border-[var(--border-strong)] text-[var(--text-primary)] shadow-sm flex items-center justify-center cursor-pointer transition-all duration-150 opacity-100 md:opacity-0 md:scale-90 md:group-hover:opacity-100 md:group-hover:scale-100 md:focus:opacity-100 md:focus:scale-100 hover:bg-[var(--err-soft)] hover:text-[var(--err)]"
                          title={t('chat.removeImage')}
                          aria-label={t('chat.removeImage')}
                          onclick={() => void removePendingImage(img.id)}
                        >
                          <X size={13} strokeWidth={2.4} />
                        </button>
                      </div>
                    {/each}
                    <div class="shrink-0 w-4" aria-hidden="true"></div>
                  </div>
                </div>
              {/if}

              <textarea
                bind:this={inputEl}
                bind:value={draft}
                rows="2"
                class="chat-composer-input w-full resize-none text-[16px] leading-relaxed text-[var(--text-primary)] placeholder:text-[var(--text-muted)] px-2.5 pt-1.5 pb-1 min-h-[52px] max-h-40"
                placeholder={composerPlaceholder}
                aria-label={composerPlaceholder}
                onkeydown={handleKeydown}
                onpaste={handlePaste}
              ></textarea>

              <div class="flex items-center justify-between gap-2 px-1 pt-0.5">
                <div class="flex items-center gap-1 min-w-0">
                  <button
                    type="button"
                    class="w-9 h-9 rounded-full flex items-center justify-center bg-transparent border-0 cursor-pointer text-[var(--text-secondary)] hover:bg-[var(--bg-card-tint)] hover:text-[var(--text-primary)] shrink-0"
                    aria-label={t('chat.quickActions')}
                    title={t('chat.quickActions')}
                    onclick={() => {
                      const next = !quickMenuOpen;
                      closePopovers();
                      quickMenuOpen = next;
                    }}
                  >
                    <Plus size={19} strokeWidth={2} />
                  </button>

                  <button
                    use:morphPillWidth
                    type="button"
                    class="h-9 p-0 rounded-full flex items-center bg-transparent border border-transparent hover:border-[var(--border)] hover:bg-[var(--bg-card-tint)] cursor-pointer text-[14.5px] min-w-0 max-w-full overflow-hidden transition-colors will-change-[width]"
                    aria-expanded={modelMenuOpen}
                    aria-label="{t('chat.model')} & {t('chat.effort')}"
                    onclick={() => {
                      const next = !modelMenuOpen;
                      closePopovers();
                      modelMenuOpen = next;
                      if (next) hoveredModelId = selectedModel;
                    }}
                  >
                    <span data-pill-inner class="inline-flex items-center gap-1.5 pl-2.5 pr-2 whitespace-nowrap shrink-0">
                      <AgentIcon agent={activeProvider} size={17} className="shrink-0" />
                      {#key `${activeProvider}-${activeModelMeta?.id ?? 'default'}-${selectedEffort}`}
                        <span class="inline-flex items-center gap-1.5">
                          <span class="font-medium text-[var(--text-primary)]">
                            {activeModelMeta?.label ?? t('chat.defaultOpt')}
                          </span>
                          {#if effortsForModel(activeModelMeta).length > 0}
                            <span class="text-[var(--text-muted)] hidden sm:inline">
                              {effortLabel(selectedEffort)}
                            </span>
                          {/if}
                        </span>
                      {/key}
                      <Gauge size={15} strokeWidth={2} class="shrink-0 text-[var(--warn)]" />
                      <ChevronDown
                        size={15}
                        strokeWidth={2}
                        class="shrink-0 text-[var(--text-muted)] transition-transform duration-200 {modelMenuOpen ? 'rotate-180' : ''}"
                      />
                    </span>
                  </button>
                </div>

                <div class="flex items-center gap-1.5 shrink-0">
                  <button
                    use:morphPillWidth
                    type="button"
                    class="h-9 p-0 rounded-full flex items-center bg-transparent border border-transparent hover:border-[var(--border)] hover:bg-[var(--bg-card-tint)] cursor-pointer text-[14px] font-medium overflow-hidden transition-colors will-change-[width] {selectedPermission === 'bypass' ? 'text-[var(--warn)]' : selectedPermission === 'plan' ? 'text-[var(--info)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                    aria-expanded={permMenuOpen}
                    aria-label={t('chat.perm.title')}
                    title={permDesc(selectedPermission)}
                    onclick={() => {
                      const next = !permMenuOpen;
                      closePopovers();
                      permMenuOpen = next;
                    }}
                  >
                    <span data-pill-inner class="inline-flex items-center gap-1.5 px-2.5 whitespace-nowrap shrink-0">
                      {#if selectedPermission === 'bypass'}
                        <ShieldAlert size={16} strokeWidth={2} class="shrink-0" />
                      {:else if selectedPermission === 'plan'}
                        <Shield size={16} strokeWidth={2} class="shrink-0" />
                      {:else}
                        <ShieldCheck size={16} strokeWidth={2} class="shrink-0" />
                      {/if}
                      <span class="hidden sm:inline">{permLabel(selectedPermission)}</span>
                    </span>
                  </button>

                  {#if streaming}
                    {#if draft.trim() || pendingImages.length > 0}
                      <button
                        use:revealPop
                        type="submit"
                        class="btn !h-10 !w-10 !p-0 !min-w-0 !rounded-full shrink-0 border border-[var(--border-strong)] bg-[var(--bg-surface)] text-[var(--text-primary)]"
                        aria-label={selectedFollowUpMode === 'steer' ? t('chat.steerNow') : t('chat.followUp.queue')}
                        title={composerPlaceholder}
                      >
                        {#if selectedFollowUpMode === 'steer'}
                          <CornerDownLeft size={16} strokeWidth={2.2} />
                        {:else}
                          <ListOrdered size={16} strokeWidth={2.1} />
                        {/if}
                      </button>
                    {/if}
                    <button
                      use:revealPop
                      type="button"
                      disabled={stopping}
                      class="btn !h-10 !w-10 !p-0 !min-w-0 !rounded-full shrink-0 !bg-[var(--accent)] !text-[var(--accent-text)] !border-transparent transition-transform duration-150 active:scale-95 disabled:opacity-85"
                      aria-label={t('chat.stop')}
                      title={t('chat.stop')}
                      onclick={() => void stopStream(true)}
                    >
                      {#if stopping}
                        <span use:revealIconMorph class="inline-flex items-center justify-center">
                          <Pause size={15} strokeWidth={2.2} fill="currentColor" />
                        </span>
                      {:else}
                        <span use:revealIconMorph class="inline-flex items-center justify-center">
                          <Square size={14} strokeWidth={2} fill="currentColor" />
                        </span>
                      {/if}
                    </button>
                  {:else}
                    <button
                      type="submit"
                      class="btn btn-primary !h-10 !w-10 !p-0 !min-w-0 !rounded-full shrink-0"
                      disabled={(!draft.trim() && pendingImages.length === 0) || (activeInfo ? !activeInfo.available : false)}
                      aria-label={t('chat.send')}
                      title={t('chat.send')}
                    >
                      <ArrowUp size={19} strokeWidth={2.2} />
                    </button>
                  {/if}
                </div>
              </div>
            </form>
          </div>
        </div>
      </section>
    </div>

    <!-- Native iOS-style Mobile Bottom Sheets (<640px) -->
    <ChatMobileSheet
      open={modelMenuOpen}
      title={t('chat.model')}
      onclose={() => {
        modelMenuOpen = false;
        hoveredModelId = null;
      }}
    >
      {#snippet headerAction()}
        <button
          type="button"
          class="w-9 h-9 rounded-full flex items-center justify-center bg-[var(--bg-canvas)] border border-[var(--border)] cursor-pointer text-[var(--text-secondary)]"
          title={t('chat.refreshProviders')}
          aria-label={t('chat.refreshProviders')}
          onclick={() => void refreshProviders(true)}
        >
          <RefreshCw size={15} strokeWidth={2} class={loadingProviders ? 'animate-spin' : ''} />
        </button>
      {/snippet}
      <div class="p-2 space-y-0.5">
        {#each modelList as m (m.id)}
          {@const isSelected = m.id === selectedModel}
          {@const rowEfforts = effortsForModel(m)}
          <button
            type="button"
            class="w-full min-h-[46px] px-3 py-2.5 rounded-[14px] flex items-center justify-between gap-3 text-left border-0 cursor-pointer transition-colors {isSelected ? 'bg-[var(--accent-soft)]' : 'bg-transparent active:bg-[var(--bg-card-tint)]'}"
            onclick={() => pickModelAndEffort(m.id)}
          >
            <span class="flex items-center gap-2.5 min-w-0">
              <AgentIcon agent={iconAgentForModel(m)} size={18} className="shrink-0" />
              <span class="text-[15.5px] font-medium truncate text-[var(--text-primary)]">{m.label}</span>
              {#if isSelected && rowEfforts.length > 0}
                <span class="text-[13px] text-[var(--text-muted)] shrink-0">{effortLabel(selectedEffort)}</span>
              {/if}
            </span>
            {#if isSelected}
              <Check size={17} strokeWidth={2.4} class="shrink-0 text-[var(--text-primary)]" />
            {/if}
          </button>
        {/each}
      </div>
      {#if effortsForModel(activeModelMeta).length > 0}
        <div class="border-t border-[var(--border)] p-3.5 space-y-2.5 bg-[var(--bg-canvas)]">
          <div class="text-[13px] font-semibold text-[var(--text-secondary)]">{t('chat.thinkingEffort')}</div>
          <div class="flex flex-wrap gap-2">
            {#each effortsForModel(activeModelMeta) as eff (eff)}
              {@const effActive = eff === selectedEffort}
              <button
                type="button"
                class="h-10 px-4 rounded-full text-[14px] font-medium border cursor-pointer transition-colors {effActive ? 'bg-[var(--accent)] text-[var(--accent-text)] border-[var(--accent)]' : 'bg-[var(--bg-surface)] text-[var(--text-secondary)] border-[var(--border)]'}"
                onclick={() => pickModelAndEffort(selectedModel, eff)}
              >
                {effortLabel(eff)}
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </ChatMobileSheet>

    <ChatMobileSheet
      open={permMenuOpen}
      title={t('chat.perm.title')}
      onclose={() => (permMenuOpen = false)}
    >
      <div class="p-2 space-y-1">
        {#each permOrder as mode (mode)}
          {@const active = mode === selectedPermission}
          <button
            type="button"
            class="w-full min-h-[56px] px-3.5 py-3 rounded-[14px] flex items-start justify-between gap-3 text-left border-0 cursor-pointer transition-colors {active ? 'bg-[var(--accent-soft)]' : 'bg-transparent active:bg-[var(--bg-card-tint)]'}"
            onclick={() => pickPermission(mode)}
          >
            <span class="flex items-start gap-3 min-w-0">
              {#if mode === 'bypass'}
                <ShieldAlert size={18} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--warn)]" />
              {:else if mode === 'plan'}
                <Shield size={18} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--info)]" />
              {:else}
                <ShieldCheck size={18} strokeWidth={2} class="shrink-0 mt-0.5 text-[var(--ok)]" />
              {/if}
              <span class="min-w-0">
                <span class="block text-[15px] font-semibold text-[var(--text-primary)]">{permLabel(mode)}</span>
                <span class="block text-[13px] text-[var(--text-muted)] leading-snug mt-0.5">{permDesc(mode)}</span>
              </span>
            </span>
            {#if active}
              <Check size={17} strokeWidth={2.4} class="shrink-0 mt-0.5 text-[var(--text-primary)]" />
            {/if}
          </button>
        {/each}
      </div>
    </ChatMobileSheet>

    <ChatMobileSheet
      open={quickMenuOpen}
      title={t('chat.quickActions')}
      onclose={() => (quickMenuOpen = false)}
    >
      <div class="p-2 border-b border-[var(--border)]">
        <button
          type="button"
          class="w-full min-h-[50px] px-3.5 py-3 rounded-[14px] flex items-center gap-3 text-left text-[15px] font-medium text-[var(--text-primary)] bg-transparent border-0 cursor-pointer active:bg-[var(--accent-soft)]"
          onclick={openImagePicker}
        >
          <Paperclip size={18} strokeWidth={1.9} class="shrink-0 text-[var(--text-secondary)]" />
          <span>{t('chat.attachImages')}</span>
        </button>
      </div>
      <div class="p-2 space-y-1">
        {#each starters as s (s.id)}
          {@const QuickIcon = s.icon}
          <button
            type="button"
            class="w-full min-h-[50px] px-3.5 py-3 rounded-[14px] flex items-center gap-3 text-left text-[15px] text-[var(--text-primary)] bg-transparent border-0 cursor-pointer active:bg-[var(--accent-soft)] leading-snug"
            onclick={() => {
              quickMenuOpen = false;
              void sendMessage(s.text);
            }}
          >
            <QuickIcon size={18} strokeWidth={1.8} class="shrink-0 text-[var(--text-secondary)]" />
            <span>{s.text}</span>
          </button>
        {/each}
      </div>
    </ChatMobileSheet>

    <!-- Chat Settings Modal (Desktop centered / Mobile bottom sheet) -->
    <ChatSettingsModal open={settingsOpen} onclose={() => (settingsOpen = false)} />

    <!-- Animated Delete All Saved Chats Confirmation Modal -->
    {#if deleteAllRendered}
      <div
        class="fixed inset-0 z-[130] flex items-center justify-center p-4"
        role="alertdialog"
        aria-modal="true"
        aria-labelledby="delete-all-chats-title"
      >
        <div
          bind:this={deleteAllBackdropEl}
          style="opacity: 0;"
          class="absolute inset-0 bg-black/45 backdrop-blur-[3px]"
          role="presentation"
          onclick={() => void closeDeleteAllModal()}
        ></div>

        <div
          bind:this={deleteAllCardEl}
          style="opacity: 0;"
          class="relative z-10 w-full max-w-[23.5rem] rounded-[26px] border border-[var(--border-strong)] bg-[var(--bg-surface)] p-6 shadow-[0_28px_70px_-16px_rgba(0,0,0,0.5)] will-change-[transform,opacity]"
        >
          {#if deleteAllPhase === 'done'}
            <div use:revealPop class="py-4 flex flex-col items-center text-center gap-3">
              <span class="w-12 h-12 rounded-[16px] bg-[var(--ok-soft)] text-[var(--ok)] flex items-center justify-center">
                <CheckCircle2 size={24} strokeWidth={2} />
              </span>
              <div class="text-[16.5px] font-semibold text-[var(--text-primary)]">
                {deleteAllRemovedCount === 1
                  ? t('chat.deleteAllDoneOne')
                  : t('chat.deleteAllDone', { count: deleteAllRemovedCount })}
              </div>
            </div>
          {:else}
            <div class="space-y-5">
              <div class="flex flex-col items-center text-center gap-3">
                <span class="w-12 h-12 rounded-[16px] shrink-0 bg-[var(--err-soft)] text-[var(--err)] flex items-center justify-center">
                  {#if deleteAllPhase === 'deleting'}
                    <LoaderCircle size={22} strokeWidth={2.1} class="animate-spin" />
                  {:else}
                    <Trash2 size={22} strokeWidth={1.9} />
                  {/if}
                </span>
                <div class="min-w-0 space-y-1.5">
                  <h3 id="delete-all-chats-title" class="text-[17px] font-semibold text-[var(--text-primary)] leading-tight m-0">
                    {t('chat.deleteAllTitle')}
                  </h3>
                  {#key deleteAllIncludeArchived}
                    <p use:revealPop class="text-[13.5px] text-[var(--text-secondary)] leading-relaxed [text-wrap:balance] m-0">
                      {#if deleteAllIncludeArchived}
                        {threads.length === 1
                          ? t('chat.deleteAllBodyAllOne')
                          : t('chat.deleteAllBodyAll', { count: threads.length })}
                      {:else}
                        {activeThreadCount === 1
                          ? t('chat.deleteAllBodyActiveOne')
                          : t('chat.deleteAllBodyActive', { count: activeThreadCount })}
                      {/if}
                    </p>
                  {/key}
                </div>
              </div>

              {#if activeThreadCount > 0 && archivedThreadCount > 0}
                <div class="relative grid grid-cols-2 p-1 rounded-full border border-[var(--border)] bg-[var(--bg-canvas)]">
                  <span
                    class="absolute top-1 bottom-1 left-1 w-[calc(50%-4px)] rounded-full bg-[var(--accent)] pointer-events-none transition-transform duration-200 ease-[cubic-bezier(0.22,1,0.36,1)]"
                    style="transform: translateX({deleteAllIncludeArchived ? '100%' : '0%'});"
                    aria-hidden="true"
                  ></span>
                  <button
                    type="button"
                    disabled={deleteAllPhase === 'deleting'}
                    class="relative z-10 h-9 rounded-full text-[13px] font-semibold border-0 bg-transparent cursor-pointer transition-colors duration-150 {!deleteAllIncludeArchived ? 'text-[var(--accent-text)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                    onclick={() => (deleteAllIncludeArchived = false)}
                  >
                    {t('chat.deleteAllActiveOnly')} ({activeThreadCount})
                  </button>
                  <button
                    type="button"
                    disabled={deleteAllPhase === 'deleting'}
                    class="relative z-10 h-9 rounded-full text-[13px] font-semibold border-0 bg-transparent cursor-pointer transition-colors duration-150 {deleteAllIncludeArchived ? 'text-[var(--accent-text)]' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                    onclick={() => (deleteAllIncludeArchived = true)}
                  >
                    {t('chat.deleteAllIncludeArchived')} ({threads.length})
                  </button>
                </div>
              {/if}

              {#if deleteAllPhase === 'error' && deleteAllError}
                <div
                  use:revealPop
                  class="rounded-[14px] border border-[var(--err)] bg-[var(--err-soft)] px-3.5 py-2.5 text-[13px] text-[var(--err)] flex items-center gap-2"
                >
                  <AlertCircle size={15} strokeWidth={2} class="shrink-0" />
                  <span class="min-w-0 break-words">{deleteAllError}</span>
                </div>
              {/if}

              <div class="grid grid-cols-2 gap-2.5 pt-0.5">
                <button
                  type="button"
                  disabled={deleteAllPhase === 'deleting'}
                  class="h-11 w-full px-4 rounded-full border border-[var(--border)] bg-[var(--bg-canvas)] text-[14.5px] font-medium text-[var(--text-primary)] inline-flex items-center justify-center cursor-pointer transition-colors duration-150 hover:bg-[var(--accent-soft)] disabled:opacity-50"
                  onclick={() => void closeDeleteAllModal()}
                >
                  {t('chat.cancel')}
                </button>
                <button
                  type="button"
                  disabled={deleteAllPhase === 'deleting' || deleteAllTargetCount === 0}
                  class="h-11 w-full px-4 rounded-full border-0 bg-[var(--err)] text-white text-[14.5px] font-semibold inline-flex items-center justify-center gap-1.5 cursor-pointer transition-opacity duration-150 hover:opacity-90 disabled:opacity-60 whitespace-nowrap"
                  onclick={() => void confirmDeleteAllChats()}
                >
                  {#if deleteAllPhase === 'deleting'}
                    <LoaderCircle size={15} strokeWidth={2.2} class="animate-spin shrink-0" />
                    <span>{t('chat.deleting')}</span>
                  {:else}
                    <span>
                      {deleteAllTargetCount === 1
                        ? t('chat.deleteAllConfirmOne')
                        : t('chat.deleteAllConfirm', { count: deleteAllTargetCount })}
                    </span>
                  {/if}
                </button>
              </div>
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/if}
