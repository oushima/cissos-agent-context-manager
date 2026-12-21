import { t } from './i18n.svelte';
import { IS_DEMO, demoRequest } from './demoData';
import type {
  ApplyReport,
  BackupFileContent,
  BackupsReport,
  CheckReport,
  ContextFileResponse,
  DeleteBackupsReport,
  DeleteEntriesReport,
  DeleteEntryTarget,
  DiffReport,
  HistorySnapshot,
  InspectReport,
  PlanReport,
  ProjectReport,
  PublisherKind,
  SetEntrySourceReport,
  SyncStatus,
} from './types';

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  if (IS_DEMO) {
    return demoRequest<T>(url, init);
  }
  const res = await fetch(url, {
    credentials: 'same-origin',
    ...init,
    headers: {
      ...(init?.body ? { 'Content-Type': 'application/json' } : {}),
      ...init?.headers,
    },
  });
  if (!res.ok) {
    let message = `HTTP ${res.status}`;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      // Keep status message.
    }
    throw new Error(message);
  }
  return (await res.json()) as T;
}

export function getProjects(): Promise<{
  projects: ProjectReport[];
  store_files: string[];
  active_profile: string;
  profiles?: string[];
}> {
  return request('/api/projects');
}

export function syncDisplayLabel(label?: string): string {
  if (!label || label === 'local' || label === 'offline') return t('sync.local');
  if (label === 'synced') return t('sync.synced');
  if (label === 'conflict') return t('sync.conflict');
  if (label === 'dirty') return t('sync.dirty');
  return label;
}

export function syncTooltip(label?: string): string {
  if (!label || label === 'local' || label === 'offline') return t('sync.localTip');
  if (label === 'synced') return t('sync.syncedTip');
  if (label === 'conflict') return t('sync.conflictTip');
  if (label === 'dirty') return t('sync.dirtyTip');
  return t('sync.sheetTitle');
}

export function getInspect(project: string, agent = 'all'): Promise<InspectReport> {
  const qs = new URLSearchParams({ project, agent });
  return request(`/api/inspect?${qs.toString()}`);
}

export function getCheck(project: string, agent = 'all'): Promise<CheckReport> {
  const qs = new URLSearchParams({ project, agent });
  return request(`/api/check?${qs.toString()}`);
}

export function getDiff(target: string): Promise<DiffReport> {
  const qs = new URLSearchParams({ target });
  return request(`/api/diff?${qs.toString()}`);
}

export function getSyncStatus(): Promise<SyncStatus> {
  return request('/api/sync/status');
}

export function getStoreFile(path: string): Promise<{ path: string; content: string }> {
  const qs = new URLSearchParams({ path });
  return request(`/api/file?${qs.toString()}`);
}

export function putStoreFile(path: string, content: string): Promise<{ path: string }> {
  return request('/api/file', {
    method: 'PUT',
    body: JSON.stringify({ path, content }),
  });
}

export function previewMarkdown(markdown: string): Promise<{ html: string }> {
  return request('/api/preview-markdown', {
    method: 'POST',
    body: JSON.stringify({ markdown }),
  });
}

export function postPlan(agent = 'all', profile?: string): Promise<PlanReport> {
  return request('/api/plan', {
    method: 'POST',
    body: JSON.stringify({ agent, profile: profile || null }),
  });
}

export function postApply(agent = 'all', force = false, profile?: string): Promise<ApplyReport> {
  return request('/api/apply', {
    method: 'POST',
    body: JSON.stringify({ agent, force, profile: profile || null }),
  });
}

export function postPull(target: string): Promise<{ central_path: string }> {
  return request('/api/pull', {
    method: 'POST',
    body: JSON.stringify({ target }),
  });
}

export function getContextFile(project: string, path: string): Promise<ContextFileResponse> {
  const qs = new URLSearchParams({ project, path });
  return request(`/api/context-file?${qs.toString()}`);
}

