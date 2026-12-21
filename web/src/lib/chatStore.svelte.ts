import { getChatPrefs, putChatPrefs } from './api';
import { idbGet, idbSet } from './idb';
import type { ChatFollowUpMode, ChatPermissionMode, ChatPrefs, ChatProviderId } from './types';

const PREFS_KEY = 'chat-prefs-v2';

function isProvider(v: unknown): v is ChatProviderId {
  return v === 'antigravity' || v === 'claude' || v === 'codex';
}

function isPermission(v: unknown): v is ChatPermissionMode {
  return v === 'auto' || v === 'accept_edits' || v === 'plan' || v === 'bypass';
}

function isFollowUp(v: unknown): v is ChatFollowUpMode {
  return v === 'queue' || v === 'steer';
}

export const chatState = $state<{
  open: boolean;
  pendingPrompt: string | null;
  pendingAutoSend: boolean;
  provider: ChatProviderId;
  modelByProvider: Partial<Record<ChatProviderId, string>>;
  effortByProvider: Partial<Record<ChatProviderId, string>>;
  permissionByProvider: Partial<Record<ChatProviderId, ChatPermissionMode>>;
  followUpByProvider: Partial<Record<ChatProviderId, ChatFollowUpMode>>;
}>({
  open: false,
  pendingPrompt: null,
  pendingAutoSend: false,
  provider: 'antigravity',
  modelByProvider: {},
  effortByProvider: {},
  permissionByProvider: {},
  followUpByProvider: {},
});

let loaded = false;

function applyPrefs(prefs: Partial<ChatPrefs>) {
  if (isProvider(prefs.provider)) {
    chatState.provider = prefs.provider;
  }
  if (prefs.model_by_provider) {
    chatState.modelByProvider = { ...prefs.model_by_provider };
  }
  if (prefs.effort_by_provider) {
    chatState.effortByProvider = { ...prefs.effort_by_provider };
  }
  if (prefs.permission_by_provider) {
    const clean: Partial<Record<ChatProviderId, ChatPermissionMode>> = {};
    for (const [k, v] of Object.entries(prefs.permission_by_provider)) {
      if (isProvider(k) && isPermission(v)) {
        clean[k] = v;
      }
    }
    chatState.permissionByProvider = clean;
  }
  if (prefs.follow_up_by_provider) {
    const clean: Partial<Record<ChatProviderId, ChatFollowUpMode>> = {};
    for (const [k, v] of Object.entries(prefs.follow_up_by_provider)) {
      if (isProvider(k) && isFollowUp(v)) {
        clean[k] = v;
      }
    }
    chatState.followUpByProvider = clean;
  }
}

function snapshotPrefs(): ChatPrefs {
  return {
    schema_version: 1,
    provider: chatState.provider,
    model_by_provider: { ...chatState.modelByProvider },
    effort_by_provider: { ...chatState.effortByProvider },
    permission_by_provider: { ...chatState.permissionByProvider },
    follow_up_by_provider: { ...chatState.followUpByProvider },
  };
}

/** Load persisted prefs from IndexedDB immediately, then reconcile with disk-backed server prefs. */
export async function loadChatPrefs(): Promise<void> {
  if (loaded) return;
  loaded = true;
  const cached = await idbGet<ChatPrefs>(PREFS_KEY);
  if (cached) applyPrefs(cached);
  try {
    const server = await getChatPrefs();
    applyPrefs(server);
    void idbSet<ChatPrefs>(PREFS_KEY, snapshotPrefs());
  } catch {
    // Keep cached prefs if server is temporarily unreachable.
  }
}

/** Save prefs to both IndexedDB (instant) and `~/.config/cissos/chat-prefs.json` (survives restarts/ports). */
export function saveChatPrefs(): void {
  const snap = snapshotPrefs();
  void idbSet<ChatPrefs>(PREFS_KEY, snap);
  void putChatPrefs(snap).catch(() => {});
}

export function openChat(): void {
  chatState.open = true;
}

export function closeChat(): void {
  chatState.open = false;
}

export function openChatWithPrompt(prompt: string, autoSend = false): void {
  chatState.pendingPrompt = prompt;
  chatState.pendingAutoSend = autoSend;
  chatState.open = true;
}

export function consumePendingChatPrompt(): { prompt: string; autoSend: boolean } | null {
  if (!chatState.pendingPrompt) return null;
  const result = { prompt: chatState.pendingPrompt, autoSend: chatState.pendingAutoSend };
  chatState.pendingPrompt = null;
  chatState.pendingAutoSend = false;
  return result;
}
