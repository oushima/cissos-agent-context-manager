import { localeState } from './i18n.svelte';
import type { Finding } from './types';

/** Copy text reliably across both HTTPS/localhost and plain HTTP LAN URLs. */
export async function copyPromptText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fall through to legacy textarea copy for plain HTTP LAN access.
  }
  try {
    const area = document.createElement('textarea');
    area.value = text;
    area.setAttribute('readonly', 'true');
    area.style.position = 'fixed';
    area.style.top = '-9999px';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.focus();
    area.select();
    const ok = document.execCommand('copy');
    area.remove();
    return ok;
  } catch {
    return false;
  }
}

export function buildFindingPrompt(f: Finding, projectPath: string): string {
  const loc = localeState.resolved;
  const proj = projectPath || '<project_path>';
  const agentPart = f.agent ? ` (${f.agent})` : '';
  const pathPart = f.path ? ` ${f.path}${f.line ? `:${f.line}` : ''}` : '';

  if (loc === 'nl') {
    return [
      `Los deze Cissos-melding op voor project ${proj} met de Cissos MCP-tools:`,
      `- Melding: ${f.code}${agentPart} — ${f.message}`,
      f.path ? `- Bestand:${pathPart}` : null,
      '',
      `Gebruik eerst check_context${f.path ? ' en read_context_file' : ''} om de oorzaak te controleren.`,
      `Stel daarna een veilig plan voor met adopt_rules (dry-run) en plan_changes. Pas pas iets aan met apply_changes nadat ik akkoord geef.`,
    ]
      .filter((line) => line !== null)
      .join('\n');
  }
  if (loc === 'ja') {
    return [
      `Cissos MCPツールを使って、プロジェクト ${proj} の次の確認項目を修正してください:`,
      `- 項目: ${f.code}${agentPart} — ${f.message}`,
      f.path ? `- ファイル:${pathPart}` : null,
      '',
      `まず check_context${f.path ? ' と read_context_file' : ''} で原因を確認し、adopt_rules（ドライラン）と plan_changes で変更案を提示してください。apply_changes の実行前に私の確認を取ってください。`,
    ]
      .filter((line) => line !== null)
      .join('\n');
  }
  return [
    `Fix this Cissos finding for project ${proj} using the Cissos MCP tools:`,
    `- Finding: ${f.code}${agentPart} — ${f.message}`,
    f.path ? `- File:${pathPart}` : null,
    '',
    `Start with check_context${f.path ? ' and read_context_file' : ''} to confirm the root cause.`,
    `Preview the safest fix with adopt_rules (apply: false) and plan_changes, and ask for my approval before running apply_changes.`,
  ]
    .filter((line) => line !== null)
    .join('\n');
}

export function buildAllFindingsPrompt(findings: Finding[], projectPath: string): string {
  const loc = localeState.resolved;
  const proj = projectPath || '<project_path>';
  const summary = findings
    .slice(0, 12)
    .map((f) => `- [${f.severity}] ${f.code}${f.agent ? ` (${f.agent})` : ''}${f.path ? ` ${f.path}` : ''}`)
    .join('\n');
  const more = findings.length > 12 ? `\n... (+${findings.length - 12} more)` : '';

  if (loc === 'nl') {
    return [
      `Los alle ${findings.length} Cissos-meldingen op voor project ${proj} via de Cissos MCP-tools:`,
      summary + more,
      '',
      `Controleer eerst met check_context, bekijk voorgestelde importacties via adopt_rules (apply: false) en toon het plan via plan_changes. Vraag toestemming voordat je apply_changes draait.`,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `Cissos MCPツールを使って、プロジェクト ${proj} の ${findings.length} 件の確認項目をまとめて解消してください:`,
      summary + more,
      '',
      `まず check_context で確認し、adopt_rules（apply: false）と plan_changes で変更案を提示してください。apply_changes の実行前に必ず確認を取ってください。`,
    ].join('\n');
  }
  return [
    `Resolve all ${findings.length} Cissos findings for project ${proj} using the Cissos MCP tools:`,
    summary + more,
    '',
    `Start with check_context, preview imports with adopt_rules (apply: false), and show the diff/plan with plan_changes. Ask before running apply_changes.`,
  ].join('\n');
}

