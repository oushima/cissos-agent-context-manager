import type { ResolvedLocale } from './types';

export type HelpTopicId =
  | 'flow'
  | 'parity'
  | 'store'
  | 'sync'
  | 'overlap'
  | 'charts'
  | 'scope_global'
  | 'scope_project'
  | 'scope_policy';

export type HelpIconName =
  | 'globe'
  | 'folder'
  | 'layers'
  | 'sparkles'
  | 'gauge'
  | 'alert'
  | 'checklist'
  | 'upload'
  | 'file-plus'
  | 'folder-input'
  | 'save'
  | 'git-branch'
  | 'shield'
  | 'cloud-off'
  | 'chart-bar'
  | 'circle-dot'
  | 'filter'
  | 'lock'
  | 'file-code'
  | 'diff';

export interface HelpTerm {
  icon: HelpIconName;
  term: string;
  meaning: string;
}

export interface HelpTopic {
  title: string;
  subtitle: string;
  summary: string;
  items: HelpTerm[];
  tip?: string;
}

const EN_US: Record<HelpTopicId, HelpTopic> = {
  flow: {
    title: 'Session Flow',
    subtitle: 'See everything an AI agent reads when a new chat starts.',
    summary:
      'Each card traces your files from left to right: where a file comes from, how the agent loads it, and how much of the agent’s context window it uses.',
    items: [
      {
        icon: 'globe',
        term: 'Global vs. Project',
        meaning: 'Global files apply to every project on your computer. Project files apply only to the repository selected at the top.',
      },
      {
        icon: 'layers',
        term: 'Always loaded',
        meaning: 'Read in full at the start of every conversation.',
      },
      {
        icon: 'sparkles',
        term: 'Summary only',
        meaning: 'Usually a skill: only its short name and description load upfront so it does not waste tokens until needed.',
      },
      {
        icon: 'folder',
        term: 'Not managed',
        meaning: 'Lives directly in that agent’s folder and is not synced from your Central Store yet.',
      },
      {
        icon: 'gauge',
        term: 'Loaded size & ~tokens',
        meaning: 'Shows exact file size and estimated token usage. If an agent has a built-in cutoff (like Codex’s 32 KB limit), Cissos warns you before text gets silently dropped.',
      },
    ],
    tip: 'Click any pill in the diagram to open its details and edit the file directly.',
  },

  parity: {
    title: 'Agent Parity & Drift',
    subtitle: 'Compare Claude Code, OpenAI Codex, and Gemini Antigravity side by side.',
    summary:
      'Use this table to spot when one agent has a rule or skill that another agent is missing, or when a file was edited outside Cissos.',
    items: [
      {
        icon: 'layers',
        term: 'Parity',
        meaning: 'Whether your agents all receive the same shared global rules. An empty cell means that agent does not load that file.',
      },
      {
        icon: 'diff',
        term: 'Drift (Modified)',
        meaning: 'A file synced by Cissos was changed directly on disk (for example by hand or by an agent command). Cissos refuses to overwrite it silently.',
      },
      {
        icon: 'alert',
        term: 'Errors & Warnings',
        meaning: 'Click the red error pill to see exact issues (such as missing global rules, oversized files, or potential secrets) and jump straight to fixing them.',
      },
      {
        icon: 'checklist',
        term: 'Plan Changes',
        meaning: 'Safe dry-run preview showing every file Cissos would create, update, or clean up before touching your disk.',
      },
      {
        icon: 'upload',
        term: 'Apply Central',
        meaning: 'Writes your Central Store rules out to your selected agents using backups and hash checks.',
      },
    ],
    tip: 'Click Open on any cell to read or edit the file on paper, or Diff to inspect line-by-line changes.',
  },

  store: {
    title: 'Central Store',
    subtitle: 'One shared home for your personal rules across all AI agents.',
    summary:
      'Instead of editing separate copies for Claude, Codex, and Antigravity, keep your personal instructions here once and let Cissos deliver them cleanly to each agent.',
    items: [
      {
        icon: 'file-plus',
        term: 'New Rule',
        meaning: 'Creates a fresh markdown rule file in your Central Store that can target one or all agents.',
      },
      {
        icon: 'folder-input',
        term: 'Adopt Existing Rules',
        meaning: 'Scans your existing ~/.claude, ~/.codex, and ~/.gemini folders and imports your scattered personal rules into the Central Store (with automatic backups first).',
      },
      {
        icon: 'save',
        term: 'Save Local',
        meaning: 'Saves your edits straight to your computer immediately. It is fast and completely offline-safe.',
      },
      {
        icon: 'git-branch',
        term: 'Set Up Sync / Sync Git',
        meaning: 'Optionally connects a private Git repo so your Central Store stays in sync across macOS, Windows, and Linux.',
      },
    ],
    tip: 'Project-specific files like repo AGENTS.md or CLAUDE.md always stay inside their own repositories. Only personal rules live here.',
  },

  sync: {
    title: 'Store Sync',
    subtitle: 'Optional backup and multi-device sync using your own Git repository.',
    summary:
      'Cissos works 100% locally by default. Connect a private Git repository only if you want to back up your personal rules or share them across multiple computers.',
    items: [
      {
        icon: 'folder',
        term: 'What gets synced',
        meaning: 'Only your personal Central Store (rules, skills, and manifest). Your code repositories and local machine settings are never uploaded here.',
      },
      {
        icon: 'git-branch',
        term: 'Why Git instead of iCloud / OneDrive',
        meaning: 'Cloud drives create conflict duplicates, break symlinks across operating systems, and offload files. Git keeps clean version history and works reliably on Mac, Windows, and Linux.',
      },
      {
        icon: 'cloud-off',
        term: 'Always safe offline',
        meaning: 'Editing and applying rules never wait on the internet. Sync runs only when you trigger it, and checks for leaked secrets before committing.',
      },
    ],
  },

  overlap: {
    title: 'Context Overlap Explorer',
    subtitle: 'See which rules and skills are shared versus agent-only, using UpSet Plot or Venn Diagram.',
    summary:
      'When you use multiple agents, it is easy to lose track of which rules exist everywhere and which exist in only one tool. This view groups every discovered file by which agents load it.',
    items: [
      {
        icon: 'layers',
        term: 'Unique & Shared counts',
        meaning: 'Unique is the total number of distinct rules and skills found across your agents. Shared is how many of those are loaded by two or more agents.',
      },
      {
        icon: 'chart-bar',
        term: 'UpSet Plot',
        meaning: 'Each vertical bar shows how many files belong to one exact combination of agents. Look directly below a bar: the highlighted agent icons connected by a vertical line show which agents share those files. Taller bars on the left mean bigger groups.',
      },
      {
        icon: 'circle-dot',
        term: 'Venn Diagram',
        meaning: 'Three classic overlapping circles, one per agent. Numbers inside an overlap show files shared by those agents; numbers on the outer edge belong to only one agent.',
      },
      {
        icon: 'filter',
        term: 'Interactive filtering',
        meaning: 'Click any bar in the UpSet Plot or any region in the Venn Diagram to filter the cards underneath to that exact group. Click again to clear.',
      },
    ],
    tip: 'Use UpSet Plot to spot the biggest gaps at a glance, or Venn Diagram for a familiar visual picture.',
  },

  charts: {
    title: 'UpSet Plot vs. Venn Diagram',
    subtitle: 'Two ways to read the exact same agent overlaps.',
    summary:
      'Both charts show which files belong to one agent versus multiple agents. Pick whichever view is easier for you to scan.',
    items: [
      {
        icon: 'chart-bar',
        term: 'UpSet Plot',
        meaning: 'Each vertical bar shows how many files belong to one exact combination of agents. Look directly below a bar: the highlighted agent icons connected by a vertical line show which agents share those files. Taller bars on the left mean bigger groups.',
      },
      {
        icon: 'circle-dot',
        term: 'Venn Diagram',
        meaning: 'Three classic overlapping circles, one per agent. Numbers inside an overlap show files shared by those agents; numbers on the outer edge belong to only one agent.',
      },
    ],
    tip: 'Use UpSet Plot to spot the largest gaps quickly at a glance, or Venn Diagram for a familiar visual picture. Both are clickable to filter the list below.',
  },

  scope_global: {
    title: 'Global Scope',
    subtitle: 'Personal rules and skills loaded across every project on this computer.',
    summary:
      'A global entry applies to every chat session regardless of which repository you open. It is meant for your personal coding style, UI preferences, and reusable skills.',
    items: [
      {
        icon: 'folder',
        term: 'Where it lives',
        meaning: 'Inside your user-level agent folders (such as ~/.claude, ~/.codex, or ~/.gemini), or managed from your Cissos Central Store.',
      },
      {
        icon: 'layers',
        term: 'How it interacts with Project files',
        meaning: 'Global rules load alongside project rules. When a repository has its own instructions, project-specific rules narrow or override general habits for that repo.',
      },
      {
        icon: 'sparkles',
        term: 'Best practice',
        meaning: 'Adopt global rules into your Central Store so Claude Code, OpenAI Codex, and Gemini Antigravity stay aligned across machines.',
      },
    ],
    tip: 'Use profiles (such as personal or work) to choose which global rules are active on this machine.',
  },

  scope_project: {
    title: 'Project Scope',
    subtitle: 'Instructions that apply only to the currently selected repository.',
    summary:
      'A project entry belongs directly to this codebase (such as AGENTS.md, CLAUDE.md, or .claude/rules/). It tells your agents how this specific project is structured, tested, and deployed.',
    items: [
      {
        icon: 'folder',
        term: 'Where it lives',
        meaning: 'Inside the repository folder on disk (or a parent directory inside a monorepo). Cissos always reads project files live from disk.',
      },
      {
        icon: 'git-branch',
        term: 'Why it stays in the repo',
        meaning: 'Keeping project rules in Git ensures teammates, branches, and CI always see the exact instructions matching that version of the code.',
      },
      {
        icon: 'file-code',
        term: 'Local overrides',
        meaning: 'Gitignored files like CLAUDE.local.md are also scoped to this project so you can keep private notes for one repo without committing them.',
      },
    ],
  },

  scope_policy: {
    title: 'Managed Policy Scope',
    subtitle: 'System-wide or organization-level rules enforced across all sessions.',
    summary:
      'A managed policy entry is installed at the operating system level (for example by an employer or IT policy). It applies automatically to every session and cannot be overwritten by Cissos.',
    items: [
      {
        icon: 'lock',
        term: 'Read-only visibility',
        meaning: 'Cissos inspects and displays managed policy files so you can see every instruction entering your context with zero blind spots.',
      },
      {
        icon: 'shield',
        term: 'Highest precedence',
        meaning: 'System policies take priority over personal global rules and project files.',
      },
    ],
  },
};

