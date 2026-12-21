import type { LocalePreference, ResolvedLocale } from './types';

function detectBrowserLocale(): ResolvedLocale {
  if (typeof navigator === 'undefined') return 'en-US';
  const candidates = [...(navigator.languages ?? []), navigator.language].filter(Boolean);
  for (const tag of candidates) {
    const lower = tag.toLowerCase();
    if (lower.startsWith('nl')) return 'nl';
    if (lower.startsWith('ja')) return 'ja';
    if (lower.startsWith('en')) return 'en-US';
  }
  return 'en-US';
}

const EN_US = {
  // Common
  'common.close': 'Close',
  'common.cancel': 'Cancel',
  'common.open': 'Open',
  'common.reset': 'Reset',
  'common.retry': 'Retry',
  'common.reload': 'Reload',
  'common.undo': 'Undo',
  'common.all': 'All',
  'common.diff': 'Diff',
  'common.pull': 'Pull',
  'common.adopt': 'Adopt',
  'common.filterEntries': 'Filter entries',
  'common.clearSearch': 'Clear search',
  'common.updateReady': 'Update ready',

  // Language menu
  'lang.aria': 'Language',
  'lang.auto': 'Automatic',
  'lang.autoDesc': 'Follow browser language',
  'lang.enUS': 'English (US)',
  'lang.enUSDesc': '',
  'lang.nl': 'Nederlands',
  'lang.nlDesc': '',
  'lang.ja': '日本語',
  'lang.jaDesc': '',

  // Theme menu
  'theme.aria': 'Appearance',
  'theme.auto': 'Auto',
  'theme.autoDesc': 'Match system',
  'theme.light': 'Light',
  'theme.lightDesc': 'Off-white canvas',
  'theme.dark': 'Dark',
  'theme.darkDesc': 'Neutral obsidian',

  // Profile menu
  'profile.aria': 'Rule profile',
  'profile.title': 'Rule Profiles',
  'profile.subtitle': 'Choose which ruleset Cissos uses when planning or applying changes.',
  'profile.defaultDesc': 'Default profile',
  'profile.customDesc': 'Custom profile',
  'profile.new': 'New profile',
  'profile.newTitle': 'New Profile',
  'profile.newSubtitle': 'Keep a separate set of rules for work, clients, or experiments.',
  'profile.nameLabel': 'Profile name',
  'profile.create': 'Create Profile',
  'profile.creating': 'Creating',

  // Sync
  'sync.local': 'Local only',
  'sync.synced': 'Synced',
  'sync.conflict': 'Sync conflict',
  'sync.dirty': 'Unsaved changes',
  'sync.localTip': 'Stored on this computer. Connect a Git repo to sync across devices.',
  'sync.syncedTip': 'Matches your remote Git repository.',
  'sync.conflictTip': 'Resolve the sync conflict before pushing.',
  'sync.dirtyTip': 'Local changes have not been committed yet.',
  'sync.sheetTitle': 'Store Sync',
  'sync.currentStatus': 'Current status',
  'sync.connectLabel': 'Connect a Git repository',
  'sync.updateLabel': 'Update Git remote URL',
  'sync.connectHelp': 'Use a private GitHub, GitLab, or self-hosted repo to back up and share rules across computers.',
  'sync.connectBtn': 'Connect Remote',
  'sync.updateBtn': 'Update Remote',
  'sync.syncNow': 'Sync Now',
  'sync.syncing': 'Syncing',
  'sync.saving': 'Saving',

  // Navigation views
  'nav.flow': 'Session Flow',
  'nav.flowShort': 'Flow',
  'nav.parity': 'Parity & Drift',
  'nav.parityShort': 'Parity',
  'nav.editor': 'Store Editor',
  'nav.editorShort': 'Editor',
  'nav.graph': 'Graph',
  'nav.graphShort': 'Graph',
  'nav.live': 'Live',

  // Summary & Reset
  'summary.entries': '{n} entries',
  'summary.checkOk': 'Check OK',
  'summary.errorOne': '1 error',
  'summary.errorMany': '{n} errors',
  'summary.warningMany': '{n} warnings',
  'summary.rows': '{n} rows',
  'reset.title': 'Reset filters?',
  'reset.subtitle': 'Clears your search and shows all agents again.',
  'reset.body': 'Your selected project, profile, theme, and language stay unchanged.',
  'reset.confirm': 'Reset Filters',

  // Session Flow
  'flow.loading': 'Loading live context',
  'flow.empty': 'No matching entries found for this agent.',
  'flow.loaded': '{size} loaded',
  'flow.ofLimit': '{used} of {limit} limit',
  'flow.overBy': 'Over by {size}',
  'flow.overLimit': 'Over limit',
  'flow.inspector': 'Inspector',
  'flow.inspectorHint': 'Select any item to see where it lives, how it loads, and how much space it uses.',
  'flow.openDoc': 'Open Document',
  'flow.agent': 'Agent',
  'flow.type': 'Type',
  'flow.fileSize': 'File size',
  'flow.loadedChat': 'Loaded in chat',
  'flow.tokens': 'Estimated tokens',
  'flow.reason': 'Why it loads',
  'flow.moreShown': 'Showing the first 12 of {n} items. Open Parity & Drift for the full list.',

  // Parity & Drift
  'parity.title': 'Agent Parity & Drift',
  'parity.plan': 'Plan Changes',
  'parity.apply': 'Apply Central',
  'parity.entry': 'Entry',
  'parity.scope': 'Scope',
  'parity.notLoaded': 'Not loaded',
  'parity.findings': 'Check Findings',

  // Store Editor
  'editor.store': 'Central Store',
  'editor.newRule': 'New Rule',
  'editor.empty': 'Your central store is empty. Import existing rules from Claude, Codex, and Antigravity, or write a new one.',
  'editor.adoptAll': 'Adopt Existing Rules',
  'editor.scanning': 'Scanning',
  'editor.setupSync': 'Set Up Sync',
  'editor.syncGit': 'Sync Git',
  'editor.saveLocal': 'Save Local',
  'editor.source': 'Markdown Source',
  'editor.preview': 'Live Preview',
  'editor.previewEmpty': 'Preview updates as you type.',

  // Graph Explorer
  'graph.title': 'Context Overlap Explorer',
  'graph.subtitle': 'See which rules and skills belong to one agent or are shared across several — click any bar or region to filter.',
  'graph.upset': 'UpSet Plot',
  'graph.venn': 'Venn Diagram',
  'graph.unique': '{n} unique',
  'graph.shared': '{n} shared',
  'graph.intersectionSize': 'Overlap size',
  'graph.clickFilter': 'Click a column to filter',
  'graph.allEntries': 'All Context Entries',
  'graph.shown': '{n} shown',
  'graph.showAll': 'Show All',
  'graph.empty': 'No entries match this filter.',

  // A4 Document Drawer
  'doc.document': 'Document',
  'doc.history': 'History',
  'doc.autoSave': 'Saves automatically',
  'doc.saving': 'Saving',
  'doc.retrySave': 'Retry save',
  'doc.readOnly': 'Read-only',
  'doc.opening': 'Opening document',
  'doc.loadErrTitle': 'Could not open this file',
  'doc.frontmatter': 'Metadata header is kept intact on every save',
  'doc.historyNote': 'Local snapshots are saved automatically for 30 days whenever you edit or restore.',
  'doc.noHistory': 'No saved versions yet. Start typing anywhere on the page to create your first snapshot.',
  'doc.pickSnapshot': 'Pick a snapshot to preview it before restoring.',
  'doc.restore': 'Restore This Version',
  'doc.restoring': 'Restoring',

  // Findings sheet
  'findings.title': 'Issues & Parity Checks',
  'findings.subtitle': 'Click any file to read it on A4 paper, or let Cissos import and sync missing rules across all agents.',
  'findings.allClearTitle': 'No issues found',
  'findings.allClearBody': 'Every agent rule looks consistent right now.',
  'findings.severityError': 'Error',
  'findings.severityWarning': 'Warning',
  'findings.canFixHint': 'Cissos can fix missing or drifted rules automatically by importing them into your shared store (with backups) and syncing every agent.',
  'findings.missingRuleExplain': 'This global rule is missing from {agent}.',
  'findings.openFile': 'Open file',
  'findings.openParity': 'Open Parity & Drift',
  'findings.fixAction': 'Review Auto-Fix',

  // Plain terms
  'term.load.always_on': 'Always loaded',
  'term.load.always_on.desc': 'Read in full at the start of every chat (always_on)',
  'term.load.metadata_only': 'Summary only',
  'term.load.metadata_only.desc': 'Only the name and short description are loaded until needed (metadata_only)',
  'term.load.truncated': 'Cut off',
  'term.load.truncated.desc': 'Too large for the built-in limit, so part of it is skipped (truncated)',
  'term.load.demoted_to_pointer': 'Link only',
  'term.load.demoted_to_pointer.desc': 'Only the file path is shown; the agent opens it when needed (demoted_to_pointer)',
  'term.load.shadowed': 'Overridden',
  'term.load.shadowed.desc': 'Replaced by a higher-priority file with the same name (shadowed)',
  'term.load.on_demand': 'On demand',
  'term.load.on_demand.desc': 'Loaded only when relevant to your prompt (on_demand)',

  'term.sync.verified': 'In sync',
  'term.sync.verified.desc': 'Matches your central Cissos store exactly (verified)',
  'term.sync.unmanaged': 'Not managed',
  'term.sync.unmanaged.desc': 'Lives only in this agent folder; not tracked by Cissos yet (unmanaged)',
  'term.sync.drifted': 'Modified',
  'term.sync.drifted.desc': 'Changed outside Cissos since the last sync (drifted)',
  'term.sync.missing': 'Missing',
  'term.sync.missing.desc': 'Expected file was not found on disk (missing)',
  'term.sync.cloud_placeholder': 'Cloud only',
  'term.sync.cloud_placeholder.desc': 'Not downloaded locally yet by cloud storage (cloud_placeholder)',

  'term.origin.central_managed': 'Managed by Cissos',
  'term.origin.central_managed.desc': 'Synced from your central store (central_managed)',
  'term.origin.unmanaged': 'Local file',
  'term.origin.unmanaged.desc': 'Stored directly in this agent folder (unmanaged)',
  'term.origin.project': 'Project file',
  'term.origin.project.desc': 'Stored inside this repository (project)',
} as const;