export function buildDriftPrompt(opts: {
  name: string;
  scope: string;
  agentLabel: string;
  path: string;
  syncState: string;
  projectPath: string;
}): string {
  const loc = localeState.resolved;
  const proj = opts.projectPath || '<project_path>';

  if (loc === 'nl') {
    return [
      `Controleer en synchroniseer ${opts.name} (${opts.scope}, ${opts.agentLabel}, status: ${opts.syncState}) voor project ${proj} via de Cissos MCP-tools.`,
      `- Bestand: ${opts.path}`,
      '',
      `Gebruik diff_entry en read_context_file om de verschillen te bekijken. Geef eerst een kort advies (pull_entry vs plan_changes) en wacht op mijn akkoord voordat je apply_changes uitvoert.`,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `Cissos MCPツールで、プロジェクト ${proj} の ${opts.name}（${opts.scope} / ${opts.agentLabel} / 状態: ${opts.syncState}）を確認して揃えてください。`,
      `- ファイル: ${opts.path}`,
      '',
      `まず diff_entry と read_context_file で差分を確認し、pull_entry か plan_changes のどちらが適切か提案したうえで、apply_changes 実行前に確認してください。`,
    ].join('\n');
  }
  return [
    `Inspect and reconcile ${opts.name} (${opts.scope}, ${opts.agentLabel}, state: ${opts.syncState}) for project ${proj} using the Cissos MCP tools.`,
    `- File: ${opts.path}`,
    '',
    `Use diff_entry and read_context_file to review the exact differences, recommend pull_entry vs plan_changes, and ask before running apply_changes.`,
  ].join('\n');
}

export function buildBudgetPrompt(opts: {
  agentId: string;
  agentDisplay: string;
  usedLabel: string;
  limitLabel: string;
  overLabel: string;
  projectPath: string;
}): string {
  const loc = localeState.resolved;
  const proj = opts.projectPath || '<project_path>';

  if (loc === 'nl') {
    return [
      `${opts.agentDisplay} (${opts.agentId}) zit boven de limiet voor project ${proj}: ${opts.usedLabel} / ${opts.limitLabel} (${opts.overLabel}).`,
      '',
      `Gebruik de Cissos MCP-tools (inspect_context en explain_entry voor agent "${opts.agentId}") om te zien welke altijd-geladen regels het meest ruimte innemen. Stel concrete inkortingen of splitsingen voor via read_context_file en bewerk bestanden pas met write_context_file nadat ik akkoord geef.`,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `プロジェクト ${proj} で ${opts.agentDisplay}（${opts.agentId}）が上限を超えています: ${opts.usedLabel} / ${opts.limitLabel}（${opts.overLabel}）。`,
      '',
      `Cissos MCPツール（inspect_context と explain_entry、agent: "${opts.agentId}"）を使ってサイズが大きい常時読み込みルールを特定し、read_context_file で確認した上で短縮案を提案してください。write_context_file での編集前に私の確認を取ってください。`,
    ].join('\n');
  }
  return [
    `${opts.agentDisplay} (${opts.agentId}) is over budget for project ${proj}: ${opts.usedLabel} / ${opts.limitLabel} (${opts.overLabel}).`,
    '',
    `Use the Cissos MCP tools (inspect_context and explain_entry for agent "${opts.agentId}") to find the largest always-on rules. Inspect them with read_context_file and propose concrete trims or splits before modifying anything with write_context_file.`,
  ].join('\n');
}

export function buildEntryPrompt(opts: {
  agentId: string;
  agentDisplay: string;
  path: string;
  loadMode: string;
  syncState: string;
  bytesLabel: string;
  projectPath: string;
}): string {
  const loc = localeState.resolved;
  const proj = opts.projectPath || '<project_path>';

  if (loc === 'nl') {
    return [
      `Bekijk dit contextbestand voor ${opts.agentDisplay} (${opts.agentId}) in project ${proj} met de Cissos MCP-tools:`,
      `- Bestand: ${opts.path}`,
      `- Status: ${opts.loadMode} · ${opts.syncState} · ${opts.bytesLabel}`,
      '',
      `Gebruik explain_entry en read_context_file om te controleren of het korter, duidelijker of beter gesynchroniseerd kan. Stel wijzigingen eerst voor voordat je write_context_file of apply_changes uitvoert.`,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `Cissos MCPツールで、プロジェクト ${proj} の ${opts.agentDisplay}（${opts.agentId}）向けコンテキストファイルを確認してください:`,
      `- ファイル: ${opts.path}`,
      `- 状態: ${opts.loadMode} · ${opts.syncState} · ${opts.bytesLabel}`,
      '',
      `explain_entry と read_context_file で内容と読み込み理由を確認し、整理・短縮・同期の改善案があれば write_context_file や apply_changes を実行する前に提案してください。`,
    ].join('\n');
  }
  return [
    `Review this context file for ${opts.agentDisplay} (${opts.agentId}) in project ${proj} using the Cissos MCP tools:`,
    `- File: ${opts.path}`,
    `- State: ${opts.loadMode} · ${opts.syncState} · ${opts.bytesLabel}`,
    '',
    `Use explain_entry and read_context_file to inspect how it loads and suggest concise improvements or sync fixes before running write_context_file or apply_changes.`,
  ].join('\n');
}