const NL: Record<HelpTopicId, HelpTopic> = {
  flow: {
    title: 'Sessieflow',
    subtitle: 'Zie alles wat een AI-agent inlaadt zodra een nieuw gesprek begint.',
    summary:
      'Elke kaart toont je bestanden van links naar rechts: waar een bestand vandaan komt, hoe de agent het laadt en hoeveel ruimte het inneemt.',
    items: [
      {
        icon: 'globe',
        term: 'Global vs. Project',
        meaning: 'Global-bestanden gelden voor elk project op je computer. Project-bestanden gelden alleen voor de geselecteerde repository.',
      },
      {
        icon: 'layers',
        term: 'Altijd geladen',
        meaning: 'Wordt aan het begin van elke chat volledig meegelezen.',
      },
      {
        icon: 'sparkles',
        term: 'Alleen samenvatting',
        meaning: 'Meestal een skill: alleen naam en korte omschrijving worden vooraf geladen, zodat er geen tokens verloren gaan.',
      },
      {
        icon: 'folder',
        term: 'Niet beheerd',
        meaning: 'Staat rechtstreeks in de map van die agent en wordt nog niet vanuit je centrale opslag gesynchroniseerd.',
      },
      {
        icon: 'gauge',
        term: 'Geladen grootte & ~tokens',
        meaning: 'Toont de exacte bestandsgrootte en geschatte tokens. Als een agent een limiet heeft (zoals 32 KB bij Codex), waarschuwt Cissos voordat tekst stilzwijgend wegvalt.',
      },
    ],
    tip: 'Klik op een item in het schema om de details te zien en het bestand direct te bewerken.',
  },

  parity: {
    title: 'Gelijkheid & verschillen',
    subtitle: 'Vergelijk Claude Code, OpenAI Codex en Gemini Antigravity naast elkaar.',
    summary:
      'In deze tabel zie je direct wanneer één agent een regel of skill mist die een andere wel heeft, of wanneer een bestand buiten Cissos is aangepast.',
    items: [
      {
        icon: 'layers',
        term: 'Gelijkheid (Parity)',
        meaning: 'Of elke agent dezelfde gedeelde basisregels krijgt. Een leeg vak betekent dat die agent het bestand niet laadt.',
      },
      {
        icon: 'diff',
        term: 'Afwijking (Gewijzigd)',
        meaning: 'Een door Cissos beheerd bestand is handmatig of door een agent aangepast. Cissos overschrijft dat nooit stilzwijgend.',
      },
      {
        icon: 'alert',
        term: 'Fouten & waarschuwingen',
        meaning: 'Klik op de rode fout-knop om exact te zien wat ontbreekt of te groot is en meteen naar het bestand te springen.',
      },
      {
        icon: 'checklist',
        term: 'Wijzigingen bekijken',
        meaning: 'Veilige voorvertoning van alles wat Cissos zou aanmaken, bijwerken of opruimen, zonder al iets op schijf te veranderen.',
      },
      {
        icon: 'upload',
        term: 'Toepassen',
        meaning: 'Schrijft je centrale regels met back-ups en hash-controle netjes uit naar je gekozen agents.',
      },
    ],
    tip: 'Klik op Openen om een bestand direct te lezen of bewerken, of op Verschil om wijzigingen regel voor regel te zien.',
  },

  store: {
    title: 'Centrale opslag',
    subtitle: 'Eén vaste plek voor je persoonlijke regels voor alle AI-agents.',
    summary:
      'In plaats van losse kopieën bij te houden voor Claude, Codex en Antigravity, beheer je je persoonlijke instructies hier op één plek.',
    items: [
      {
        icon: 'file-plus',
        term: 'Nieuwe regel',
        meaning: 'Maakt een nieuw markdown-regelbestand aan in je centrale opslag voor één of alle agents.',
      },
      {
        icon: 'folder-input',
        term: 'Bestaande regels importeren',
        meaning: 'Scant je bestaande agent-mappen en zet verspreide persoonlijke regels (met automatische back-up) netjes over naar je centrale opslag.',
      },
      {
        icon: 'save',
        term: 'Lokaal opslaan',
        meaning: 'Slaat je wijzigingen direct op je eigen computer op, razendsnel en volledig offline.',
      },
      {
        icon: 'git-branch',
        term: 'Sync instellen / Sync via Git',
        meaning: 'Koppelt optioneel een privé Git-repo om je regels tussen macOS, Windows en Linux gelijk te houden.',
      },
    ],
    tip: 'Projectspecifieke bestanden zoals AGENTS.md of CLAUDE.md blijven altijd in hun eigen repository staan.',
  },

  sync: {
    title: 'Synchronisatie',
    subtitle: 'Optionele back-up en synchronisatie via je eigen Git-repository.',
    summary:
      'Cissos werkt standaard volledig lokaal. Koppel alleen een privé Git-repo als je regels wilt back-uppen of delen tussen meerdere computers.',
    items: [
      {
        icon: 'folder',
        term: 'Wat wordt gesynchroniseerd',
        meaning: 'Alleen je persoonlijke centrale opslag (regels, skills en manifest). Je code-repositories en lokale machine-instellingen worden niet meegestuurd.',
      },
      {
        icon: 'git-branch',
        term: 'Waarom Git in plaats van iCloud / OneDrive',
        meaning: 'Clouddiensten maken conflict-kopieën, breken symlinks tussen besturingssystemen en laden bestanden niet altijd lokaal. Git houdt een schone geschiedenis bij op Mac, Windows en Linux.',
      },
      {
        icon: 'cloud-off',
        term: 'Altijd veilig offline',
        meaning: 'Bewerken en toepassen wachten nooit op internet. Synchroniseren gebeurt alleen wanneer jij dat wilt en controleert vooraf op gelekte sleutels.',
      },
    ],
  },

  overlap: {
    title: 'Overlap tussen agents',
    subtitle: 'Zie welke regels en skills gedeeld worden of uniek zijn, via UpSet-grafiek of venndiagram.',
    summary:
      'Bij meerdere agents verlies je snel het overzicht over wat overal bestaat en wat maar bij één tool staat. Deze weergave groepeert alle gevonden bestanden op gedeelde agents.',
    items: [
      {
        icon: 'layers',
        term: 'Uniek & Gedeeld',
        meaning: 'Uniek is het totaal aantal verschillende regels en skills voor dit project. Gedeeld laat zien hoeveel daarvan door twee of meer agents worden geladen.',
      },
      {
        icon: 'chart-bar',
        term: 'UpSet-grafiek',
        meaning: 'Elke verticale balk toont hoeveel bestanden bij precies één combinatie van agents horen. Kijk recht onder een balk: de opgelichte agent-iconen met een verbindingslijn tonen welke agents die bestanden delen. Hogere balken links zijn grotere groepen.',
      },
      {
        icon: 'circle-dot',
        term: 'Venndiagram',
        meaning: 'Drie bekende overlappende cirkels, één per agent. Cijfers in de overlap zijn gedeelde bestanden; cijfers aan de buitenrand horen bij één enkele agent.',
      },
      {
        icon: 'filter',
        term: 'Klikken om te filteren',
        meaning: 'Klik op een balk in de UpSet-grafiek of een vlak in het venndiagram om onderaan alleen die groep te tonen. Klik nogmaals om te wissen.',
      },
    ],
    tip: 'Gebruik de UpSet-grafiek om snel de grootste verschillen te zien, of het venndiagram voor een vertrouwd beeld.',
  },

  charts: {
    title: 'UpSet-grafiek vs. Venndiagram',
    subtitle: 'Twee manieren om exact dezelfde overlap te lezen.',
    summary:
      'Beide grafieken tonen welke bestanden bij één agent horen en welke gedeeld worden. Kies wat jij het prettigst vindt lezen.',
    items: [
      {
        icon: 'chart-bar',
        term: 'UpSet-grafiek',
        meaning: 'Elke verticale balk toont hoeveel bestanden bij precies één combinatie van agents horen. Kijk recht onder een balk: de opgelichte agent-iconen met een verbindingslijn tonen welke agents die bestanden delen. Hogere balken links zijn grotere groepen.',
      },
      {
        icon: 'circle-dot',
        term: 'Venndiagram',
        meaning: 'Drie bekende overlappende cirkels, één per agent. Cijfers in de overlap zijn gedeelde bestanden; cijfers aan de buitenrand horen bij één enkele agent.',
      },
    ],
    tip: 'Gebruik de UpSet-grafiek om snel de grootste verschillen te zien, of het venndiagram voor een vertrouwd beeld. Beide zijn klikbaar.',
  },

  scope_global: {
    title: 'Globaal bereik (global)',
    subtitle: 'Persoonlijke regels en skills die voor elk project op deze computer gelden.',
    summary:
      'Een globaal bestand wordt in elke chatsessie geladen, ongeacht welke repository je opent. Ideaal voor je eigen codeerstijl, voorkeuren en herbruikbare skills.',
    items: [
      {
        icon: 'folder',
        term: 'Waar het staat',
        meaning: 'In je gebruikersmappen per agent (zoals ~/.claude, ~/.codex of ~/.gemini), of beheerd vanuit je centrale Cissos-opslag.',
      },
      {
        icon: 'layers',
        term: 'Samenwerking met projectbestanden',
        meaning: 'Globale regels laden samen met projectregels. Heeft een repository eigen afspraken, dan vullen projectregels je algemene voorkeuren aan.',
      },
      {
        icon: 'sparkles',
        term: 'Aanrader',
        meaning: 'Importeer globale regels in je centrale opslag zodat Claude Code, OpenAI Codex en Gemini Antigravity op elke machine gelijk blijven.',
      },
    ],
    tip: 'Gebruik profielen (zoals personal of work) om te kiezen welke globale regels op deze computer actief zijn.',
  },

  scope_project: {
    title: 'Projectbereik (project)',
    subtitle: 'Instructies die alleen gelden voor de gekozen repository.',
    summary:
      'Een projectbestand hoort rechtstreeks bij deze codebase (zoals AGENTS.md, CLAUDE.md of .claude/rules/). Het vertelt je agents hoe dit specifieke project in elkaar zit en wordt getest.',
    items: [
      {
        icon: 'folder',
        term: 'Waar het staat',
        meaning: 'In de projectmap op schijf (of een bovenliggende map binnen een monorepo). Cissos leest projectbestanden altijd live vanaf schijf.',
      },
      {
        icon: 'git-branch',
        term: 'Waarom het in de repo blijft',
        meaning: 'Door projectregels in Git te houden zien teamgenoten, branches en CI altijd de regels die bij precies die versie van de code horen.',
      },
      {
        icon: 'file-code',
        term: 'Lokale aanvullingen',
        meaning: 'Bestanden zoals CLAUDE.local.md (buiten Git) gelden ook alleen voor dit project, handig voor persoonlijke aantekeningen.',
      },
    ],
  },

  scope_policy: {
    title: 'Beheerd beleid (managed_policy)',
    subtitle: 'Systeembrede of organisatieregels die voor elke sessie gelden.',
    summary:
      'Een beheerd beleidsbestand staat op besturingssysteemniveau (bijvoorbeeld vanuit je werkgever). Het wordt automatisch geladen en door Cissos alleen-lezen getoond.',
    items: [
      {
        icon: 'lock',
        term: 'Alleen-lezen inzicht',
        meaning: 'Cissos toont deze bestanden zodat je precies ziet welke regels er meekomen zonder blinde vlekken.',
      },
      {
        icon: 'shield',
        term: 'Hoogste prioriteit',
        meaning: 'Systeembeleid gaat vóór persoonlijke globale regels en projectbestanden.',
      },
    ],
  },
};