export type MessageKey = keyof typeof EN_US;

const NL: Record<MessageKey, string> = {
  // Common — idiomatic modern Dutch
  'common.close': 'Sluiten',
  'common.cancel': 'Annuleren',
  'common.open': 'Openen',
  'common.reset': 'Herstellen',
  'common.retry': 'Opnieuw',
  'common.reload': 'Herladen',
  'common.undo': 'Ongedaan maken',
  'common.all': 'Alle',
  'common.diff': 'Verschil',
  'common.pull': 'Ophalen',
  'common.adopt': 'Importeren',
  'common.filterEntries': 'Zoek in items',
  'common.clearSearch': 'Zoekopdracht wissen',
  'common.updateReady': 'Update beschikbaar',

  // Language menu
  'lang.aria': 'Taal',
  'lang.auto': 'Automatisch',
  'lang.autoDesc': 'Volg browsertaal',
  'lang.enUS': 'English (US)',
  'lang.enUSDesc': '',
  'lang.nl': 'Nederlands',
  'lang.nlDesc': '',
  'lang.ja': '日本語',
  'lang.jaDesc': '',

  // Theme menu
  'theme.aria': 'Weergave',
  'theme.auto': 'Auto',
  'theme.autoDesc': 'Volg systeem',
  'theme.light': 'Licht',
  'theme.lightDesc': 'Heldere achtergrond',
  'theme.dark': 'Donker',
  'theme.darkDesc': 'Neutrale donkere modus',

  // Profile menu
  'profile.aria': 'Regelprofiel',
  'profile.title': 'Profielen',
  'profile.subtitle': 'Kies welke regelset Cissos gebruikt bij plannen en toepassen.',
  'profile.defaultDesc': 'Standaardprofiel',
  'profile.customDesc': 'Aangepast profiel',
  'profile.new': 'Nieuw profiel',
  'profile.newTitle': 'Nieuw profiel',
  'profile.newSubtitle': 'Houd regels gescheiden voor werk, klanten of experimenten.',
  'profile.nameLabel': 'Profielnaam',
  'profile.create': 'Profiel aanmaken',
  'profile.creating': 'Aanmaken',

  // Sync
  'sync.local': 'Alleen lokaal',
  'sync.synced': 'Gesynchroniseerd',
  'sync.conflict': 'Sync-conflict',
  'sync.dirty': 'Niet opgeslagen',
  'sync.localTip': 'Opgeslagen op deze computer. Koppel een Git-repo om tussen apparaten te synchroniseren.',
  'sync.syncedTip': 'Komt overeen met je Git-repository.',
  'sync.conflictTip': 'Los eerst het conflict op voordat je pusht.',
  'sync.dirtyTip': 'Lokale wijzigingen zijn nog niet gecommit.',
  'sync.sheetTitle': 'Synchronisatie',
  'sync.currentStatus': 'Huidige status',
  'sync.connectLabel': 'Git-repository koppelen',
  'sync.updateLabel': 'Git-URL bijwerken',
  'sync.connectHelp': 'Gebruik een privé-repo op GitHub, GitLab of een eigen server om je regels veilig te bewaren en te delen.',
  'sync.connectBtn': 'Repo koppelen',
  'sync.updateBtn': 'URL bijwerken',
  'sync.syncNow': 'Nu synchroniseren',
  'sync.syncing': 'Synchroniseren',
  'sync.saving': 'Opslaan',

  // Navigation views
  'nav.flow': 'Sessieflow',
  'nav.flowShort': 'Flow',
  'nav.parity': 'Vergelijken',
  'nav.parityShort': 'Balans',
  'nav.editor': 'Beheer',
  'nav.editorShort': 'Editor',
  'nav.graph': 'Overzicht',
  'nav.graphShort': 'Grafiek',
  'nav.live': 'Live',

  // Summary & Reset
  'summary.entries': '{n} items',
  'summary.checkOk': 'Alles oké',
  'summary.errorOne': '1 fout',
  'summary.errorMany': '{n} fouten',
  'summary.warningMany': '{n} waarschuwingen',
  'summary.rows': '{n} rijen',
  'reset.title': 'Filters herstellen?',
  'reset.subtitle': 'Wist je zoekopdracht en toont weer alle agents.',
  'reset.body': 'Je gekozen project, profiel, thema en taal blijven bewaard.',
  'reset.confirm': 'Filters herstellen',

  // Session Flow
  'flow.loading': 'Context laden',
  'flow.empty': 'Geen passende items gevonden voor deze agent.',
  'flow.loaded': '{size} geladen',
  'flow.ofLimit': '{used} van {limit}',
  'flow.overBy': '{size} over limiet',
  'flow.overLimit': 'Over limiet',
  'flow.inspector': 'Details',
  'flow.inspectorHint': 'Klik op een item om te zien waar het staat, hoe het wordt geladen en hoeveel ruimte het inneemt.',
  'flow.openDoc': 'Document openen',
  'flow.agent': 'Agent',
  'flow.type': 'Type',
  'flow.fileSize': 'Bestandsgrootte',
  'flow.loadedChat': 'Geladen in chat',
  'flow.tokens': 'Geschatte tokens',
  'flow.reason': 'Reden',
  'flow.moreShown': 'Eerste 12 van {n} items getoond. Open Vergelijken voor de volledige lijst.',

  // Parity & Drift
  'parity.title': 'Gelijkheid & verschillen',
  'parity.plan': 'Wijzigingen bekijken',
  'parity.apply': 'Toepassen',
  'parity.entry': 'Item',
  'parity.scope': 'Bereik',
  'parity.notLoaded': 'Niet geladen',
  'parity.findings': 'Controlepunten',

  // Store Editor
  'editor.store': 'Centrale opslag',
  'editor.newRule': 'Nieuwe regel',
  'editor.empty': 'Je centrale opslag is nog leeg. Importeer bestaande regels van Claude, Codex en Antigravity of maak een nieuwe aan.',
  'editor.adoptAll': 'Bestaande regels importeren',
  'editor.scanning': 'Scannen',
  'editor.setupSync': 'Sync instellen',
  'editor.syncGit': 'Sync via Git',
  'editor.saveLocal': 'Lokaal opslaan',
  'editor.source': 'Markdown-bron',
  'editor.preview': 'Voorbeeld',
  'editor.previewEmpty': 'Het voorbeeld verschijnt terwijl je typt.',

  // Graph Explorer
  'graph.title': 'Overlap tussen agents',
  'graph.subtitle': 'Zie in één oogopslag welke regels en skills uniek zijn of gedeeld worden. Klik op een balk of vlak om te filteren.',
  'graph.upset': 'UpSet-grafiek',
  'graph.venn': 'Venndiagram',
  'graph.unique': '{n} uniek',
  'graph.shared': '{n} gedeeld',
  'graph.intersectionSize': 'Aantal gedeeld',
  'graph.clickFilter': 'Klik op een kolom om te filteren',
  'graph.allEntries': 'Alle contextitems',
  'graph.shown': '{n} getoond',
  'graph.showAll': 'Alles tonen',
  'graph.empty': 'Geen items gevonden voor dit filter.',

  // A4 Document Drawer
  'doc.document': 'Document',
  'doc.history': 'Geschiedenis',
  'doc.autoSave': 'Slaat automatisch op',
  'doc.saving': 'Opslaan',
  'doc.retrySave': 'Opnieuw opslaan',
  'doc.readOnly': 'Alleen-lezen',
  'doc.opening': 'Document openen',
  'doc.loadErrTitle': 'Kon bestand niet openen',
  'doc.frontmatter': 'Metadata-kop blijft automatisch behouden',
  'doc.historyNote': 'Lokale versies worden 30 dagen automatisch bewaard bij elke bewerking of herstelactie.',
  'doc.noHistory': 'Nog geen eerdere versies. Typ direct op de pagina om je eerste momentopname te maken.',
  'doc.pickSnapshot': 'Kies een versie om die eerst te bekijken.',
  'doc.restore': 'Deze versie terugzetten',
  'doc.restoring': 'Terugzetten',

  // Findings sheet
  'findings.title': 'Meldingen & controles',
  'findings.subtitle': 'Open een bestand om het direct te lezen, of laat Cissos ontbrekende regels veilig over alle agents gelijktrekken.',
  'findings.allClearTitle': 'Alles ziet er goed uit',
  'findings.allClearBody': 'Alle regels zijn op dit moment consistent over je agents.',
  'findings.severityError': 'Fout',
  'findings.severityWarning': 'Waarschuwing',
  'findings.canFixHint': 'Cissos kan ontbrekende of afwijkende regels automatisch gelijktrekken door ze met back-up in je centrale opslag te importeren en te synchroniseren.',
  'findings.missingRuleExplain': 'Deze globale regel ontbreekt bij {agent}.',
  'findings.openFile': 'Openen',
  'findings.openParity': 'Open Vergelijken',
  'findings.fixAction': 'Automatisch oplossen',

  // Plain terms
  'term.load.always_on': 'Altijd geladen',
  'term.load.always_on.desc': 'Wordt aan het begin van elke chat volledig gelezen (always_on)',
  'term.load.metadata_only': 'Alleen samenvatting',
  'term.load.metadata_only.desc': 'Alleen naam en korte omschrijving worden geladen tot het nodig is (metadata_only)',
  'term.load.truncated': 'Afgekapt',
  'term.load.truncated.desc': 'Te groot voor de limiet van de agent, dus de rest wordt overgeslagen (truncated)',
  'term.load.demoted_to_pointer': 'Alleen link',
  'term.load.demoted_to_pointer.desc': 'Alleen het bestandspad wordt getoond; de agent opent het indien nodig (demoted_to_pointer)',
  'term.load.shadowed': 'Overschreven',
  'term.load.shadowed.desc': 'Verborgen door een bestand met hogere prioriteit en dezelfde naam (shadowed)',
  'term.load.on_demand': 'Op aanvraag',
  'term.load.on_demand.desc': 'Wordt alleen geladen als het relevant is voor je vraag (on_demand)',

  'term.sync.verified': 'Gelijk',
  'term.sync.verified.desc': 'Komt exact overeen met je centrale Cissos-opslag (verified)',
  'term.sync.unmanaged': 'Niet beheerd',
  'term.sync.unmanaged.desc': 'Staat alleen in de map van deze agent en wordt nog niet door Cissos gevolgd (unmanaged)',
  'term.sync.drifted': 'Gewijzigd',
  'term.sync.drifted.desc': 'Buiten Cissos aangepast sinds de laatste synchronisatie (drifted)',
  'term.sync.missing': 'Ontbreekt',
  'term.sync.missing.desc': 'Verwacht bestand niet gevonden op schijf (missing)',
  'term.sync.cloud_placeholder': 'Alleen in cloud',
  'term.sync.cloud_placeholder.desc': 'Nog niet lokaal gedownload door cloudopslag (cloud_placeholder)',

  'term.origin.central_managed': 'Beheerd door Cissos',
  'term.origin.central_managed.desc': 'Gesynchroniseerd vanuit je centrale opslag (central_managed)',
  'term.origin.unmanaged': 'Lokaal bestand',
  'term.origin.unmanaged.desc': 'Rechtstreeks opgeslagen in de map van deze agent (unmanaged)',
  'term.origin.project': 'Projectbestand',
  'term.origin.project.desc': 'Opgeslagen binnen deze repository (project)',
};

