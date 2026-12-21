export type ThemeMode = 'auto' | 'dark' | 'light';
export type LocalePreference = 'auto' | 'en-US' | 'nl' | 'ja';
export type ResolvedLocale = 'en-US' | 'nl' | 'ja';
export type ViewId = 'flow' | 'parity' | 'editor' | 'graph';
export type DocPageId = 'why' | 'privacy' | 'terms' | 'manual' | 'uninstall';

export interface ProjectReport {
  path: string;
  repo_root?: string;
  repo_fingerprint: string | null;
  monorepo_subpath?: string;
}

export interface SkillMeta {
  name: string;
  description?: string;
  disable_model_invocation?: boolean;
}

export interface ContextEntry {
  path: string;
  canonical_path?: string;
  symlink_target?: string;
  kind: 'rule' | 'include' | 'skill';
  scope: 'managed_policy' | 'global' | 'project';
  origin: 'central_managed' | 'repo_local' | 'repo_committed' | 'unmanaged_surprise';
  publisher?: PublisherKind;
  publisher_name?: string;
  load_mode:
    | 'always_on'
    | 'conditional_glob'
    | 'conditional_lazy'
    | 'metadata_only'
    | 'truncated'
    | 'shadowed'
    | 'demoted_to_pointer';
  sync_state:
    | 'verified'
    | 'drifted'
    | 'outdated'
    | 'missing'
    | 'unmanaged'
    | 'cloud_placeholder';
  bytes: number;
  loaded_bytes: number;
  est_tokens: number;
  reason: string;
  globs?: string[];
  included_by?: string;
  include_depth?: number;
  skill?: SkillMeta;
  content_sha256?: string;
  pullable?: boolean;
}

export interface AgentReport {
  agent: string;
  display_name: string;
  home: string;
  total_bytes: number;
  total_est_tokens: number;
  budget_bytes?: number;
  budget_est_tokens?: number;
  per_file_max_bytes?: number;
  truncated_count: number;
  entry_count: number;
  entries_omitted?: number;
  entries: ContextEntry[];
  warnings: string[];
}

export interface InspectReport {
  schema_version: number;
  project: ProjectReport;
  agents: AgentReport[];
}

export interface Finding {
  code: string;
  severity: 'error' | 'warning';
  agent: string | null;
  path: string | null;
  line: number | null;
  message: string;
}

export interface CheckReport {
  ok: boolean;
  summary: { errors: number; warnings: number };
  findings: Finding[];
}

export interface DiffReport {
  target: string;
  agent: string | null;
  kind: string | null;
  has_diff: boolean;
  unified: string;
}

export interface PlanItem {
  target: string;
  agent: string;
  kind: string;
  action: 'create' | 'update' | 'unchanged' | 'prune' | 'blocked';
  source_ids: string[];
  fence_id?: string;
  reason: string;
  diff?: string;
}

export interface PlanReport {
  profile: string;
  items: PlanItem[];
  has_blocked: boolean;
  change_count: number;
}

export interface ApplyReport {
  profile: string;
  written: string[];
  pruned: string[];
  unchanged: number;
}

export interface SyncStatus {
  is_repo: boolean;
  branch: string | null;
  has_remote: boolean;
  remote: string | null;
  dirty_count: number;
  unpushed_count: number;
  behind_count: number;
  rebase_in_progress: boolean;
  label: string;
}

export interface AdoptItem {
  source: string;
  central_path: string;
  agent: string;
  kind: string;
  action: string;
  reason?: string;
}

export interface AdoptReport {
  items: AdoptItem[];
  applied?: boolean;
  adopted_count?: number;
}

export interface HistorySnapshot {
  id: string;
  timestamp_ms: number;
  bytes: number;
  preview: string;
}

export interface ContextFileResponse {
  path: string;
  content: string;
  html: string;
  writable: boolean;
}

export type PublisherKind =
  | 'anthropic'
  | 'openai'
  | 'google'
  | 'apple'
  | 'plugin'
  | 'third_party'
  | 'custom'
  | 'local';

export interface SetEntrySourceReport {
  path: string;
  publisher: PublisherKind | null;
  name: string | null;
  cleared: boolean;
}

export interface DeleteEntryTarget {
  path: string;
  agents: string[];
}

export type DeleteItemStatus = 'deleted' | 'blocked' | 'skipped';

export interface DeleteEntryItem {
  path: string;
  target_path: string | null;
  target_kind: 'file' | 'skill_dir' | 'symlink' | 'unknown' | string;
  affected_agents: string[];
  shared_with_unselected: boolean;
  central_managed: boolean;
  snapshot_id: string | null;
  status: DeleteItemStatus;
  reason: string;
}

export interface DeleteEntriesReport {
  dry_run: boolean;
  backup_dir: string | null;
  items: DeleteEntryItem[];
  deleted_count: number;
  blocked_count: number;
  skipped_count: number;
}

export type BackupKind = 'adopt' | 'delete' | 'backup';

export interface BackupFileEntry {
  relative_path: string;
  bytes: number;
  modified_ms?: number | null;
  is_symlink: boolean;
}

export interface BackupSet {
  id: string;
  kind: BackupKind;
  created_ms?: number | null;
  file_count: number;
  total_bytes: number;
  files: BackupFileEntry[];
}

export interface BackupsReport {
  backups_dir: string;
  total_backups: number;
  total_files: number;
  total_bytes: number;
  backups: BackupSet[];
}

export interface BackupFileContent {
  id: string;
  path: string;
  content: string;
  html: string;
}

export interface DeleteBackupsReport {
  deleted_ids: string[];
  deleted_files: number;
  freed_bytes: number;
  missing_ids: string[];
  remaining_backups: number;
  remaining_bytes: number;
}

export interface WorkspacePrefs {
  theme: ThemeMode;
  language?: LocalePreference;
  view: ViewId;
  agentFilter: string;
  selectedProject: string;
  selectedProfile?: string;
  search: string;
}
