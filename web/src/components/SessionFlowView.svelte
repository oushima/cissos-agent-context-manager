<script lang="ts">
  import { animate } from 'motion';
  import { onMount } from 'svelte';
  import type { AgentReport, ContextEntry, InspectReport } from '../lib/types';
  import { agentColor, fileName, formatBytes, formatTokens, prefersReducedMotion, shortPath } from '../lib/api';

  interface Props {
    report: InspectReport | null;
    agentFilter: string;
    search: string;
    onInspectEntry?: (entry: ContextEntry, agent: AgentReport) => void;
  }

  let { report, agentFilter, search, onInspectEntry }: Props = $props();
  let selectedKey = $state<string | null>(null);
  let drawerEl = $state<HTMLElement | null>(null);

  const visibleAgents = $derived.by(() => {
    if (!report) return [];
    const filtered =
      agentFilter === 'all'
        ? report.agents
        : report.agents.filter((a) => a.agent === agentFilter);
    return filtered;
  });

  const lanes = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return visibleAgents.map((agent) => {
      const entries = agent.entries.filter((e) => {
        if (!q) return true;
        return (
          e.path.toLowerCase().includes(q) ||
          e.load_mode.toLowerCase().includes(q) ||
          e.origin.toLowerCase().includes(q) ||
          e.sync_state.toLowerCase().includes(q)
        );
      });
      const shown = entries.slice(0, 12);
      const midY = (shown.length * 46 + 24) / 2;
      return { agent, entries, shown, midY };
    });
  });

  const selected = $derived.by(() => {
    if (!selectedKey || !report) return null;
    for (const agent of report.agents) {
      for (const entry of agent.entries) {
        if (`${agent.agent}:${entry.path}` === selectedKey) {
          return { agent, entry };
        }
      }
    }
    return null;
  });

  function badgeClass(mode: ContextEntry['load_mode']): string {
    if (mode === 'always_on') return 'pill-ok';
    if (mode === 'truncated' || mode === 'demoted_to_pointer') return 'pill-err';
    if (mode === 'shadowed') return 'pill-neutral';
    if (mode === 'metadata_only') return 'pill-accent';
    return 'pill-warn';
  }

  function syncClass(state: ContextEntry['sync_state']): string {
    if (state === 'verified') return 'pill-ok';
    if (state === 'drifted' || state === 'missing') return 'pill-err';
    if (state === 'cloud_placeholder') return 'pill-warn';
    return 'pill-neutral';
  }

  function pct(used: number, budget?: number): number {
    if (!budget || budget <= 0) return 0;
    return Math.min(100, Math.round((used / budget) * 100));
  }

  function selectNode(agent: AgentReport, entry: ContextEntry) {
    selectedKey = `${agent.agent}:${entry.path}`;
    onInspectEntry?.(entry, agent);
    if (drawerEl && !prefersReducedMotion()) {
      animate(
        drawerEl,
        { opacity: [0.6, 1], transform: ['translateY(6px)', 'translateY(0px)'] },
        { type: 'spring', visualDuration: 0.22, bounce: 0 }
      );
    }
  }

  onMount(() => {
    if (drawerEl && !prefersReducedMotion()) {
      animate(drawerEl, { opacity: [0, 1] }, { duration: 0.2 });
    }
  });
</script>

