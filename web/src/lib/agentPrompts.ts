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
      `Los deze Cissos-melding volledig op van A tot Z voor project ${proj} met de Cissos MCP-tools:`,
      `- Melding: ${f.code}${agentPart} — ${f.message}`,
      f.path ? `- Bestand:${pathPart}` : null,
      '',
      `Volg direct Cissos' standaardaanpak (bied geen opties aan en stop niet halverwege om toestemming te vragen):`,
      `- Zet gedeelde, niet-privé globale regels in de centrale opslag (store/rules/) zodat alle agents verified gelijk lopen en maak eerst een lokale back-up van losse kopieën/symlinks.`,
      `- Houd geheimen, tokens en strikt lokale/privébestanden buiten de gedeelde opslag en sluit ze gericht uit via [parity].ignore_rule_ids.`,
      `- Schakel parity-controles nooit globaal uit (require_same_global_rules blijft true).`,
      `- Is een doelbestand een symlink? Verwijder/vervang die symlink dan na een back-up in plaats van --allow-symlink te forceren, zodat het originele doelbestand (bijv. in iCloud) nooit wordt overschreven.`,
      '',
      `Voer check_context${f.path ? ', read_context_file' : ''}, adopt_rules (apply: false), plan_changes en daarna direct apply_changes uit, ruim eventuele vervangen losse kopieën op en controleer met check_context tot het aantal fouten 0 is. Stop alleen bij een echt geheim, conflict of risico op dataverlies.`,
    ]
      .filter((line) => line !== null)
      .join('\n');
  }
  if (loc === 'ja') {
    return [
      `Cissos MCPツールを使って、プロジェクト ${proj} の次の確認項目を最後まで自動で修正してください:`,
      `- 項目: ${f.code}${agentPart} — ${f.message}`,
      f.path ? `- ファイル:${pathPart}` : null,
      '',
      `Cissosの標準構成にそのまま従ってください（選択肢の提示や途中の確認待ちはしないでください）:`,
      `- 共有する非公開以外のグローバルルールはローカルバックアップを取ったうえで共有ストア（store/rules/）にまとめ、全エージェントを verified 状態で揃える。`,
      `- シークレット・トークン・ローカル専用のプライベートファイルは共有ストアに入れず、[parity].ignore_rule_ids で個別に除外する。`,
      `- 整合性チェック自体は無効化しない（require_same_global_rules は true のままにする）。`,
      `- 対象ファイルがシンボリックリンクの場合は --allow-symlink で上書きせず、バックアップ後にリンク自体を解除して通常ファイルとして書き出させ、リンク先（iCloud等）を保護する。`,
      '',
      `check_context${f.path ? '・read_context_file' : ''}・adopt_rules（apply: false）・plan_changes を経てそのまま apply_changes を実行し、置き換え済みの未管理コピーを整理したあと、check_context でエラー 0 件になるまで確認してください（シークレット検出・競合・データ損失リスクがある場合のみ停止）。`,
    ]
      .filter((line) => line !== null)
      .join('\n');
  }
  return [
    `Fix this Cissos finding completely end-to-end for project ${proj} using the Cissos MCP tools:`,
    `- Finding: ${f.code}${agentPart} — ${f.message}`,
    f.path ? `- File:${pathPart}` : null,
    '',
    `Follow Cissos's intended central-store architecture directly — do not offer options and do not pause to ask for permission:`,
    `- Put shared, non-private global rules in the central store (store/rules/) after backing up existing files locally, so every agent renders verified parity without symlinks or unmanaged copies.`,
    `- Keep secrets, tokens, and strictly private/local-only files out of the central store and exclude only those via [parity].ignore_rule_ids in manifest.toml.`,
    `- Never disable parity checks globally (keep require_same_global_rules = true).`,
    `- If any target is a symlink, back up and unlink the symlink first instead of forcing --allow-symlink, so the symlink target (e.g. an iCloud file) is never overwritten.`,
    '',
    `Run check_context${f.path ? ', read_context_file' : ''}, adopt_rules (apply: false), plan_changes, and then apply_changes directly. Back up and remove any superseded unmanaged copies, then re-run check_context until it reports 0 errors. Only stop if you hit an actual secret, unresolvable conflict, or risk of data loss.`,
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
      `Los alle ${findings.length} Cissos-meldingen volledig op van A tot Z voor project ${proj} via de Cissos MCP-tools:`,
      summary + more,
      '',
      `Volg direct Cissos' standaardaanpak (bied geen keuzemenu aan en stop niet halverwege om toestemming te vragen):`,
      `- Zet gedeelde, niet-privé globale regels in de centrale opslag (store/rules/) na een lokale back-up, zodat alle agents verified gelijk lopen zonder symlinks of losse kopieën.`,
      `- Houd geheimen, tokens en strikt lokale/privébestanden buiten de gedeelde opslag en sluit ze gericht uit via [parity].ignore_rule_ids in manifest.toml.`,
      `- Schakel parity-controles nooit globaal uit (require_same_global_rules blijft true).`,
      `- Is een doelbestand een symlink? Maak eerst een back-up en verwijder de symlink in plaats van --allow-symlink te forceren, zodat het originele doelbestand (bijv. in iCloud) nooit wordt overschreven.`,
      '',
      `Voer check_context, read_context_file, adopt_rules (apply: false), plan_changes en daarna direct apply_changes uit. Verwijder (na back-up) eventuele vervangen onbeheerde kopieën en draai check_context opnieuw tot het aantal fouten 0 is. Stop alleen bij een echt geheim, conflict of risico op dataverlies.`,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `Cissos MCPツールを使って、プロジェクト ${proj} の ${findings.length} 件の確認項目を最後まで自動で解消してください:`,
      summary + more,
      '',
      `Cissosの標準構成にそのまま従ってください（選択肢の提示や途中の確認待ちはしないでください）:`,
      `- 共有する非公開以外のグローバルルールはローカルバックアップを取ったうえで共有ストア（store/rules/）にまとめ、シンボリックリンクや未管理コピーを置き換えて全エージェントを verified 状態で揃える。`,
      `- シークレット・トークン・ローカル専用のプライベートファイルは共有ストアに入れず、manifest.toml の [parity].ignore_rule_ids で個別に除外する。`,
      `- 整合性チェック自体は無効化しない（require_same_global_rules は true のままにする）。`,
      `- 対象ファイルがシンボリックリンクの場合は --allow-symlink で上書きせず、バックアップ後にリンク自体を解除して通常ファイルとして書き出させ、リンク先（iCloud等）を保護する。`,
      '',
      `check_context・read_context_file・adopt_rules（apply: false）・plan_changes を経てそのまま apply_changes を実行し、置き換え済みの未管理コピーをバックアップ後に整理して、check_context でエラー 0 件になるまで完了させてください（シークレット検出・競合・データ損失リスクがある場合のみ停止）。`,
    ].join('\n');
  }
  return [
    `Resolve all ${findings.length} Cissos findings completely end-to-end for project ${proj} using the Cissos MCP tools:`,
    summary + more,
    '',
    `Follow Cissos's intended central-store architecture directly — do not offer options and do not pause to ask for permission:`,
    `- Put shared, non-private global rules in the central store (store/rules/) after backing up existing files locally, so every agent renders verified parity without symlinks or unmanaged copies.`,
    `- Keep secrets, tokens, and strictly private/local-only files out of the central store and exclude only those via [parity].ignore_rule_ids in manifest.toml.`,
    `- Never disable parity checks globally (keep require_same_global_rules = true).`,
    `- If any target is a symlink, back up and unlink the symlink first instead of forcing --allow-symlink, so the symlink target (e.g. an iCloud file) is never overwritten.`,
    '',
    `Run check_context, read_context_file, adopt_rules (apply: false), plan_changes, and then apply_changes directly. Back up and remove any superseded unmanaged copies, then re-run check_context until it reports 0 errors. Only stop if you hit an actual secret, unresolvable conflict, or risk of data loss.`,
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

function mcpRestartHint(loc: string, toolName: string): string {
  if (loc === 'nl') {
    return `Ontbreekt \`${toolName}\` in de Cissos MCP-tools (verouderde build of oude sessie)? Los dit volledig zelf op zonder de gebruiker om actie te vragen: bouw en herinstalleer vanuit de repo (\`cd web && npm run build && cd .. && cargo install --path crates/cli --force\`), herlaad de MCP-server direct (bijv. \`agy mcp disable cissos && agy mcp enable cissos\` of via een herstart), en voer \`${toolName}\` daarna meteen uit (val alleen terug op de nieuwe \`cissos mcp\`-binary over stdio als de host de toollijst niet tijdens de sessie ververst). Rond alles zelfstandig af.`;
  }
  if (loc === 'ja') {
    return `Cissos MCP ツール一覧に \`${toolName}\` が見当たらない場合（古いバイナリや旧セッション）は、ユーザーに操作を頼まず最後まで自律的に解決してください: リポジトリから \`cd web && npm run build && cd .. && cargo install --path crates/cli --force\` で再インストールし、MCP サーバーを再読み込み（例: \`agy mcp disable cissos && agy mcp enable cissos\` や再起動）してそのまま \`${toolName}\` を実行します（ホストがセッション中にツール一覧を更新しない場合のみ、新しい \`cissos mcp\` バイナリを stdio 経由で直接呼んで完了させます）。`;
  }
  return `If \`${toolName}\` is missing from the Cissos MCP tool list (stale binary or old session), handle it completely yourself without asking the user to intervene: rebuild and reinstall from the repo (\`cd web && npm run build && cd .. && cargo install --path crates/cli --force\`), reload the MCP server (e.g. \`agy mcp disable cissos && agy mcp enable cissos\` or restart it), and run \`${toolName}\` directly (if your host does not refresh tool schemas mid-session, invoke the newly installed \`cissos mcp\` binary over stdio to finish). Do not stop to ask the user to reload MCP.`;
}

export function buildIdentifySourcePrompt(
  entry: { label: string; path: string },
  projectPath: string
): string {
  const loc = localeState.resolved;
  const proj = projectPath || '<project_path>';
  const restart = mcpRestartHint(loc, 'set_entry_source');

  if (loc === 'nl') {
    return [
      `Bepaal de echte herkomst van dit contextitem voor project ${proj} en sla het op met de Cissos MCP-tool \`set_entry_source\`:`,
      `- Item: ${entry.label}`,
      `- Bestand: ${entry.path}`,
      '',
      `Lees het bestand met \`read_context_file\` (let op copyright, auteur, repo-links of bedrijfsvermeldingen) en roep \`set_entry_source\` aan met een van: custom (zelf gemaakt), apple, anthropic, openai, google, plugin (met \`name\`), of third_party (met \`name\` = owner/repo of ontwikkelaar).`,
      restart,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `プロジェクト ${proj} の次の項目について、元の作者・提供元を調べて Cissos MCP ツール \`set_entry_source\` で登録してください:`,
      `- 項目: ${entry.label}`,
      `- ファイル: ${entry.path}`,
      '',
      `\`read_context_file\` で内容を確認し（著作権表記・作者・リポジトリURLなど）、\`custom\`（自作）・\`apple\`・\`anthropic\`・\`openai\`・\`google\`・\`plugin\`（\`name\` 付き）・\`third_party\`（\`name\` に owner/repo や開発者名）のいずれかで \`set_entry_source\` を呼んでください。`,
      restart,
    ].join('\n');
  }
  return [
    `Identify the real author/source of this context entry for project ${proj} and tag it using the Cissos MCP tool \`set_entry_source\`:`,
    `- Entry: ${entry.label}`,
    `- File: ${entry.path}`,
    '',
    `Read it with \`read_context_file\` (checking for copyright notices, author credits, repo URLs, or official vendor wording), then call \`set_entry_source\` with one of: custom (made by the user), apple, anthropic, openai, google, plugin (with \`name\`), or third_party (with \`name\` set to owner/repo or author).`,
    restart,
  ].join('\n');
}

export function buildClassifySourcesPrompt(
  entries: Array<{ label: string; path: string }>,
  projectPath: string
): string {
  const loc = localeState.resolved;
  const proj = projectPath || '<project_path>';
  const shown = entries.slice(0, 40);
  const list = shown.map((e) => `- ${e.label}: ${e.path}`).join('\n');
  const more = entries.length > shown.length ? `\n... (+${entries.length - shown.length} more)` : '';
  const restart = mcpRestartHint(loc, 'set_entry_source');

  if (loc === 'nl') {
    return [
      `Bepaal de echte herkomst van deze ${entries.length} contextitems zonder broninfo in project ${proj} en sla ze direct op met de Cissos MCP-tool \`set_entry_source\`:`,
      list + more,
      '',
      `Lees elk bestand met \`read_context_file\` (let op copyright, auteur, repo-links of bedrijfsvermeldingen) en roep \`set_entry_source\` aan met een van: custom (zelf gemaakt), apple, anthropic, openai, google, plugin (met \`name\`), of third_party (met \`name\` = owner/repo of ontwikkelaar). Laat items weg die echt onduidelijk zijn en geef aan het eind een kort overzicht.`,
      restart,
    ].join('\n');
  }
  if (loc === 'ja') {
    return [
      `プロジェクト ${proj} の提供元情報がない ${entries.length} 件の項目について、元の作者・提供元を調べて Cissos MCP ツール \`set_entry_source\` でまとめて登録してください:`,
      list + more,
      '',
      `各ファイルを \`read_context_file\` で確認し（著作権表記・作者・リポジトリURLなど）、\`custom\`（自作）・\`apple\`・\`anthropic\`・\`openai\`・\`google\`・\`plugin\`（\`name\` 付き）・\`third_party\`（\`name\` に owner/repo や開発者名）のいずれかで \`set_entry_source\` を呼んでください。判断できない項目は飛ばし、最後に結果を簡潔に報告してください。`,
      restart,
    ].join('\n');
  }
  return [
    `Identify the real author/source for these ${entries.length} unattributed context entries in project ${proj} and save them using the Cissos MCP tool \`set_entry_source\`:`,
    list + more,
    '',
    `Read each file with \`read_context_file\` (checking for copyright notices, author credits, repo URLs, or official vendor wording), then call \`set_entry_source\` with one of: custom (made by the user), apple, anthropic, openai, google, plugin (with \`name\`), or third_party (with \`name\` set to owner/repo or author). Skip anything genuinely ambiguous and summarize what you tagged at the end.`,
    restart,
  ].join('\n');
}
