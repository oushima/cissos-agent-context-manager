<script lang="ts">
  import { AlertCircle, CheckCircle2, FilePenLine, GitCompareArrows, Sparkles } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import AgentIcon from './AgentIcon.svelte';
  import BrandIcon from './BrandIcon.svelte';
  import CopyPromptButton from './CopyPromptButton.svelte';
  import { buildAllFindingsPrompt, buildFindingPrompt } from '../lib/agentPrompts';
  import { fileName } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import type { CheckReport, Finding } from '../lib/types';

  interface Props {
    open: boolean;
    check: CheckReport | null;
    projectPath: string;
    onClose: () => void;
    onOpenFile: (path: string, title?: string) => void;
    onOpenParity: () => void;
    onAutoFix: () => void;
  }

  let { open, check, projectPath, onClose, onOpenFile, onOpenParity, onAutoFix }: Props = $props();

  const AGENT_NAMES: Record<string, string> = {
    claude: 'Claude Code',
    codex: 'OpenAI Codex',
    antigravity: 'Gemini Antigravity',
  };

  function agentDisplay(id: string | null): string {
    if (!id) return '';
    return AGENT_NAMES[id] ?? id;
  }

  function explainFinding(f: Finding): string {
    if (f.code === 'parity.global_rule_missing' && f.agent) {
      return t('findings.missingRuleExplain', { agent: agentDisplay(f.agent) });
    }
    return f.message;
  }
</script>

<ActionSheet
  {open}
  title={t('findings.title')}
  subtitle={t('findings.subtitle')}
  maxWidthClass="md:max-w-[44rem]"
  {onClose}
>
  {#if !check || check.findings.length === 0}
    <div class="surface-soft p-8 flex flex-col items-center justify-center text-center gap-3">
      <div class="w-12 h-12 rounded-full flex items-center justify-center bg-[var(--ok-soft)] text-[var(--ok)]">
        <CheckCircle2 size={24} strokeWidth={1.9} />
      </div>
      <div class="space-y-1 max-w-sm">
        <div class="text-[17px] font-bold">{t('findings.allClearTitle')}</div>
        <p class="text-[14.5px] text-[var(--text-secondary)] m-0 leading-relaxed">
          {t('findings.allClearBody')}
        </p>
      </div>
    </div>
  {:else}
    <div class="surface-soft p-4 space-y-2.5">
      <div class="flex flex-col sm:flex-row sm:flex-wrap sm:items-center sm:justify-between gap-2">
        <span class="pill pill-neutral !px-2.5 w-fit">
          <BrandIcon sizeClass="w-4 h-4" radiusClass="rounded-[4.5px]" px={16} border={false} />
          {t('findings.autoFixBadge')}
        </span>
        <div class="w-full sm:w-auto">
          <CopyPromptButton
            prompt={buildAllFindingsPrompt(check.findings, projectPath)}
            label={t('prompt.askAll')}
            size="sm"
            mobileGrid={true}
          />
        </div>
      </div>
      <p class="text-[15px] font-medium text-[var(--text-primary)] leading-snug m-0">
        {t('findings.canFixHint')}
      </p>
    </div>

    <div class="space-y-2.5">
      {#each check.findings as f, idx (`${f.code}:${f.agent ?? ''}:${f.path ?? ''}:${idx}`)}
        <div class="surface-soft p-4 space-y-2.5">
          <div class="flex flex-col sm:flex-row sm:flex-wrap sm:items-center sm:justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2 min-w-0">
              <span
                class="pill !px-2.5 {f.severity === 'error' ? 'pill-err' : 'pill-warn'}"
                title={f.code}
              >
                <AlertCircle size={15} strokeWidth={2} class="shrink-0" />
                {f.severity === 'error' ? t('findings.severityError') : t('findings.severityWarning')}
              </span>
              {#if f.agent}
                <span class="pill pill-neutral !px-2.5">
                  <AgentIcon agent={f.agent} size={15} />
                  {agentDisplay(f.agent)}
                </span>
              {/if}
            </div>
            <div class="flex flex-col sm:flex-row sm:items-center gap-1.5 w-full sm:w-auto sm:shrink-0">
              <CopyPromptButton prompt={buildFindingPrompt(f, projectPath)} size="sm" mobileGrid={true} />
              {#if f.path}
                <button
                  type="button"
                  class="btn btn-sm w-full sm:w-auto justify-center !min-w-0 !px-3.5 shrink-0"
                  onclick={() => {
                    if (!f.path) return;
                    const target = f.path;
                    onClose();
                    onOpenFile(target, fileName(target));
                  }}
                >
                  <FilePenLine size={16} strokeWidth={1.9} />
                  {t('findings.openFile')}
                </button>
              {/if}
            </div>
          </div>

          <div class="text-[15px] font-medium text-[var(--text-primary)] leading-snug">
            {explainFinding(f)}
          </div>

          {#if f.path}
            <div class="mono text-[13px] text-[var(--text-muted)] break-all" title={f.path}>
              {fileName(f.path)}{f.line ? `:${f.line}` : ''}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#snippet footer()}
    <button
      type="button"
      class="btn"
      onclick={() => {
        onClose();
        onOpenParity();
      }}
    >
      <GitCompareArrows size={17} strokeWidth={1.9} />
      {t('findings.openParity')}
    </button>
    {#if check && check.findings.length > 0}
      <button
        type="button"
        class="btn btn-primary"
        onclick={() => {
          onClose();
          onAutoFix();
        }}
      >
        <Sparkles size={17} strokeWidth={1.9} />
        {t('findings.fixAction')}
      </button>
    {/if}
  {/snippet}
</ActionSheet>