const JA: Record<MessageKey, string> = {
  // Common — natural modern macOS/developer Japanese
  'common.close': '閉じる',
  'common.cancel': 'キャンセル',
  'common.open': '開く',
  'common.reset': 'リセット',
  'common.retry': '再試行',
  'common.reload': '再読み込み',
  'common.undo': '元に戻す',
  'common.all': 'すべて',
  'common.diff': '差分',
  'common.pull': '取り込む',
  'common.adopt': '取り込む',
  'common.filterEntries': '項目を検索',
  'common.clearSearch': '検索をクリア',
  'common.updateReady': 'アップデートあり',

  // Language menu
  'lang.aria': '言語',
  'lang.auto': '自動',
  'lang.autoDesc': 'ブラウザ設定に合わせる',
  'lang.enUS': 'English (US)',
  'lang.enUSDesc': '',
  'lang.nl': 'Nederlands',
  'lang.nlDesc': '',
  'lang.ja': '日本語',
  'lang.jaDesc': '',

  // Theme menu
  'theme.aria': '外観',
  'theme.auto': '自動',
  'theme.autoDesc': 'システム設定に合わせる',
  'theme.light': 'ライト',
  'theme.lightDesc': '明るい背景',
  'theme.dark': 'ダーク',
  'theme.darkDesc': 'ニュートラルな黒',

  // Profile menu
  'profile.aria': 'ルールプロファイル',
  'profile.title': 'プロファイル',
  'profile.subtitle': '適用や確認に使うルールセットを切り替えます。',
  'profile.defaultDesc': 'デフォルト設定',
  'profile.customDesc': 'カスタム設定',
  'profile.new': '新規プロファイル',
  'profile.newTitle': '新規プロファイル',
  'profile.newSubtitle': '仕事用・クライアント用など、用途別にルールを分けられます。',
  'profile.nameLabel': 'プロファイル名',
  'profile.create': '作成',
  'profile.creating': '作成中',

  // Sync
  'sync.local': 'ローカルのみ',
  'sync.synced': '同期済み',
  'sync.conflict': '競合あり',
  'sync.dirty': '未保存の変更',
  'sync.localTip': 'このMacに保存されています。Gitリポジトリを接続すると複数端末で同期できます。',
  'sync.syncedTip': 'リモートGitリポジトリと一致しています。',
  'sync.conflictTip': 'プッシュ前に競合を解消してください。',
  'sync.dirtyTip': '未コミットのローカル変更があります。',
  'sync.sheetTitle': '同期設定',
  'sync.currentStatus': '現在の状態',
  'sync.connectLabel': 'Gitリポジトリを接続',
  'sync.updateLabel': 'リモートURLを変更',
  'sync.connectHelp': 'GitHubやGitLabのプライベートリポジトリに接続して、ルールを安全にバックアップ・共有できます。',
  'sync.connectBtn': '接続する',
  'sync.updateBtn': 'URLを更新',
  'sync.syncNow': '今すぐ同期',
  'sync.syncing': '同期中',
  'sync.saving': '保存中',

  // Navigation views
  'nav.flow': '読み込みフロー',
  'nav.flowShort': 'フロー',
  'nav.parity': '差分チェック',
  'nav.parityShort': '差分',
  'nav.editor': 'エディタ',
  'nav.editorShort': '編集',
  'nav.graph': '重なり分析',
  'nav.graphShort': '分析',
  'nav.live': 'ライブ',

  // Summary & Reset
  'summary.entries': '{n} 件',
  'summary.checkOk': '問題なし',
  'summary.errorOne': 'エラー 1 件',
  'summary.errorMany': 'エラー {n} 件',
  'summary.warningMany': '警告 {n} 件',
  'summary.rows': '{n} 行',
  'reset.title': '絞り込みをリセットしますか？',
  'reset.subtitle': '検索語をクリアし、すべてのエージェントを表示します。',
  'reset.body': 'プロジェクト・プロファイル・外観・言語の設定は保持されます。',
  'reset.confirm': 'リセットする',

  // Session Flow
  'flow.loading': '読み込み中',
  'flow.empty': '一致する項目はありません。',
  'flow.loaded': '{size} 読み込み',
  'flow.ofLimit': '{used} / 上限 {limit}',
  'flow.overBy': '{size} 超過',
  'flow.overLimit': '上限超過',
  'flow.inspector': '詳細',
  'flow.inspectorHint': '項目を選ぶと、保存先・読み込み方式・サイズを確認できます。',
  'flow.openDoc': 'ドキュメントを開く',
  'flow.agent': 'エージェント',
  'flow.type': '種類',
  'flow.fileSize': 'ファイルサイズ',
  'flow.loadedChat': '読み込みサイズ',
  'flow.tokens': '推定トークン',
  'flow.reason': '読み込み理由',
  'flow.moreShown': '{n} 件中 12 件を表示しています。全件は「差分チェック」で確認できます。',

  // Parity & Drift
  'parity.title': 'エージェント間の差分',
  'parity.plan': '変更を確認',
  'parity.apply': '一括適用',
  'parity.entry': '項目',
  'parity.scope': '対象範囲',
  'parity.notLoaded': '未読み込み',
  'parity.findings': 'チェック結果',

  // Store Editor
  'editor.store': '共有ストア',
  'editor.newRule': '新規ルール',
  'editor.empty': '共有ストアはまだ空です。Claude・Codex・Antigravityの既存ルールを取り込むか、新しく作成してください。',
  'editor.adoptAll': '既存ルールを取り込む',
  'editor.scanning': 'スキャン中',
  'editor.setupSync': '同期を設定',
  'editor.syncGit': 'Git同期',
  'editor.saveLocal': 'ローカル保存',
  'editor.source': 'Markdown',
  'editor.preview': 'プレビュー',
  'editor.previewEmpty': '入力するとここにプレビューが表示されます。',

  // Graph Explorer
  'graph.title': 'エージェント別の重なり',
  'graph.subtitle': '単独または複数で共有されているルール・スキルを確認できます。棒や領域をクリックして絞り込めます。',
  'graph.upset': 'UpSet図',
  'graph.venn': 'ベン図',
  'graph.unique': '固有 {n} 件',
  'graph.shared': '共有 {n} 件',
  'graph.intersectionSize': '該当件数',
  'graph.clickFilter': '列をクリックして絞り込み',
  'graph.allEntries': 'すべての項目',
  'graph.shown': '{n} 件表示',
  'graph.showAll': 'すべて表示',
  'graph.empty': '該当する項目はありません。',

  // A4 Document Drawer
  'doc.document': '本文',
  'doc.history': '履歴',
  'doc.autoSave': '自動保存',
  'doc.saving': '保存中',
  'doc.retrySave': '再保存',
  'doc.readOnly': '読み取り専用',
  'doc.opening': '読み込み中',
  'doc.loadErrTitle': 'ファイルを開けませんでした',
  'doc.frontmatter': 'メタデータヘッダーは保存時に自動で保持されます',
  'doc.historyNote': '編集・復元のたびにスナップショットが30日間ローカル保存されます。',
  'doc.noHistory': 'まだ履歴がありません。本文を編集すると自動で最初の履歴が保存されます。',
  'doc.pickSnapshot': '履歴を選ぶと内容をプレビューできます。',
  'doc.restore': 'このバージョンに戻す',
  'doc.restoring': '復元中',

  // Findings sheet
  'findings.title': 'エラーと確認項目',
  'findings.subtitle': 'ファイルを開いて内容を確認するか、不足しているルールを共有ストアへ取り込んで全エージェントで揃えられます。',
  'findings.allClearTitle': '問題はありません',
  'findings.allClearBody': 'すべてのルールは整合しています。',
  'findings.severityError': 'エラー',
  'findings.severityWarning': '警告',
  'findings.canFixHint': '不足や差分のあるルールは、バックアップ付きで共有ストアに取り込み、全エージェントへ自動同期できます。',
  'findings.missingRuleExplain': 'このグローバルルールは {agent} にまだありません。',
  'findings.openFile': '開く',
  'findings.openParity': '差分チェックを開く',
  'findings.fixAction': '自動修正を確認',

  // Plain terms
  'term.load.always_on': '常時読み込み',
  'term.load.always_on.desc': '会話の開始時に全文を読み込みます（always_on）',
  'term.load.metadata_only': '概要のみ',
  'term.load.metadata_only.desc': '必要な時まで名前と説明だけを読み込みます（metadata_only）',
  'term.load.truncated': '一部省略',
  'term.load.truncated.desc': 'サイズ上限を超えたため後半が省略されています（truncated）',
  'term.load.demoted_to_pointer': 'パスのみ',
  'term.load.demoted_to_pointer.desc': 'ファイルパスだけを表示し、必要な時に読み込みます（demoted_to_pointer）',
  'term.load.shadowed': '上書き済み',
  'term.load.shadowed.desc': '同じ名前の優先度が高いファイルに隠れています（shadowed）',
  'term.load.on_demand': '必要時のみ',
  'term.load.on_demand.desc': '内容に関係する時だけ読み込まれます（on_demand）',

  'term.sync.verified': '同期済み',
  'term.sync.verified.desc': '共有ストアと完全に一致しています（verified）',
  'term.sync.unmanaged': '未管理',
  'term.sync.unmanaged.desc': 'このエージェントのフォルダ内にあり、Cissosではまだ管理されていません（unmanaged）',
  'term.sync.drifted': '変更あり',
  'term.sync.drifted.desc': '前回の同期後に外部で編集されました（drifted）',
  'term.sync.missing': '見つかりません',
  'term.sync.missing.desc': '対象ファイルがディスク上にありません（missing）',
  'term.sync.cloud_placeholder': 'クラウド上のみ',
  'term.sync.cloud_placeholder.desc': 'クラウドからまだダウンロードされていません（cloud_placeholder）',

  'term.origin.central_managed': 'Cissos管理',
  'term.origin.central_managed.desc': '共有ストアから同期されています（central_managed）',
  'term.origin.unmanaged': 'ローカルファイル',
  'term.origin.unmanaged.desc': 'エージェントのフォルダに直接保存されています（unmanaged）',
  'term.origin.project': 'プロジェクト内',
  'term.origin.project.desc': 'このリポジトリ内に含まれています（project）',
};

const DICTS: Record<ResolvedLocale, Record<MessageKey, string>> = {
  'en-US': EN_US,
  nl: NL,
  ja: JA,
};

export const localeState = $state<{
  preference: LocalePreference;
  resolved: ResolvedLocale;
}>({
  preference: 'auto',
  resolved: detectBrowserLocale(),
});

export function setLocalePreference(pref: LocalePreference) {
  localeState.preference = pref;
  const resolved = pref === 'auto' ? detectBrowserLocale() : pref;
  localeState.resolved = resolved;
  if (typeof document !== 'undefined') {
    document.documentElement.lang = resolved;
  }
}

export function t(key: MessageKey, params?: Record<string, string | number>): string {
  const dict = DICTS[localeState.resolved] ?? EN_US;
  let str = dict[key] ?? EN_US[key] ?? key;
  if (params) {
    for (const [k, v] of Object.entries(params)) {
      str = str.replaceAll(`{${k}}`, String(v));
    }
  }
  return str;
}