export function putContextFile(
  project: string,
  path: string,
  content: string
): Promise<{ path: string; html: string }> {
  return request('/api/context-file', {
    method: 'PUT',
    body: JSON.stringify({ project, path, content }),
  });
}

export function getContextHistory(
  project: string,
  path: string
): Promise<{ snapshots: HistorySnapshot[] }> {
  const qs = new URLSearchParams({ project, path });
  return request(`/api/context-file/history?${qs.toString()}`);
}

export function getContextSnapshot(
  project: string,
  path: string,
  id: string
): Promise<{ id: string; content: string; html: string }> {
  const qs = new URLSearchParams({ project, path, id });
  return request(`/api/context-file/snapshot?${qs.toString()}`);
}

export function postRestoreSnapshot(
  project: string,
  path: string,
  id: string
): Promise<{ path: string; content: string; html: string }> {
  return request('/api/context-file/restore', {
    method: 'POST',
    body: JSON.stringify({ project, path, id }),
  });
}

export function postDeleteContextEntries(
  project: string,
  targets: DeleteEntryTarget[],
  dryRun = true,
  allowShared = false
): Promise<DeleteEntriesReport> {
  return request('/api/context-entries/delete', {
    method: 'POST',
    body: JSON.stringify({
      project,
      targets,
      dry_run: dryRun,
      allow_shared: allowShared,
    }),
  });
}

export function postSetEntrySource(
  project: string,
  path: string,
  publisher: PublisherKind | null,
  name?: string | null
): Promise<SetEntrySourceReport> {
  return request('/api/context-entries/source', {
    method: 'POST',
    body: JSON.stringify({
      project,
      path,
      publisher: publisher === 'local' ? null : publisher,
      name: name?.trim() || null,
    }),
  });
}

export function getBackups(): Promise<BackupsReport> {
  return request('/api/backups');
}

export function getBackupFile(id: string, path: string): Promise<BackupFileContent> {
  const q = new URLSearchParams({ id, path });
  return request(`/api/backups/file?${q.toString()}`);
}

export function postDeleteBackups(ids: string[], deleteAll = false): Promise<DeleteBackupsReport> {
  return request('/api/backups/delete', {
    method: 'POST',
    body: JSON.stringify({ ids, delete_all: deleteAll }),
  });
}

export function postCreateProfile(name: string): Promise<{ active_profile: string; profiles: string[] }> {
  return request('/api/profiles', {
    method: 'POST',
    body: JSON.stringify({ name }),
  });
}

export function postConfigureRemote(url: string): Promise<SyncStatus> {
  return request('/api/sync/remote', {
    method: 'POST',
    body: JSON.stringify({ url }),
  });
}

export function postAdopt(agent = 'all', apply = false): Promise<Record<string, unknown>> {
  return request('/api/adopt', {
    method: 'POST',
    body: JSON.stringify({ agent, apply }),
  });
}

export function postSync(noPush = false, message?: string): Promise<{ committed: boolean; pushed: boolean; status: SyncStatus }> {
  return request('/api/sync', {
    method: 'POST',
    body: JSON.stringify({ no_push: noPush, message: message || null }),
  });
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes.toLocaleString('en-US')} B`;
  const kb = bytes / 1024;
  return `${kb >= 100 ? Math.round(kb) : kb.toFixed(1)} KB`;
}

export function formatExactBytes(bytes: number): string {
  return `${bytes.toLocaleString('en-US')} bytes`;
}

export function formatTokens(tokens: number): string {
  return `~${tokens.toLocaleString('en-US')} tokens`;
}

export function shortPath(full: string): string {
  const parts = full.split('/');
  if (parts.length <= 3) return full;
  return `…/${parts.slice(-2).join('/')}`;
}

export function fileName(full: string): string {
  const parts = full.split('/');
  return parts[parts.length - 1] || full;
}

export function agentColor(agent: string): string {
  if (agent === 'claude') return 'var(--claude)';
  if (agent === 'codex') return 'var(--codex)';
  if (agent === 'antigravity') return 'var(--antigravity)';
  return 'var(--accent)';
}

export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