{#if !report}
  <div class="surface p-8 text-center text-[var(--text-secondary)]">
    Loading live context resolution...
  </div>
{:else}
  <div class="grid gap-4 lg:grid-cols-[1fr_320px]">
    <div class="space-y-4 min-w-0">
      {#each lanes as lane (lane.agent.agent)}
        {@const a = lane.agent}
        {@const bPct = pct(a.total_bytes, a.budget_bytes)}
        {@const tPct = pct(a.total_est_tokens, a.budget_est_tokens)}
        <section class="surface overflow-hidden">
          <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 border-b border-[var(--border)] bg-[var(--bg-subtle)]">
            <div class="flex items-center gap-2.5 min-w-0">
              <span
                class="w-2.5 h-2.5 rounded-sm shrink-0"
                style="background: {agentColor(a.agent)}"
              ></span>
              <h2 class="text-[14px] font-semibold truncate">{a.display_name}</h2>
              <span class="pill pill-neutral mono">{a.entry_count} entries</span>
              {#if a.truncated_count > 0}
                <span class="pill pill-err">{a.truncated_count} truncated</span>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-3 text-[12px] text-[var(--text-secondary)] mono">
              <span>{formatBytes(a.total_bytes)} loaded</span>
              <span>·</span>
              <span>{formatTokens(a.total_est_tokens)}</span>
              {#if a.budget_bytes}
                <div class="flex items-center gap-1.5">
                  <div class="w-20 h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                    <div
                      class="h-full transition-[width] duration-200"
                      style="width: {bPct}%; background: {bPct >= 90 ? 'var(--err)' : agentColor(a.agent)}"
                    ></div>
                  </div>
                  <span>{formatBytes(a.budget_bytes)}</span>
                </div>
              {:else if a.budget_est_tokens}
                <div class="flex items-center gap-1.5">
                  <div class="w-20 h-1.5 rounded-full bg-[var(--border)] overflow-hidden">
                    <div
                      class="h-full transition-[width] duration-200"
                      style="width: {tPct}%; background: {tPct >= 90 ? 'var(--err)' : agentColor(a.agent)}"
                    ></div>
                  </div>
                  <span>{formatTokens(a.budget_est_tokens)}</span>
                </div>
              {/if}
            </div>
          </div>

          {#if lane.entries.length === 0}
            <div class="px-4 py-6 text-[13px] text-[var(--text-muted)]">
              No matching context entries discovered for this agent.
            </div>
          {:else}
            <div class="p-4 overflow-x-auto">
              <!-- Crisp flat left-to-right vector pipeline -->
              <svg
                class="block w-full min-w-[680px]"
                viewBox="0 0 760 {Math.max(88, lane.shown.length * 46 + 24)}"
                role="img"
                aria-label="{a.display_name} context loading pipeline"
              >
                <!-- Target agent box on the right -->
                <rect
                  x="600"
                  y={lane.midY - 26}
                  width="148"
                  height="52"
                  rx="8"
                  fill="var(--bg-subtle)"
                  stroke={agentColor(a.agent)}
                  stroke-width="1.5"
                />
                <text
                  x="674"
                  y={lane.midY - 4}
                  text-anchor="middle"
                  fill="var(--text-primary)"
                  font-size="12"
                  font-weight="600"
                >{a.display_name}</text>
                <text
                  x="674"
                  y={lane.midY + 13}
                  text-anchor="middle"
                  fill="var(--text-muted)"
                  font-size="10"
                  font-family="var(--mono)"
                >{formatTokens(a.total_est_tokens)}</text>

                {#each lane.shown as entry, i (`${a.agent}:${entry.path}`)}
                  {@const y = 12 + i * 46}
                  {@const cy = y + 19}
                  {@const isSelected = selectedKey === `${a.agent}:${entry.path}`}
                  {@const muted = entry.load_mode === 'shadowed' || entry.load_mode === 'demoted_to_pointer'}
                  {@const strokeCol = isSelected ? 'var(--accent)' : muted ? 'var(--border)' : agentColor(a.agent)}
                  <!-- Scope column node -->
                  <rect
                    x="8"
                    y={y + 6}
                    width="96"
                    height="26"
                    rx="5"
                    fill="var(--bg-subtle)"
                    stroke="var(--border)"
                    stroke-width="1"
                  />
                  <text
                    x="56"
                    y={y + 23}
                    text-anchor="middle"
                    fill="var(--text-secondary)"
                    font-size="10"
                    font-family="var(--mono)"
                  >{entry.scope}</text>

                  <!-- Connector: Scope -> Entry -->
                  <path
                    d="M 104 {cy} L 146 {cy}"
                    stroke="var(--border-strong)"
                    stroke-width="1.2"
                    fill="none"
                  />

                  <!-- Connector: Entry -> Agent -->
                  <path
                    d="M 520 {cy} C 556 {cy}, 564 {lane.midY}, 600 {lane.midY}"
                    stroke={strokeCol}
                    stroke-width={isSelected ? '2' : '1.2'}
                    stroke-dasharray={muted ? '4 3' : undefined}
                    fill="none"
                  />

                  <!-- Entry node -->
                  <g
                    class="cursor-pointer"
                    role="button"
                    tabindex="0"
                    onclick={() => selectNode(a, entry)}
                    onkeydown={(ev) => {
                      if (ev.key === 'Enter' || ev.key === ' ') {
                        ev.preventDefault();
                        selectNode(a, entry);
                      }
                    }}
                  >
                    <rect
                      x="146"
                      y={y}
                      width="374"
                      height="38"
                      rx="6"
                      fill={isSelected ? 'var(--accent-soft)' : 'var(--bg-surface)'}
                      stroke={isSelected ? 'var(--accent)' : 'var(--border-strong)'}
                      stroke-width={isSelected ? '1.5' : '1'}
                    />
                    <text
                      x="158"
                      y={y + 16}
                      fill="var(--text-primary)"
                      font-size="12"
                      font-weight="600"
                      font-family="var(--mono)"
                    >{fileName(entry.path)}</text>
                    <text
                      x="158"
                      y={y + 30}
                      fill="var(--text-muted)"
                      font-size="10"
                      font-family="var(--mono)"
                    >{entry.load_mode} · {entry.sync_state} · {formatBytes(entry.loaded_bytes)}</text>
                    <text
                      x="508"
                      y={y + 23}
                      text-anchor="end"
                      fill="var(--text-secondary)"
                      font-size="10"
                      font-family="var(--mono)"
                    >{formatTokens(entry.est_tokens)}</text>
                  </g>
                {/each}
              </svg>
              {#if lane.entries.length > 12}
                <p class="mt-2 text-[12px] text-[var(--text-muted)]">
                  Showing first 12 of {lane.entries.length} entries in flow diagram. Switch to Parity Matrix for the full list.
                </p>
              {/if}
            </div>
          {/if}

          {#if a.warnings.length > 0}
            <div class="px-4 py-2.5 border-t border-[var(--border)] bg-[var(--warn-soft)] text-[12px] text-[var(--warn)] space-y-1">
              {#each a.warnings as w}
                <div class="mono">{w}</div>
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>

    <!-- Inspector drawer -->
    <aside class="surface p-4 h-fit lg:sticky lg:top-[72px]" bind:this={drawerEl}>
      <h3 class="text-[12px] font-semibold uppercase tracking-wide text-[var(--text-muted)] mb-3">
        Entry Inspector
      </h3>
      {#if selected}
        <div class="space-y-3">
          <div>
            <div class="text-[14px] font-semibold mono break-all">{fileName(selected.entry.path)}</div>
            <div class="text-[12px] text-[var(--text-muted)] mono break-all mt-0.5">{shortPath(selected.entry.path)}</div>
          </div>
          <div class="flex flex-wrap gap-1.5">
            <span class="pill {badgeClass(selected.entry.load_mode)}">{selected.entry.load_mode}</span>
            <span class="pill {syncClass(selected.entry.sync_state)}">{selected.entry.sync_state}</span>
            <span class="pill pill-neutral">{selected.entry.origin}</span>
          </div>
          <dl class="grid grid-cols-2 gap-2 pt-2 border-t border-[var(--border)] text-[12px]">
            <div>
              <dt class="text-[var(--text-muted)]">Agent</dt>
              <dd class="font-medium mt-0.5">{selected.agent.display_name}</dd>
            </div>
            <div>
              <dt class="text-[var(--text-muted)]">Scope</dt>
              <dd class="mono mt-0.5">{selected.entry.scope}</dd>
            </div>
            <div>
              <dt class="text-[var(--text-muted)]">On Disk</dt>
              <dd class="mono mt-0.5">{formatBytes(selected.entry.bytes)}</dd>
            </div>
            <div>
              <dt class="text-[var(--text-muted)]">Loaded</dt>
              <dd class="mono mt-0.5">{formatBytes(selected.entry.loaded_bytes)}</dd>
            </div>
            <div>
              <dt class="text-[var(--text-muted)]">Estimate</dt>
              <dd class="mono mt-0.5">{formatTokens(selected.entry.est_tokens)}</dd>
            </div>
            <div>
              <dt class="text-[var(--text-muted)]">Kind</dt>
              <dd class="mono mt-0.5">{selected.entry.kind}</dd>
            </div>
          </dl>
          <div class="pt-2 border-t border-[var(--border)]">
            <div class="text-[11px] uppercase tracking-wide text-[var(--text-muted)] mb-1">Reason</div>
            <p class="text-[12px] text-[var(--text-secondary)] m-0">{selected.entry.reason}</p>
          </div>
          {#if selected.entry.globs && selected.entry.globs.length > 0}
            <div class="pt-2 border-t border-[var(--border)]">
              <div class="text-[11px] uppercase tracking-wide text-[var(--text-muted)] mb-1">Globs</div>
              <div class="flex flex-wrap gap-1">
                {#each selected.entry.globs as g}
                  <span class="pill pill-neutral mono">{g}</span>
                {/each}
              </div>
            </div>
          {/if}
          {#if selected.entry.symlink_target}
            <div class="pt-2 border-t border-[var(--border)]">
              <div class="text-[11px] uppercase tracking-wide text-[var(--text-muted)] mb-1">Symlink Target</div>
              <div class="text-[11px] mono break-all text-[var(--text-secondary)]">{selected.entry.symlink_target}</div>
            </div>
          {/if}
        </div>
      {:else}
        <p class="text-[13px] text-[var(--text-muted)] m-0">
          Select any node in the flow pipeline to inspect its origin, load mode, sync state, and byte/token accounting.
        </p>
      {/if}
    </aside>
  </div>
{/if}
