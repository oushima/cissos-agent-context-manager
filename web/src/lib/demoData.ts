import type {
  AgentReport,
  ApplyReport,
  BackupFileContent,
  BackupsReport,
  CheckReport,
  ContextEntry,
  ContextFileResponse,
  DeleteBackupsReport,
  DeleteEntriesReport,
  DiffReport,
  Finding,
  HistorySnapshot,
  InspectReport,
  PlanReport,
  ProjectReport,
  PublisherKind,
  SetEntrySourceReport,
  SyncStatus,
} from './types';

export const IS_DEMO = import.meta.env.VITE_DEMO === 'true';

const DEMO_PROJECTS: ProjectReport[] = [
  {
    path: '~/code/acme-web',
    repo_root: '~/code/acme-web',
    repo_fingerprint: 'acme-web',
  },
  {
    path: '~/code/api-gateway',
    repo_root: '~/code/api-gateway',
    repo_fingerprint: 'api-gateway',
  },
];

const storeFiles = new Map<string, string>([
  [
    'rules/engineering-standards.md',
    `---
id: engineering-standards
description: Core engineering standards shared across all AI coding agents
scope: global
load_mode: always_on
priority: 100
---
# Engineering Standards

- Keep changes minimal, readable, and well tested.
- Never commit secrets, API tokens, or local machine paths.
- Handle errors explicitly with clear, actionable messages.
- Verify desktop and mobile layouts for every UI change.
`,
  ],
  [
    'rules/testing-policy.md',
    `---
id: testing-policy
description: Testing policy and verification expectations
scope: global
load_mode: always_on
priority: 90
---
# Testing Policy

Run targeted automated tests for every change and preserve existing coverage.
`,
  ],
  [
    'rules/security-baseline.md',
    `---
id: security-baseline
description: Security baseline for local tools and web APIs
scope: global
load_mode: always_on
priority: 80
---
# Security Baseline

- Validate every external input at system boundaries.
- Enforce strict path allowlists and refuse symlink traversal.
- Sanitize all rendered HTML previews.
`,
  ],
]);

let profiles = ['Personal', 'Work'];
let activeProfile = 'Personal';
let syncStatus: SyncStatus = {
  is_repo: false,
  branch: null,
  has_remote: false,
  remote: null,
  dirty_count: 0,
  unpushed_count: 0,
  behind_count: 0,
  rebase_in_progress: false,
  label: 'local',
};

const contentMap = new Map<string, string>();
const sourceOverrides = new Map<string, { publisher: PublisherKind; name?: string | null }>();
let driftedRuleState: 'drifted' | 'verified' = 'drifted';

function seedContent() {
  if (contentMap.size > 0) return;
  contentMap.set(
    '~/.claude/CLAUDE.md',
    '# Global Coding Standards\n\n- Write small, focused functions with explicit errors.\n- Prefer composition over inheritance.\n- Run unit tests and type checks before opening a PR.\n'
  );
  contentMap.set(
    '~/.claude/rules/testing-policy.md',
    '# Testing Policy\n\nRun targeted automated tests for every change.\n- Keep fixtures deterministic and isolated.\n'
  );
  contentMap.set(
    '~/.codex/AGENTS.md',
    '# Global Agent Instructions\n\n- Keep edits minimal and grounded in repository conventions.\n- Never commit credentials, tokens, or local paths.\n'
  );
  contentMap.set(
    '~/.gemini/config/rules/engineering-standards.md',
    storeFiles.get('rules/engineering-standards.md') ?? ''
  );
  contentMap.set(
    '~/code/acme-web/CLAUDE.md',
    '# Acme Web\n\nTypeScript + Svelte dashboard backed by a Rust API.\n\n## Commands\n- `npm run build`\n- `cargo test --workspace`\n'
  );
  contentMap.set(
    '~/code/acme-web/AGENTS.md',
    '# Acme Web\n\nTypeScript + Svelte dashboard backed by a Rust API.\n\n## Commands\n- `npm run build`\n- `cargo test --workspace`\n'
  );
  contentMap.set(
    '~/code/acme-web/GEMINI.md',
    '# Acme Web\n\nTypeScript + Svelte dashboard backed by a Rust API.\n'
  );
  contentMap.set(
    '~/code/acme-web/.claude/rules/frontend.md',
    '---\npaths:\n  - "web/**/*.ts"\n  - "web/**/*.svelte"\n---\n# Frontend Conventions\n\nUse semantic CSS tokens and keep every UI string localized.\n'
  );
  contentMap.set(
    '~/code/acme-web/.agents/rules/release.md',
    '# Release Hygiene\n\nConfirm green tests and zero personal paths before tagging a release.\n'
  );
  contentMap.set(
    '~/code/api-gateway/CLAUDE.md',
    '# API Gateway\n\nEdge routing, auth middleware, and rate limiting.\n'
  );
  contentMap.set(
    '~/code/api-gateway/AGENTS.md',
    '# API Gateway\n\nEdge routing, auth middleware, and rate limiting.\n'
  );
  contentMap.set(
    '~/code/api-gateway/GEMINI.md',
    '# API Gateway\n\nEdge routing, auth middleware, and rate limiting.\n'
  );
}