const JA: Record<HelpTopicId, HelpTopic> = {
  flow: {
    title: '読み込みフロー',
    subtitle: '新しいチャット開始時にAIエージェントが読み込む内容を一覧します。',
    summary:
      '各カードは左から右へ「保存場所 → 読み込み方式 → 消費サイズ・トークン数」の流れを示します。',
    items: [
      {
        icon: 'globe',
        term: 'Global と Project',
        meaning: 'Global はPC内の全プロジェクトに効く共通ルール、Project は上部で選んだリポジトリだけに効くルールです。',
      },
      {
        icon: 'layers',
        term: '常時読み込み',
        meaning: '会話の最初に全文がコンテキストへ読み込まれます。',
      },
      {
        icon: 'sparkles',
        term: '概要のみ',
        meaning: '主にスキルです。必要になるまで名前と短い説明だけを読み込み、トークン消費を抑えます。',
      },
      {
        icon: 'folder',
        term: '未管理',
        meaning: 'そのエージェントのフォルダに直接置かれており、まだCissosの共有ストアとは同期されていません。',
      },
      {
        icon: 'gauge',
        term: 'サイズと推定トークン',
        meaning: '実サイズと推定トークン数を表示します。Codexの32 KB上限などの制限を超える場合は警告します。',
      },
    ],
    tip: '図の中の項目をクリックすると詳細パネルが開き、そのままファイルを編集できます。',
  },

  parity: {
    title: 'エージェント間の差分',
    subtitle: 'Claude Code・OpenAI Codex・Gemini Antigravityを横並びで比較します。',
    summary:
      '片方のエージェントにだけ入っているルールや、Cissos外で変更されたファイル（ズレ）をひと目で確認できます。',
    items: [
      {
        icon: 'layers',
        term: 'パリティ（整合性）',
        meaning: '共通のグローバルルールがすべてのエージェントに揃っているかを示します。空欄はそのエージェントが読み込んでいない項目です。',
      },
      {
        icon: 'diff',
        term: '変更あり（ドリフト）',
        meaning: '前回同期したあと、手動またはエージェント自身によってディスク上で編集された状態です。Cissosは無断で上書きしません。',
      },
      {
        icon: 'alert',
        term: 'エラー・警告バッジ',
        meaning: '赤いバッジを押すと、不足しているルールやサイズ超過などの一覧が開き、該当ファイルへすぐ移動できます。',
      },
      {
        icon: 'checklist',
        term: '変更を確認',
        meaning: 'ファイルを書き換える前に、作成・更新・削除される対象を安全にプレビューします。',
      },
      {
        icon: 'upload',
        term: '一括適用',
        meaning: 'バックアップとハッシュ検証を行ったうえで、共有ストアのルールを各エージェントへ反映します。',
      },
    ],
    tip: '各セルの「開く」で本文編集、「差分」で行単位の比較ができます。',
  },

  store: {
    title: '共有ストア',
    subtitle: '全エージェント共通の個人ルールを1か所で管理する場所です。',
    summary:
      'Claude・Codex・Antigravityごとに同じルールを書き直す代わりに、ここで1つ管理して各エージェントへ安全に配信します。',
    items: [
      {
        icon: 'file-plus',
        term: '新規ルール',
        meaning: '共有ストアに新しいMarkdownルールを作成します。対象エージェントも指定できます。',
      },
      {
        icon: 'folder-input',
        term: '既存ルールを取り込む',
        meaning: '各エージェントフォルダに散らばった個人ルールを検出し、バックアップを取ったうえで共有ストアへ取り込みます。',
      },
      {
        icon: 'save',
        term: 'ローカル保存',
        meaning: '編集内容をこのPCへ即座に保存します。オフラインでも動作します。',
      },
      {
        icon: 'git-branch',
        term: '同期を設定 / Git同期',
        meaning: '任意でプライベートGitリポジトリを接続し、Mac・Windows・Linux間で共有ストアを同期できます。',
      },
    ],
    tip: 'リポジトリ固有の AGENTS.md や CLAUDE.md はそのまま各リポジトリに残り、ここには個人ルールだけを置きます。',
  },

  sync: {
    title: '同期設定',
    subtitle: 'ご自身のGitリポジトリを使った任意のバックアップ・複数端末同期です。',
    summary:
      'Cissosは標準でローカル完結です。バックアップや別PCとの共有が必要な場合のみ、プライベートGitリポジトリを接続してください。',
    items: [
      {
        icon: 'folder',
        term: '同期される対象',
        meaning: '個人の共有ストア（ルール・スキル・マニフェスト）だけです。ソースコードのリポジトリや端末固有設定は含まれません。',
      },
      {
        icon: 'git-branch',
        term: 'iCloud / OneDriveではなくGitを使う理由',
        meaning: 'クラウドドライブは競合コピーの生成、OS間のシンボリックリンク破損、未ダウンロードによる停止が起きやすいためです。Gitなら履歴も残ります。',
      },
      {
        icon: 'cloud-off',
        term: 'オフラインでも安全',
        meaning: '普段の編集や適用は通信を待ちません。同期は手動実行時にのみ動き、コミット前に秘密情報の混入もチェックします。',
      },
    ],
  },

  overlap: {
    title: 'エージェント別の重なり',
    subtitle: 'UpSet図とベン図で、共有ファイルと単独エージェントだけのファイルを整理します。',
    summary:
      '複数エージェントを使うと、どれが共通でどれが片方だけにあるのか分かりにくくなります。この画面は全ファイルを読み込み先の組み合わせごとに集計します。',
    items: [
      {
        icon: 'layers',
        term: '固有（Unique）と共有（Shared）',
        meaning: '固有は重複を除いたルール・スキル総数、共有はそのうち2つ以上のエージェントで読み込まれている件数です。',
      },
      {
        icon: 'chart-bar',
        term: 'UpSet図（アップセット図）',
        meaning: '上の縦棒が「その組み合わせに該当する件数」です。棒の真下を見て、線でつながっているエージェントアイコン同士でそのファイルを共有しています。左ほど件数の多いグループです。',
      },
      {
        icon: 'circle-dot',
        term: 'ベン図',
        meaning: '3つの円を重ねたおなじみの図です。重なり部分の数字は共有されている件数、外側の数字はそのエージェントだけの件数です。',
      },
      {
        icon: 'filter',
        term: 'クリックで絞り込み',
        meaning: 'UpSet図の棒やベン図の領域をクリックすると、下の一覧をそのグループだけに絞り込めます。もう一度押すと解除されます。',
      },
    ],
    tip: '件数の偏りや抜け漏れを素早く見つけたい時はUpSet図、全体の重なりを感覚的に見たい時はベン図が便利です。',
  },

  charts: {
    title: 'UpSet図とベン図の違い',
    subtitle: '同じ重なりデータを2通りの見やすい図で表示します。',
    summary:
      'どちらも「どのファイルがどのエージェント間で共有されているか」を表します。直感的に見やすい方を選んでください。',
    items: [
      {
        icon: 'chart-bar',
        term: 'UpSet図（アップセット図）',
        meaning: '上の縦棒が「その組み合わせに該当する件数」です。棒の真下を見て、線でつながっているエージェントアイコン同士でそのファイルを共有しています。左ほど件数の多いグループです。',
      },
      {
        icon: 'circle-dot',
        term: 'ベン図',
        meaning: '3つの円を重ねたおなじみの図です。重なり部分の数字は共有されている件数、外側の数字はそのエージェントだけの件数です。',
      },
    ],
    tip: '件数の偏りや抜け漏れを素早く見つけたい時はUpSet図、全体の重なりを感覚的に見たい時はベン図が便利です。',
  },

  scope_global: {
    title: 'グローバル範囲（global）',
    subtitle: 'このPC内のすべてのプロジェクトに共通して適用される個人ルール・スキルです。',
    summary:
      'どのリポジトリを開いていても毎回読み込まれるユーザー共通の設定です。自分のコーディング方針、UIの好み、汎用スキルを置くのに向いています。',
    items: [
      {
        icon: 'folder',
        term: '保存場所',
        meaning: 'ユーザーフォルダ配下の各エージェント設定（~/.claude・~/.codex・~/.gemini など）、またはCissosの共有ストアから配信されます。',
      },
      {
        icon: 'layers',
        term: 'プロジェクト設定との関係',
        meaning: 'プロジェクト固有のルールとあわせて読み込まれます。リポジトリ側に具体的な指示がある場合はそちらが優先されます。',
      },
      {
        icon: 'sparkles',
        term: 'おすすめの使い方',
        meaning: 'グローバルルールは共有ストアへ取り込んでおくと、Claude・Codex・Antigravity間や別PCとのズレを防げます。',
      },
    ],
    tip: '仕事用・個人用などのプロファイルを使うと、端末ごとに有効にするグローバルルールを切り替えられます。',
  },

  scope_project: {
    title: 'プロジェクト範囲（project）',
    subtitle: '現在選択しているリポジトリだけに適用される指示ファイルです。',
    summary:
      'このコードベース固有のルール（AGENTS.md・CLAUDE.md・.claude/rules/ など）です。ディレクトリ構成、テスト手順、設計方針などをエージェントに伝えます。',
    items: [
      {
        icon: 'folder',
        term: '保存場所',
        meaning: 'リポジトリのフォルダ内（またはモノレポ内の親ディレクトリ）に配置されます。Cissosは常にディスク上の実ファイルを直接読み込みます。',
      },
      {
        icon: 'git-branch',
        term: 'リポジトリ内に残す理由',
        meaning: 'Gitでコードと一緒に管理することで、チームメンバー・ブランチ・CIが常に同じルールを参照できます。',
      },
      {
        icon: 'file-code',
        term: 'ローカル専用の上書き',
        meaning: 'CLAUDE.local.md のようなGit管理外ファイルもこのプロジェクト範囲に含まれ、自分だけのメモを残せます。',
      },
    ],
  },

  scope_policy: {
    title: '管理ポリシー範囲（managed_policy）',
    subtitle: 'OSや組織レベルで全セッションに適用されるルールです。',
    summary:
      '企業やシステム管理者がOS配下に配置したポリシーファイルです。すべてのチャットに自動で適用され、Cissosからは読み取り専用で表示されます。',
    items: [
      {
        icon: 'lock',
        term: '読み取り専用で可視化',
        meaning: '変更はできませんが、見落としがないようコンテキストの一部としてCissosに表示されます。',
      },
      {
        icon: 'shield',
        term: '最優先で適用',
        meaning: '個人のグローバル設定やプロジェクト設定よりも高い優先度で扱われます。',
      },
    ],
  },
};

export const HELP_TOPICS: Record<ResolvedLocale, Record<HelpTopicId, HelpTopic>> = {
  'en-US': EN_US,
  nl: NL,
  ja: JA,
};