function escapeHtml(raw: string): string {
  return raw
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function renderSimpleMarkdown(md: string): string {
  const lines = md.replace(/\r\n/g, '\n').split('\n');
  const out: string[] = [];
  let inList = false;
  let inCode = false;
  for (const raw of lines) {
    if (raw.startsWith('```')) {
      if (inList) {
        out.push('</ul>');
        inList = false;
      }
      out.push(inCode ? '</code></pre>' : '<pre><code>');
      inCode = !inCode;
      continue;
    }
    if (inCode) {
      out.push(escapeHtml(raw));
      continue;
    }
    const line = raw.trim();
    if (!line) {
      if (inList) {
        out.push('</ul>');
        inList = false;
      }
      continue;
    }
    const fmt = (s: string) =>
      escapeHtml(s)
        .replace(/`([^`]+)`/g, '<code>$1</code>')
        .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    if (line.startsWith('### ')) {
      if (inList) {
        out.push('</ul>');
        inList = false;
      }
      out.push(`<h3>${fmt(line.slice(4))}</h3>`);
    } else if (line.startsWith('## ')) {
      if (inList) {
        out.push('</ul>');
        inList = false;
      }
      out.push(`<h2>${fmt(line.slice(3))}</h2>`);
    } else if (line.startsWith('# ')) {
      if (inList) {
        out.push('</ul>');
        inList = false;
      }
      out.push(`<h1>${fmt(line.slice(2))}</h1>`);
    } else if (line.startsWith('- ')) {
      if (!inList) {
        out.push('<ul>');
        inList = true;
      }
      out.push(`<li>${fmt(line.slice(2))}</li>`);
    } else {
      if (inList) {
        out.push('</ul>');
        inList = false;
      }
      out.push(`<p>${fmt(line)}</p>`);
    }
  }
  if (inList) out.push('</ul>');
  if (inCode) out.push('</code></pre>');
  return out.join('\n');
}

function makeEntry(
  overrides: Partial<ContextEntry> &
    Pick<ContextEntry, 'path' | 'kind' | 'scope' | 'origin' | 'load_mode' | 'sync_state' | 'bytes' | 'reason'>
): ContextEntry {
  const ov = sourceOverrides.get(overrides.path);
  return {
    loaded_bytes:
      overrides.load_mode === 'always_on' || overrides.load_mode === 'metadata_only' ? overrides.bytes : 0,
    est_tokens: Math.ceil(overrides.bytes / 4),
    publisher: ov?.publisher ?? overrides.publisher ?? 'local',
    publisher_name: ov?.name ?? overrides.publisher_name,
    ...overrides,
  };
}

function buildInspect(project: string): InspectReport {
  seedContent();
  const isGateway = project.includes('api-gateway');
  const projLabel = isGateway ? 'api-gateway' : 'acme-web';

  const claudeEntries: ContextEntry[] = [
    makeEntry({
      path: '~/.claude/CLAUDE.md',
      kind: 'rule',
      scope: 'global',
      origin: 'central_managed',
      load_mode: 'always_on',
      sync_state: 'verified',
      bytes: 174,
      reason: 'global instructions always loaded by Claude Code',
    }),
    makeEntry({
      path: '~/.claude/rules/testing-policy.md',
      kind: 'rule',
      scope: 'global',
      origin: 'central_managed',
      load_mode: 'always_on',
      sync_state: driftedRuleState,
      pullable: true,
      bytes: 108,
      reason:
        driftedRuleState === 'drifted'
          ? 'edited directly on disk; differs from central store'
          : 'matches central store (pulled back)',
    }),
    makeEntry({
      path: `${project}/CLAUDE.md`,
      kind: 'rule',
      scope: 'project',
      origin: 'repo_committed',
      load_mode: 'always_on',
      sync_state: 'unmanaged',
      bytes: isGateway ? 64 : 124,
      reason: 'project root CLAUDE.md loaded at session start',
    }),
    ...(!isGateway
      ? [
          makeEntry({
            path: `${project}/.claude/rules/frontend.md`,
            kind: 'rule',
            scope: 'project',
            origin: 'repo_committed',
            load_mode: 'conditional_glob',
            sync_state: 'unmanaged',
            bytes: 112,
            loaded_bytes: 0,
            est_tokens: 28,
            globs: ['web/**/*.ts', 'web/**/*.svelte'],
            reason: 'conditional rule loaded when editing matching files',
          }),
        ]
      : []),
    makeEntry({
      path: '~/.claude/skills/security-review/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'anthropic',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 148,
      reason: 'skill discovered via ~/.claude/skills; frontmatter only',
      skill: {
        name: 'security-review',
        description: 'Audit auth flows, input validation, headers, and dependency risks.',
      },
    }),
    makeEntry({
      path: '~/.claude/skills/typescript-style/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'third_party',
      publisher_name: 'acme/eng-skills',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 142,
      reason: 'skill discovered via ~/.claude/skills; frontmatter only',
      skill: {
        name: 'typescript-style',
        description: 'Enforce strict TypeScript conventions and exhaustive unions.',
      },
    }),
    makeEntry({
      path: '~/.claude/skills/rust-api/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'custom',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 118,
      reason: 'skill discovered via ~/.claude/skills; frontmatter only',
      skill: {
        name: 'rust-api',
        description: 'Build idiomatic Axum REST endpoints with typed errors.',
      },
    }),
  ];

  const codexEntries: ContextEntry[] = [
    makeEntry({
      path: '~/.codex/AGENTS.md',
      kind: 'rule',
      scope: 'global',
      origin: 'central_managed',
      load_mode: 'always_on',
      sync_state: 'verified',
      bytes: 156,
      reason: 'global Codex instructions file',
    }),
    makeEntry({
      path: `${project}/AGENTS.md`,
      kind: 'rule',
      scope: 'project',
      origin: 'repo_committed',
      load_mode: 'always_on',
      sync_state: 'unmanaged',
      bytes: isGateway ? 64 : 124,
      reason: 'project root AGENTS.md loaded across project chain',
    }),
    makeEntry({
      path: '~/.codex/skills/typescript-style/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'third_party',
      publisher_name: 'acme/eng-skills',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 142,
      reason: 'skill discovered via ~/.codex/skills; frontmatter only',
      skill: {
        name: 'typescript-style',
        description: 'Enforce strict TypeScript conventions and exhaustive unions.',
      },
    }),
    makeEntry({
      path: '~/.codex/skills/api-contracts/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'openai',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 132,
      reason: 'skill discovered via ~/.codex/skills; frontmatter only',
      skill: {
        name: 'api-contracts',
        description: 'Keep OpenAPI schemas and integration tests synchronized.',
      },
    }),
  ];

  const agyEntries: ContextEntry[] = [
    makeEntry({
      path: '~/.gemini/config/rules/engineering-standards.md',
      kind: 'rule',
      scope: 'global',
      origin: 'central_managed',
      load_mode: 'always_on',
      sync_state: 'verified',
      bytes: 344,
      reason: 'always-on rule from central store',
    }),
    makeEntry({
      path: `${project}/GEMINI.md`,
      kind: 'rule',
      scope: 'project',
      origin: 'repo_committed',
      load_mode: 'always_on',
      sync_state: 'unmanaged',
      bytes: isGateway ? 64 : 88,
      reason: 'project root GEMINI.md',
    }),
    ...(!isGateway
      ? [
          makeEntry({
            path: `${project}/.agents/rules/release.md`,
            kind: 'rule',
            scope: 'project',
            origin: 'repo_committed',
            load_mode: 'always_on',
            sync_state: 'unmanaged',
            bytes: 94,
            reason: 'project rule loaded from .agents/rules',
          }),
        ]
      : []),
    makeEntry({
      path: '~/.gemini/config/skills/security-review/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'anthropic',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 148,
      reason: 'skill discovered via ~/.gemini/config/skills; frontmatter only',
      skill: {
        name: 'security-review',
        description: 'Audit auth flows, input validation, headers, and dependency risks.',
      },
    }),
    makeEntry({
      path: '~/.gemini/config/skills/typescript-style/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'third_party',
      publisher_name: 'acme/eng-skills',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 142,
      reason: 'skill discovered via ~/.gemini/config/skills; frontmatter only',
      skill: {
        name: 'typescript-style',
        description: 'Enforce strict TypeScript conventions and exhaustive unions.',
      },
    }),
    makeEntry({
      path: '~/.gemini/config/skills/ui-accessibility/SKILL.md',
      kind: 'skill',
      scope: 'global',
      origin: 'unmanaged_surprise',
      publisher: 'google',
      load_mode: 'metadata_only',
      sync_state: 'unmanaged',
      bytes: 136,
      reason: 'skill discovered via ~/.gemini/config/skills; frontmatter only',
      skill: {
        name: 'ui-accessibility',
        description: 'Verify WCAG AA contrast, keyboard navigation, and ARIA roles.',
      },
    }),
  ];

  const summarize = (
    agent: AgentReport['agent'],
    display_name: string,
    home: string,
    entries: ContextEntry[],
    budget_bytes: number,
    budget_est_tokens: number
  ): AgentReport => ({
    agent,
    display_name,
    home,
    entry_count: entries.length,
    total_bytes: entries.reduce((sum, e) => sum + e.loaded_bytes, 0),
    total_est_tokens: entries.reduce((sum, e) => sum + e.est_tokens, 0),
    truncated_count: 0,
    budget_bytes,
    budget_est_tokens,
    entries,
    warnings: [],
  });

  return {
    schema_version: 1,
    project: { path: project, repo_root: project, repo_fingerprint: projLabel },
    agents: [
      summarize('claude', 'Claude Code', '~/.claude', claudeEntries, 40960, 15000),
      summarize('codex', 'OpenAI Codex', '~/.codex', codexEntries, 32768, 8192),
      summarize('antigravity', 'Gemini Antigravity', '~/.gemini/config', agyEntries, 24000, 20000),
    ],
  };
}

function buildCheck(): CheckReport {
  const findings: Finding[] = [];
  if (driftedRuleState === 'drifted') {
    findings.push({
      code: 'sync.drifted',
      severity: 'warning',
      agent: 'claude',
      path: '~/.claude/rules/testing-policy.md',
      line: null,
      message: 'Local copy differs from central store (1:1 rule — safe to Pull or Apply).',
    });
  }
  findings.push({
    code: 'parity.skill_missing',
    severity: 'warning',
    agent: 'codex',
    path: '~/.claude/skills/security-review/SKILL.md',
    line: null,
    message: 'Skill is loaded in Claude Code and Antigravity, but missing in OpenAI Codex.',
  });
  return {
    ok: true,
    summary: {
      errors: 0,
      warnings: findings.length,
    },
    findings,
  };
}

let backupsState: BackupsReport = {
  backups_dir: '~/.config/cissos/backups',
  total_backups: 1,
  total_files: 2,
  total_bytes: 512,
  backups: [
    {
      id: '20261221-043000-adopt',
      kind: 'adopt',
      created_ms: Date.now() - 3600 * 1000,
      file_count: 2,
      total_bytes: 512,
      files: [
        { relative_path: 'claude/CLAUDE.md', bytes: 280, is_symlink: false },
        { relative_path: 'codex/AGENTS.md', bytes: 232, is_symlink: false },
      ],
    },
  ],
};

export async function demoRequest<T>(url: string, init?: RequestInit): Promise<T> {
  seedContent();
  const parsed = new URL(url, 'https://demo.invalid');
  const method = (init?.method ?? 'GET').toUpperCase();
  const body = init?.body && typeof init.body === 'string' ? JSON.parse(init.body) : {};
  const project = parsed.searchParams.get('project') || body.project || DEMO_PROJECTS[0].path;

  if (parsed.pathname === '/api/projects') {
    return {
      projects: DEMO_PROJECTS,
      store_files: [...storeFiles.keys()].sort(),
      active_profile: activeProfile,
      profiles,
    } as T;
  }
  if (parsed.pathname === '/api/inspect') {
    return buildInspect(project) as T;
  }
  if (parsed.pathname === '/api/check') {
    return buildCheck() as T;
  }
  if (parsed.pathname === '/api/sync/status') {
    return syncStatus as T;
  }
  if (parsed.pathname === '/api/diff') {
    const target = parsed.searchParams.get('target') ?? '';
    const isDrifted = target.includes('testing-policy') && driftedRuleState === 'drifted';
    const diff: DiffReport = {
      target,
      agent: target.includes('.claude') ? 'claude' : target.includes('.codex') ? 'codex' : 'antigravity',
      kind: 'file_1to1',
      has_diff: isDrifted,
      unified: isDrifted
        ? [
            '--- central:rules/testing-policy.md',
            `+++ ${target}`,
            '@@ -1,3 +1,4 @@',
            ' # Testing Policy',
            ' ',
            ' Run targeted automated tests for every change.',
            '+- Keep fixtures deterministic and isolated.',
          ].join('\n')
        : '',
    };
    return diff as T;
  }
  if (parsed.pathname === '/api/file' && method === 'GET') {
    const p = parsed.searchParams.get('path') ?? '';
    return { path: p, content: storeFiles.get(p) ?? '' } as T;
  }
  if (parsed.pathname === '/api/file' && method === 'PUT') {
    storeFiles.set(body.path, body.content);
    return { path: body.path } as T;
  }
  if (parsed.pathname === '/api/preview-markdown') {
    return { html: renderSimpleMarkdown(String(body.markdown ?? '')) } as T;
  }
  if (parsed.pathname === '/api/pull') {
    driftedRuleState = 'verified';
    return { central_path: 'rules/testing-policy.md' } as T;
  }
  if (parsed.pathname === '/api/plan') {
    const plan: PlanReport = {
      profile: activeProfile,
      change_count: driftedRuleState === 'drifted' ? 1 : 0,
      has_blocked: false,
      items:
        driftedRuleState === 'drifted'
          ? [
              {
                agent: 'claude',
                target: '~/.claude/rules/testing-policy.md',
                action: 'update',
                source_ids: ['testing-policy'],
                reason: 'demo drift ready to sync',
                kind: 'file_1to1',
              },
            ]
          : [],
    };
    return plan as T;
  }
  if (parsed.pathname === '/api/apply') {
    driftedRuleState = 'verified';
    const rep: ApplyReport = {
      profile: activeProfile,
      written: ['~/.claude/rules/testing-policy.md'],
      pruned: [],
      unchanged: 2,
    };
    return rep as T;
  }
  if (parsed.pathname === '/api/context-file' && method === 'GET') {
    const p = parsed.searchParams.get('path') ?? '';
    const content = contentMap.get(p) ?? `# ${p.split('/').pop()}\n\nSample demo context file.\n`;
    const res: ContextFileResponse = {
      path: p,
      content,
      html: renderSimpleMarkdown(content),
      writable: false,
    };
    return res as T;
  }
  if (parsed.pathname === '/api/context-file' && method === 'PUT') {
    const content = String(body.content ?? '');
    contentMap.set(body.path, content);
    return { path: body.path, html: renderSimpleMarkdown(content) } as T;
  }
  if (parsed.pathname === '/api/context-file/history') {
    const snap: HistorySnapshot = {
      id: 'demo-snap-1',
      timestamp_ms: Date.now() - 86400 * 1000,
      bytes: 120,
      preview: 'Before demo edit',
    };
    return { snapshots: [snap] } as T;
  }
  if (parsed.pathname === '/api/context-file/snapshot') {
    const content = '# Snapshot\n\nPrevious version (read-only demo).\n';
    return { id: parsed.searchParams.get('id') ?? 'demo-snap-1', content, html: renderSimpleMarkdown(content) } as T;
  }
  if (parsed.pathname === '/api/context-file/restore') {
    const content = '# Restored\n\nRestored inside in-memory demo.\n';
    return { path: body.path, content, html: renderSimpleMarkdown(content) } as T;
  }
  if (parsed.pathname === '/api/context-entries/source') {
    if (body.publisher) {
      sourceOverrides.set(body.path, { publisher: body.publisher, name: body.name ?? null });
    } else {
      sourceOverrides.delete(body.path);
    }
    const rep: SetEntrySourceReport = {
      path: body.path,
      publisher: body.publisher ?? null,
      name: body.name ?? null,
      cleared: !body.publisher,
    };
    return rep as T;
  }
  if (parsed.pathname === '/api/context-entries/delete') {
    const rep: DeleteEntriesReport = {
      dry_run: Boolean(body.dry_run),
      deleted_count: 0,
      blocked_count: 0,
      skipped_count: 0,
      items: [],
      backup_dir: null,
    };
    return rep as T;
  }
  if (parsed.pathname === '/api/backups') {
    return backupsState as T;
  }
  if (parsed.pathname === '/api/backups/file') {
    const content = '# Backed-up rules\n\nDemo backup snapshot preview.\n';
    const res: BackupFileContent = {
      id: parsed.searchParams.get('id') ?? '',
      path: parsed.searchParams.get('path') ?? '',
      content,
      html: renderSimpleMarkdown(content),
    };
    return res as T;
  }
  if (parsed.pathname === '/api/backups/delete') {
    const deleted = backupsState.backups.length;
    backupsState = { ...backupsState, total_backups: 0, total_files: 0, total_bytes: 0, backups: [] };
    const rep: DeleteBackupsReport = {
      deleted_ids: body.ids ?? [],
      deleted_files: deleted,
      freed_bytes: 512,
      missing_ids: [],
      remaining_backups: 0,
      remaining_bytes: 0,
    };
    return rep as T;
  }
  if (parsed.pathname === '/api/profiles/create') {
    const name = String(body.name ?? '').trim();
    if (name && !profiles.includes(name)) profiles = [...profiles, name];
    activeProfile = name || activeProfile;
    return { profiles, active_profile: activeProfile } as T;
  }
  if (parsed.pathname === '/api/adopt') {
    return { items: [], applied: Boolean(body.apply), adopted_count: 0 } as T;
  }
  if (parsed.pathname === '/api/sync/remote') {
    syncStatus = { ...syncStatus, is_repo: true, has_remote: true, label: 'synced' };
    return syncStatus as T;
  }
  if (parsed.pathname === '/api/sync') {
    return { committed: false, pushed: false, message: 'Demo mode — Git sync runs locally only.' } as T;
  }

  return {} as T;
}
