import type { DocPageId, ResolvedLocale } from './types';

export interface DocUrlChip {
  label: string;
  url: string;
}

export interface DocSection {
  id: string;
  heading: string;
  paragraphs?: string[];
  bullets?: string[];
  steps?: string[];
  urls?: DocUrlChip[];
  note?: string;
}

export interface DocPageContent {
  id: DocPageId;
  title: string;
  subtitle: string;
  updated: string;
  sections: DocSection[];
}

const UPDATED_DATE: Record<ResolvedLocale, string> = {
  'en-US': 'December 21, 2026',
  nl: '21 december 2026',
  ja: '2026年12月21日',
};

const EN_US: Record<DocPageId, DocPageContent> = {
  why: {
    id: 'why',
    title: 'Why Cissos Exists',
    subtitle:
      'When you code with multiple AI agents at once, your instructions scatter across folders, silently drift, and load unpredictably. Cissos turns invisible markdown context into a system you can actually see and verify.',
    updated: UPDATED_DATE['en-US'],
    sections: [
      {
        id: 'the-blind-spot',
        heading: 'The problem: invisible, scattered context',
        paragraphs: [
          'Modern developers rarely rely on a single AI coding assistant. You might use Claude Code in one terminal, OpenAI Codex in another, and Gemini Antigravity in your editor, each with its own global folder, discovery order, file naming rules, and skill layout.',
          'Before long, your personal coding rules, UI preferences, skills, and project guidelines end up scattered across local directories, synced cloud drives, and dozens of repositories. Some files are shared, some are copies, and some were forgotten months ago.',
          'The result is a complete blind spot: you no longer know what is written in which markdown file, what is shared versus agent-specific, or what any session actually loads into context. You cannot assert anything. You can only guess.',
        ],
      },
      {
        id: 'silent-failures',
        heading: 'What breaks silently behind the scenes',
        bullets: [
          'Hidden truncation and context bloat: OpenAI Codex silently cuts off project instructions past its byte limit (32 KiB by default), while Gemini Antigravity enforces per-file byte limits (24 KB) and aggregate token budgets (20k tokens) that demote overflow rules without warning.',
          'Surprise parent files and invisible overrides: Agents walk up ancestor directories, expand @imports, evaluate glob-triggered rules lazily, and let sibling files like AGENTS.override.md shadow AGENTS.md. A forgotten rule high up in your home directory can quietly hijack every repository below it.',
          'Cross-agent drift and agent self-edits: Updating a rule for Claude leaves Codex and Antigravity outdated. Worse, agents edit their own files (like Claude Code’s /memory appending to CLAUDE.md), so naive copy scripts either wipe those notes or drift forever.',
          'Cloud-drive and cross-OS traps: Storing agent markdown files in iCloud Drive, OneDrive, or Dropbox creates duplicate conflict copies, breaks symlinks between macOS, Windows, and Linux, and stalls tools on cloud-evicted placeholder files.',
        ],
      },
      {
        id: 'why-not-dotfiles',
        heading: 'Why a dotfile manager or rule generator is not enough',
        paragraphs: [
          'A traditional dotfile manager is blind to how AI coding agents work: it copies text from A to B without knowing about precedence walks, byte caps, lazy skills, frontmatter differences, or fenced memory blocks.',
          'One-way template generators solve only the writing half. They generate files out, but they cannot act as a live truth engine that merges your central rules, live repository files, and unmanaged surprises into one verifiable view with pass/fail checks.',
        ],
        note: 'Syncing files is only the plumbing. The real job of an Agent Context Manager is understanding, visualizing, and proving what every agent actually loads.',
      },
      {
        id: 'three-boundaries',
        heading: 'The three-boundary design',
        paragraphs: [
          'Cissos separates context cleanly into three strict boundaries so nothing duplicates unnecessarily and nothing breaks across teams or operating systems:',
        ],
        steps: [
          'Central Personal Store: Your personal rules and complete skill directory bundles (including scripts and assets) live in one clean store, never locked to iCloud or any single cloud vendor, with optional decoupled Git sync.',
          'Live Repository Files: Team and project files (AGENTS.md, CLAUDE.md, .claude/rules/, .agents/rules/) stay inside their own Git repositories so branches, teammates, and CI remain aligned. Cissos reads them directly from disk and matches projects cleanly across macOS, Windows, and Linux.',
          'Local Machine State & Proof: A local hash lockfile verifies every rendered target byte-for-byte. Fenced blocks protect agent-written notes, anti-clobber checks stop silent overwrites, and pre-commit scans block leaked secrets or hardcoded home paths.',
        ],
      },
      {
        id: 'engineering-values',
        heading: 'Built for proof, low RAM, and zero token waste',
        bullets: [
          'Zero LLM token overhead: Inspecting, diffing, hashing, and asserting context is 100% deterministic local code. No API keys, no background AI calls, and compact MCP responses when agents check their own context.',
          'Minimal footprint: One Rust core engine powers the CLI, local Web UI, and read-only MCP server, keeping memory usage to a few megabytes while open and zero when closed.',
          'Open source and portable: Built cleanly for anyone to adopt without forcing a specific folder layout, cloud drive, or operating system.',
        ],
      },
    ],
  },

  privacy: {
    id: 'privacy',
    title: 'Privacy Policy',
    subtitle:
      'Cissos is built to stay on your computer. Your rules, skills, and project files are never sent to us or any analytics service.',
    updated: UPDATED_DATE['en-US'],
    sections: [
      {
        id: 'local-first',
        heading: 'Local-first by design',
        paragraphs: [
          'Cissos runs a local server directly on your machine to inspect, edit, and sync context files for Claude Code, OpenAI Codex, and Gemini Antigravity.',
          'There is no Cissos cloud account, no telemetry SDK, no advertising tracker, and no crash uploader. Everything you read and edit stays inside your local filesystem unless you explicitly connect your own Git remote.',
        ],
      },
      {
        id: 'browser-storage',
        heading: 'What stays in your browser',
        bullets: [
          'Workspace preferences (theme mode, language, active tab, selected project, active profile, and search filter) are stored locally in browser IndexedDB.',
          'Static app shell assets may be cached by the Cissos Service Worker so the installed app opens quickly and reliably.',
          'API responses, authentication handshakes, and live file contents are intentionally excluded from Service Worker caching.',
          'If you open Cissos from another device on your local network, a session token protects access to your machine and is never shared externally.',
        ],
      },
      {
        id: 'backups-history',
        heading: 'Local snapshots & backups',
        paragraphs: [
          'Whenever you edit a file inside the A4 document drawer or restore a previous version, Cissos writes a local snapshot in your Cissos config directory for up to 30 days so you can roll back accidental changes.',
          'Before importing unmanaged rules into your central store or syncing changes across agents, Cissos keeps backups locally on disk.',
        ],
      },
      {
        id: 'optional-git',
        heading: 'Optional Git remote sync',
        paragraphs: [
          'If you choose to configure a Git remote in Store Sync, Cissos pushes and pulls your central store using the Git credentials and remote URL you provide. That remote is controlled solely by you (for example, a private GitHub, GitLab, or self-hosted repository).',
          'Before syncing, review your files carefully so you never commit personal tokens, API keys, or private repository paths.',
        ],
      },
      {
        id: 'delete-data',
        heading: 'Removing your data',
        paragraphs: [
          'Because Cissos stores everything locally, you remain in full control. You can clear browser storage or uninstall the app anytime using the Uninstall Guide, and remove local config or snapshot folders directly from your machine when you no longer need them.',
        ],
      },
    ],
  },

  terms: {
    id: 'terms',
    title: 'Terms of Service',
    subtitle:
      'Simple, plain-language terms covering how Cissos works alongside your local files and coding agents.',
    updated: UPDATED_DATE['en-US'],
    sections: [
      {
        id: 'overview',
        heading: 'Your files remain yours',
        paragraphs: [
          'Cissos does not claim any ownership or license over your rules, skills, markdown notes, repositories, or Git history. Every file Cissos reads, creates, or syncs belongs strictly to you.',
        ],
      },
      {
        id: 'responsibility',
        heading: 'Review before applying changes',
        bullets: [
          'Always preview proposed changes in Plan Changes before clicking Apply Central or adopting existing rules into your store.',
          'Check any external Git remote you connect and keep sensitive secrets, credentials, and personal tokens out of your instruction files.',
          'Use Cissos only on machines and repositories you are authorized to access and modify.',
        ],
      },
      {
        id: 'local-network',
        heading: 'Local network access',
        paragraphs: [
          'When you start Cissos with LAN access enabled, anyone with your local session link on the same network may be able to view and edit files exposed by Cissos. Only share that link with devices you trust and keep your network secured.',
        ],
      },
      {
        id: 'availability',
        heading: 'Provided as is',
        paragraphs: [
          'Cissos is provided “as is” without warranties of any kind. While Cissos uses backups, atomic writes, and 30-day local snapshots to protect against mistakes, we cannot guarantee uninterrupted compatibility with future updates to third-party AI coding agents or browsers.',
        ],
      },
      {
        id: 'license',
        heading: 'Copyright & license',
        paragraphs: [
          'Copyright © 2026 Dennis Juman. Cissos is released under the GNU Affero General Public License v3.0 (AGPL-3.0-only).',
          'You may use, study, share, and modify Cissos under the terms of AGPL-3.0-only. Any modified version you distribute or run as a network service must remain open source under the same license and preserve this copyright notice.',
        ],
      },
      {
        id: 'changes',
        heading: 'Updates to these terms',
        paragraphs: [
          'These terms may be updated as Cissos evolves. The latest revision date is always shown at the top of this page.',
        ],
      },
    ],
  },

  manual: {
    id: 'manual',
    title: 'User Manual',
    subtitle:
      'Everything you need to inspect, edit, sync, and keep Claude Code, OpenAI Codex, and Gemini Antigravity aligned from one calm workspace.',
    updated: UPDATED_DATE['en-US'],
    sections: [
      {
        id: 'getting-started',
        heading: 'Getting started',
        paragraphs: [
          'Choose a project from the project dropdown at the top of the workspace, then pick a profile (such as personal or work) to keep separate rule sets cleanly organized.',
          'Live updates are event-driven, so when a file changes on disk, Cissos refreshes automatically without polling.',
        ],
      },
      {
        id: 'session-flow',
        heading: 'Session Flow',
        paragraphs: [
          'Session Flow shows what each coding agent loads at the start of a chat: how large every rule or skill is, approximate token count, whether anything is cut off by a size limit, and whether it matches your central store.',
        ],
        bullets: [
          'Click any entry pill to open the Inspector on desktop or a slide-up sheet on mobile.',
          'Click Open File to inspect and edit the markdown document directly on A4 paper.',
          'Click the check pill (for example “8 errors” or “Check OK”) anytime to open Issues & Parity Checks and jump straight to affected files.',
        ],
      },
      {
        id: 'parity',
        heading: 'Parity & Drift',
        paragraphs: [
          'Parity & Drift compares global and project rules side by side across every agent so you immediately spot missing files, drifted copies, or unmanaged surprises.',
        ],
        steps: [
          'Open Parity & Drift from the main tab bar.',
          'Click Plan Changes to preview exactly which files will be created, updated, or pruned.',
          'Click Diff on any row to inspect line-by-line differences before syncing.',
          'Click Apply Central when the plan looks right.',
        ],
      },
      {
        id: 'editor-store',
        heading: 'Central Store Editor & A4 Document Drawer',
        paragraphs: [
          'Your central store holds agent-agnostic markdown rules synced cleanly to every selected agent. Use the Central Store tab to create new rules or adopt existing ones from your agent folders.',
        ],
        bullets: [
          'Click any file across Cissos to edit it straight on the A4 paper sheet, with no separate Edit toggle required.',
          'Formatting buttons (H1, H2, bold, italic, code, lists, and quotes) toggle cleanly on and off and highlight automatically based on your cursor.',
          'Changes auto-save shortly after you pause typing, and every edit or restore keeps a 30-day local snapshot inside the History tab.',
        ],
      },
      {
        id: 'overlap-graph',
        heading: 'Overlap Explorer',
        paragraphs: [
          'Use Overlap Explorer (UpSet plot and Venn diagram) to see which rules and skills are unique to one agent versus shared across two or all three. Click any column or region to filter the cards below and jump straight into any file.',
        ],
      },
      {
        id: 'git-sync',
        heading: 'Profiles & Git Sync',
        paragraphs: [
          'Click the status pill in the header (Local only, Synced, or Needs attention) to connect a Git remote, pull upstream updates, or keep multiple machines aligned.',
          'You can switch language (Automatic, English (US), Nederlands, or 日本語) and theme (Auto, Light, Dark) from the top-right header menus. Preferences persist automatically in IndexedDB.',
        ],
      },
      {
        id: 'pwa-install',
        heading: 'Installing as an app',
        paragraphs: [
          'Use the Install button in the header whenever you are browsing Cissos in a regular browser tab. Once installed to your home screen or Dock, the button hides automatically so the header stays clean.',
          'Need to remove it later? Open the Uninstall Guide from the footer for exact step-by-step instructions and browser management URLs.',
        ],
      },
    ],
  },

  uninstall: {
    id: 'uninstall',
    title: 'Uninstall Guide',
    subtitle:
      'Step-by-step instructions to uninstall the Cissos web app and clear cached browser data across every major browser.',
    updated: UPDATED_DATE['en-US'],
    sections: [
      {
        id: 'chrome-desktop',
        heading: 'Google Chrome (Desktop)',
        steps: [
          'Copy the URL below and paste it into a new Chrome tab (or open the installed Cissos window and click the three-dot menu ⋮ in the title bar).',
          'Right-click Cissos and choose Uninstall Cissos (or click Uninstall from the window menu).',
          'Optionally check “Also clear data from Chrome” if you want to remove cached files and saved workspace preferences.',
        ],
        urls: [
          { label: 'Chrome Apps', url: 'chrome://apps' },
          { label: 'Chrome Site Data', url: 'chrome://settings/content/all' },
        ],
        note: 'Inside the installed Cissos app window itself, clicking ⋮ → Uninstall Cissos is the fastest one-step option.',
      },
      {
        id: 'chrome-android',
        heading: 'Google Chrome (Android)',
        steps: [
          'Press and hold the Cissos icon on your home screen or app drawer.',
          'Tap Uninstall (or App info → Uninstall) and confirm.',
          'To clear leftover browser storage only, open Chrome → Settings → Site settings → All sites, locate Cissos, and tap Delete & reset.',
        ],
      },
      {
        id: 'edge',
        heading: 'Microsoft Edge',
        steps: [
          'Copy the Edge Apps URL below and paste it into a new tab.',
          'Find Cissos, click the three-dot menu …, and select Uninstall.',
          'Optionally select “Also clear data from Microsoft Edge” before confirming.',
        ],
        urls: [
          { label: 'Edge Apps', url: 'edge://apps' },
          { label: 'Edge Site Data', url: 'edge://settings/content/all' },
        ],
      },
      {
        id: 'safari-mac',
        heading: 'Safari (macOS)',
        steps: [
          'Right-click the Cissos icon in your Dock and choose Options → Remove from Dock.',
          'Open Finder, navigate to your Applications folder (or ~/Applications), and move Cissos to the Trash.',
          'To clear cached site data too, open Safari → Settings → Privacy → Manage Website Data, search for the local address, and click Remove.',
        ],
      },
      {
        id: 'safari-ios',
        heading: 'Safari (iPhone & iPad)',
        steps: [
          'Touch and hold the Cissos icon on your Home Screen.',
          'Tap Remove App, then confirm with Delete App.',
          'To remove stored site data as well, open Settings → Apps → Safari → Advanced → Website Data, search for the address, and swipe left to Delete.',
        ],
      },
      {
        id: 'brave',
        heading: 'Brave Browser',
        steps: [
          'Copy the Brave Apps URL below and paste it into a new tab.',
          'Right-click Cissos and choose Uninstall Cissos (or click ⋮ → Uninstall inside the app window).',
          'To clear site storage and preferences, paste the Site Data URL below and delete the entry for Cissos.',
        ],
        urls: [
          { label: 'Brave Apps', url: 'brave://apps' },
          { label: 'Brave Site Data', url: 'brave://settings/content/all' },
        ],
      },
      {
        id: 'arc-vivaldi',
        heading: 'Vivaldi & Arc',
        steps: [
          'In Vivaldi, paste the Vivaldi Apps URL below into a new tab, right-click Cissos, and choose Uninstall.',
          'In Arc, open the site or app space, remove it from your pinned sidebar or desktop Dock, and clear cookies/data via the address bar lock icon.',
        ],
        urls: [
          { label: 'Vivaldi Apps', url: 'vivaldi://apps' },
          { label: 'Chromium Apps', url: 'chrome://apps' },
        ],
      },
      {
        id: 'firefox',
        heading: 'Firefox',
        steps: [
          'Desktop Firefox does not natively install PWAs; remove any saved bookmark or pinned tab.',
          'If you used Firefox for Android, long-press the Cissos shortcut on your home screen and choose Remove.',
          'If you installed Cissos with the “PWAsForFirefox” add-on, open the add-on popup, find Cissos, and click Uninstall.',
        ],
        urls: [{ label: 'Firefox Data Settings', url: 'about:preferences#privacy' }],
      },
      {
        id: 'clear-browser-data',
        heading: 'Quick note about your real files',
        paragraphs: [
          'Uninstalling the browser app only removes the home-screen shortcut, window wrapper, and cached browser preferences. Your actual markdown rules, skills, Git repository, and Cissos local snapshots on disk remain completely untouched unless you delete them manually.',
        ],
      },
    ],
  },
};

const NL: Record<DocPageId, DocPageContent> = {
  why: {
    id: 'why',
    title: 'Waarom Cissos bestaat',
    subtitle:
      'Wie met meerdere AI-codeeragents werkt, ziet instructies al snel verspreid raken over mappen, stilzwijgend uit elkaar lopen en onvoorspelbaar laden. Cissos maakt onzichtbare markdown-context weer zichtbaar en controleerbaar.',
    updated: UPDATED_DATE.nl,
    sections: [
      {
        id: 'the-blind-spot',
        heading: 'Het probleem: verspreide, onzichtbare context',
        paragraphs: [
          'Steeds meer ontwikkelaars combineren meerdere AI-agents tegelijk: Claude Code in de terminal, OpenAI Codex ernaast en Gemini Antigravity in de editor. Elke agent heeft zijn eigen globale mappen, laadvolgorde, bestandsnamen en skill-structuur.',
          'Al snel staan je persoonlijke codeerregels, UI-voorkeuren, skills en projectafspraken verspreid over lokale mappen, clouddiensten en tientallen repositories. Sommige bestanden worden gedeeld, andere zijn losse kopieën en weer andere ben je allang vergeten.',
          'Het gevolg is een blinde vlek: je weet niet meer precies wat in welk markdown-bestand staat, wat gedeeld is en wat een agent bij de start van een sessie echt inlaadt. Je kunt niets met zekerheid vaststellen, dus je blijft gokken.',
        ],
      },
      {
        id: 'silent-failures',
        heading: 'Wat er ongemerkt misgaat onder de motorkap',
        bullets: [
          'Stilzwijgende afkapping en context-vervuiling: OpenAI Codex kapt projectinstructies automatisch af boven de bytelimiet (standaard 32 KiB), terwijl Gemini Antigravity per bestand (24 KB) en op totaal budget (20k tokens) regels terugzet zonder duidelijke waarschuwing.',
          'Verborgen bovenliggende bestanden en overschrijvingen: Agents klimmen omhoog door bovenliggende mappen, volgen @imports, laden glob-regels pas achteraf en laten bestanden zoals AGENTS.override.md een gewone AGENTS.md overschrijven. Eén vergeten bestand in je thuismap kan elk project daaronder beïnvloeden.',
          'Verschillen tussen agents en eigen wijzigingen van de agent: Een regel bijwerken voor Claude past Codex en Antigravity niet aan. Bovendien schrijven agents soms zelf naar hun configuratie (zoals /memory in CLAUDE.md), waardoor simpele kopieerscripts notities overschrijven of permanent uit de pas lopen.',
          'Valkuilen van cloudopslag en meerdere besturingssystemen: Agent-bestanden synchroniseren via iCloud Drive, OneDrive of Dropbox leidt tot conflict-kopieën, kapotte symlinks tussen macOS, Windows en Linux en vastlopende scans door niet-gedownloade cloudbestanden.',
        ],
      },
      {
        id: 'why-not-dotfiles',
        heading: 'Waarom een dotfile-manager of generator niet genoeg is',
        paragraphs: [
          'Een klassieke dotfile-manager is blind voor hoe AI-agents werken: hij kopieert tekst van A naar B zonder begrip van voorrangsregels, bytelimieten, lazy skills, frontmatter-verschillen of afgeschermde geheugenblokken.',
          'Een eenrichtingsgenerator schrijft alleen bestanden weg, maar laat niet live zien wat er daadwerkelijk samenkomt uit je persoonlijke opslag, je Git-repositories en onbeheerde bestanden, laat staan dat je er harde controles op kunt draaien.',
        ],
        note: 'Bestanden synchroniseren is slechts het leidingwerk. De echte taak van een Agent Context Manager is begrijpen, zichtbaar maken en aantonen wat elke agent werkelijk laadt.',
      },
      {
        id: 'three-boundaries',
        heading: 'Het ontwerp met drie duidelijke grenzen',
        paragraphs: [
          'Cissos scheidt context in drie heldere lagen zodat niets dubbel wordt opgeslagen en projecten schoon blijven op elk systeem:',
        ],
        steps: [
          'Centrale persoonlijke opslag: Je eigen regels en volledige skill-mappen (inclusief scripts en assets) staan op één overzichtelijke plek, nooit verplicht in iCloud of een vaste clouddienst, met optionele losgekoppelde Git-synchronisatie.',
          'Live projectbestanden blijven in hun repo: Team- en projectregels (AGENTS.md, CLAUDE.md, .claude/rules/, .agents/rules/) horen in hun eigen Git-repository zodat branches, collega’s en CI altijd synchroon lopen. Cissos leest ze rechtstreeks van schijf en herkent projecten op macOS, Windows en Linux.',
          'Lokale controle en bewijs: Een lokale hash-lockfile controleert elk gegenereerd bestand op de byte nauwkeurig. Afgebakende blokken beschermen notities van de agent, beveiligingen voorkomen overschrijven bij afwijkingen en controles vóór commit houden geheimen en privépadden buiten Git.',
        ],
      },
      {
        id: 'engineering-values',
        heading: 'Gebouwd voor zekerheid, laag geheugengebruik en nul tokenverspilling',
        bullets: [
          'Geen LLM-tokens nodig: Inspecteren, vergelijken, hashen en controleren draait volledig deterministisch en lokaal. Zelfs de alleen-lezen MCP-server geeft compacte uitvoer terug zodat agents hun eigen context zuinig kunnen nakijken.',
          'Ultralicht in gebruik: Eén gedeelde Rust-engine stuurt de CLI, lokale webinterface en MCP-server aan, goed voor enkele megabytes RAM tijdens gebruik en nul wanneer gesloten.',
          'Open source en flexibel: Schoon opgezet voor iedereen, zonder verplichte mappenstructuur, cloud-lock-in of telemetrie.',
        ],
      },
    ],
  },

  privacy: {
    id: 'privacy',
    title: 'Privacybeleid',
    subtitle:
      'Cissos blijft bewust op jouw eigen computer. Je regels, skills en projectbestanden gaan nooit naar ons of naar trackingdiensten.',
    updated: UPDATED_DATE.nl,
    sections: [
      {
        id: 'local-first',
        heading: 'Lokaal eerst',
        paragraphs: [
          'Cissos draait een lokale server op jouw eigen machine om contextbestanden van Claude Code, OpenAI Codex en Gemini Antigravity te bekijken, bewerken en gelijk te trekken.',
          'Er is geen Cissos-account, geen telemetrie, geen advertentietracker en geen externe foutrapportage. Alles blijft lokaal op schijf, tenzij je zelf een eigen Git-remote koppelt.',
        ],
      },
      {
        id: 'browser-storage',
        heading: 'Wat er in je browser wordt bewaard',
        bullets: [
          'Werkruimtevoorkeuren (thema, taal, actieve weergave, gekozen project, profiel en zoekfilter) worden lokaal opgeslagen in IndexedDB.',
          'Alleen statische app-bestanden worden gecachet door de Service Worker zodat Cissos vlot opent.',
          'API-verzoeken, toegangslinks en actuele bestandsinhoud worden bewust niet gecachet.',
          'Open je Cissos vanaf een ander apparaat op je lokale netwerk, dan beschermt een sessietoken de toegang tot je computer.',
        ],
      },
      {
        id: 'backups-history',
        heading: 'Lokale versies & back-ups',
        paragraphs: [
          'Elke keer dat je een bestand bewerkt of terugzet in de A4-editor, bewaart Cissos automatisch 30 dagen lang een lokale momentopname zodat je fouten eenvoudig kunt herstellen.',
          'Voordat onbeheerde regels worden geïmporteerd of gesynchroniseerd, maakt Cissos lokale back-ups aan op schijf.',
        ],
      },
      {
        id: 'optional-git',
        heading: 'Optionele Git-synchronisatie',
        paragraphs: [
          'Koppel je zelf een Git-remote in Opslagsync, dan gebruikt Cissos alleen jouw eigen repository en inloggegevens (bijvoorbeeld een privérepo op GitHub, GitLab of een eigen server).',
          'Controleer bestanden vóór het synchroniseren zodat je nooit tokens, API-sleutels of privépaden uploadt.',
        ],
      },
      {
        id: 'delete-data',
        heading: 'Je gegevens verwijderen',
        paragraphs: [
          'Omdat alles lokaal staat, houd jij zelf de volledige controle. Verwijder de web-app of browsercache op elk moment via de Verwijdergids en wis lokale configuratiemappen rechtstreeks op je computer als je Cissos niet meer gebruikt.',
        ],
      },
    ],
  },

  terms: {
    id: 'terms',
    title: 'Gebruiksvoorwaarden',
    subtitle:
      'Duidelijke afspraken zonder kleine lettertjes over het gebruik van Cissos met jouw lokale bestanden en AI-agents.',
    updated: UPDATED_DATE.nl,
    sections: [
      {
        id: 'overview',
        heading: 'Jouw bestanden blijven van jou',
        paragraphs: [
          'Cissos claimt geen eigendom of licentie op jouw regels, skills, notities, repositories of Git-geschiedenis. Alles wat Cissos leest, aanmaakt of synchroniseert blijft volledig van jou.',
        ],
      },
      {
        id: 'responsibility',
        heading: 'Controleer wijzigingen vooraf',
        bullets: [
          'Bekijk altijd eerst het overzicht via Wijzigingen plannen voordat je synchroniseert of bestaande regels importeert.',
          'Controleer welke Git-remote je koppelt en bewaar geen wachtwoorden, sleutels of persoonlijke tokens in instructiebestanden.',
          'Gebruik Cissos alleen op computers en repositories waarvoor je zelf toestemming hebt.',
        ],
      },
      {
        id: 'local-network',
        heading: 'Toegang via lokaal netwerk',
        paragraphs: [
          'Start je Cissos met LAN-toegang, dan kan iedereen op hetzelfde netwerk met de toegangslink de bestanden openen die Cissos toont. Deel de link alleen met vertrouwde apparaten.',
        ],
      },
      {
        id: 'availability',
        heading: 'Geleverd zoals het is',
        paragraphs: [
          'Cissos wordt geleverd “as is” zonder verdere garanties. Hoewel back-ups, veilige schrijfbewerkingen en 30 dagen lokale geschiedenis ongelukken helpen voorkomen, kunnen updates van externe agents of browsers gedrag altijd veranderen.',
        ],
      },
      {
        id: 'license',
        heading: 'Auteursrecht & licentie',
        paragraphs: [
          'Copyright © 2026 Dennis Juman. Cissos valt onder de GNU Affero General Public License v3.0 (AGPL-3.0-only).',
          'Je mag Cissos gebruiken, bestuderen, delen en aanpassen volgens de voorwaarden van AGPL-3.0-only. Aangepaste versies die je verspreidt of als netwerkdienst aanbiedt moeten onder dezelfde licentie open source blijven met behoud van deze auteursrechtvermelding.',
        ],
      },
      {
        id: 'changes',
        heading: 'Wijzigingen in deze voorwaarden',
        paragraphs: [
          'Deze voorwaarden kunnen meegroeien met Cissos. Bovenaan deze pagina zie je altijd de laatste bijwerkdatum.',
        ],
      },
    ],
  },

  manual: {
    id: 'manual',
    title: 'Handleiding',
    subtitle:
      'Alles om Claude Code, OpenAI Codex en Gemini Antigravity vanuit één overzichtelijk scherm in lijn te houden.',
    updated: UPDATED_DATE.nl,
    sections: [
      {
        id: 'getting-started',
        heading: 'Aan de slag',
        paragraphs: [
          'Kies bovenaan een projectmap en eventueel een profiel (zoals personal of work) om verschillende sets regels netjes gescheiden te houden.',
          'Wijzigingen op schijf worden direct en gebeurtenisgestuurd bijgewerkt, zonder onnodig pollen.',
        ],
      },
      {
        id: 'session-flow',
        heading: 'Overzicht',
        paragraphs: [
          'In Overzicht zie je precies wat elke agent bij de start van een gesprek laadt: bestandsgrootte, geschatte tokens, of iets wordt afgekapt door een limiet en of alles overeenkomt met je centrale opslag.',
        ],
        bullets: [
          'Klik op een item om rechts de details te openen (of als paneel onderaan op mobiel).',
          'Klik op Openen om het document direct op A4-formaat te lezen en aan te passen.',
          'Klik op het controlelabel (zoals “8 fouten” of “Alles OK”) om meldingen en directe oplossingen te zien.',
        ],
      },
      {
        id: 'parity',
        heading: 'Vergelijken & afwijkingen',
        paragraphs: [
          'Hier zie je globale en projectregels naast elkaar per agent, zodat ontbrekende bestanden of lokale afwijkingen meteen opvallen.',
        ],
        steps: [
          'Open het tabblad Vergelijken.',
          'Klik op Wijzigingen plannen om te zien wat wordt aangemaakt, bijgewerkt of opgeruimd.',
          'Klik op Verschil om regels stuk voor stuk te controleren.',
          'Pas de wijzigingen pas toe wanneer alles klopt.',
        ],
      },
      {
        id: 'editor-store',
        heading: 'Centrale opslag & A4-editor',
        paragraphs: [
          'De centrale opslag bevat universele markdown-regels die naar elke gekozen agent worden gesynchroniseerd. Je kunt er nieuwe regels schrijven of bestaande importeren.',
        ],
        bullets: [
          'Klik waar dan ook op een bestand om het direct op A4-papier te bewerken, zonder losse knop Bewerken.',
          'Opmaakknoppen (H1, H2, vet, cursief, code, lijsten en citaten) schakelen aan/uit en lichten mee met je cursor.',
          'Cissos slaat automatisch op zodra je even stopt met typen en bewaart 30 dagen lang herstelversies onder Geschiedenis.',
        ],
      },
      {
        id: 'overlap-graph',
        heading: 'Overlap verkennen',
        paragraphs: [
          'Met de UpSet-weergave en het venndiagram zie je welke regels en skills uniek zijn voor één agent of juist gedeeld worden. Klik op een kolom of vlak om de kaarten eronder te filteren.',
        ],
      },
      {
        id: 'git-sync',
        heading: 'Profielen, taal & synchronisatie',
        paragraphs: [
          'Klik op de statusknop in de balk bovenaan (Lokaal, Gesynchroniseerd of Actie vereist) om Git-synchronisatie in te stellen of meerdere computers gelijk te houden.',
          'Rechtsboven kies je taal (Automatisch, English (US), Nederlands of 日本語) en thema (Automatisch, Licht, Donker). Alles wordt bewaard in IndexedDB.',
        ],
      },
      {
        id: 'pwa-install',
        heading: 'Installeren als app',
        paragraphs: [
          'Zie je rechtsboven de knop Installeren, dan kun je Cissos toevoegen aan je beginscherm of Dock. Zodra de app is geïnstalleerd verdwijnt die knop vanzelf.',
          'Wil je hem later weer verwijderen? In de Verwijdergids onderaan staan de exacte stappen en browser-URL’s.',
        ],
      },
    ],
  },

  uninstall: {
    id: 'uninstall',
    title: 'Verwijdergids',
    subtitle:
      'Stapsgewijze uitleg om Cissos als web-app te verwijderen en cachegegevens op te ruimen in veelgebruikte browsers.',
    updated: UPDATED_DATE.nl,
    sections: [
      {
        id: 'chrome-desktop',
        heading: 'Google Chrome (desktop)',
        steps: [
          'Kopieer de URL hieronder en plak die in een nieuw Chrome-tabblad (of open het Cissos-venster en klik rechtsboven op ⋮).',
          'Klik met rechts op Cissos en kies Cissos verwijderen.',
          'Vink eventueel ook “Gegevens uit Chrome wissen” aan om de lokale browsercache op te ruimen.',
        ],
        urls: [
          { label: 'Chrome-apps', url: 'chrome://apps' },
          { label: 'Chrome-sitegegevens', url: 'chrome://settings/content/all' },
        ],
        note: 'Vanuit het geopende Cissos-venster is ⋮ → Cissos verwijderen meestal de snelste manier.',
      },
      {
        id: 'chrome-android',
        heading: 'Google Chrome (Android)',
        steps: [
          'Houd het Cissos-icoon op je beginscherm of in de applijst ingedrukt.',
          'Tik op Verwijderen (of App-info → Verwijderen) en bevestig.',
          'Wil je alleen de browseropslag wissen? Open Chrome → Instellingen → Site-instellingen → Alle sites, zoek Cissos op en kies Wissen.',
        ],
      },
      {
        id: 'edge',
        heading: 'Microsoft Edge',
        steps: [
          'Kopieer de URL hieronder en plak die in een nieuw Edge-tabblad.',
          'Klik bij Cissos op de drie puntjes … en kies Verwijderen.',
          'Vink desgewenst aan dat ook gegevens uit Microsoft Edge worden gewist.',
        ],
        urls: [
          { label: 'Edge-apps', url: 'edge://apps' },
          { label: 'Edge-sitegegevens', url: 'edge://settings/content/all' },
        ],
      },
      {
        id: 'safari-mac',
        heading: 'Safari (macOS)',
        steps: [
          'Klik met rechts op Cissos in het Dock en kies Opties → Verwijder uit Dock.',
          'Open Finder, ga naar Programma’s (of ~/Applications) en sleep Cissos naar de Prullenmand.',
          'Wil je ook sitegegevens wissen? Ga in Safari naar Instellingen → Privacy → Beheer websitegegevens, zoek het lokale adres op en klik op Verwijder.',
        ],
      },
      {
        id: 'safari-ios',
        heading: 'Safari (iPhone & iPad)',
        steps: [
          'Houd het Cissos-icoon op het beginscherm ingedrukt.',
          'Tik op Verwijder app en bevestig met Verwijder.',
          'Optioneel: ga naar Instellingen → Apps → Safari → Geavanceerd → Websitedata om opgeslagen gegevens te wissen.',
        ],
      },
      {
        id: 'brave',
        heading: 'Brave Browser',
        steps: [
          'Kopieer de Brave-URL hieronder en plak die in een nieuw tabblad.',
          'Klik met rechts op Cissos en kies Cissos verwijderen (of via ⋮ → Verwijderen in het app-venster).',
          'Open desgewenst de URL voor sitegegevens om de opgeslagen voorkeuren te wissen.',
        ],
        urls: [
          { label: 'Brave-apps', url: 'brave://apps' },
          { label: 'Brave-sitegegevens', url: 'brave://settings/content/all' },
        ],
      },
      {
        id: 'arc-vivaldi',
        heading: 'Vivaldi & Arc',
        steps: [
          'Plak in Vivaldi de URL hieronder in een nieuw tabblad, klik met rechts op Cissos en kies Verwijderen.',
          'Haal Cissos in Arc weg uit je zijbalk of Dock en wis eventuele sitegegevens via het sloticoon in de adresbalk.',
        ],
        urls: [
          { label: 'Vivaldi-apps', url: 'vivaldi://apps' },
          { label: 'Chromium-apps', url: 'chrome://apps' },
        ],
      },
      {
        id: 'firefox',
        heading: 'Firefox',
        steps: [
          'Op desktop installeert Firefox standaard geen web-apps; verwijder eventueel alleen je bladwijzer of vastgezette tab.',
          'Gebruik je Firefox op Android? Houd de snelkoppeling op het beginscherm ingedrukt en kies Verwijderen.',
          'Gebruik je de extensie “PWAsForFirefox”, open dan de extensie en kies Verwijderen bij Cissos.',
        ],
        urls: [{ label: 'Firefox-privacyinstellingen', url: 'about:preferences#privacy' }],
      },
      {
        id: 'clear-browser-data',
        heading: 'Je echte bestanden blijven veilig',
        paragraphs: [
          'Het verwijderen van de app haalt alleen de snelkoppeling, het app-venster en de browsercache weg. Je eigen markdown-regels, skills, Git-repository en lokale herstelversies op schijf blijven gewoon staan totdat je ze zelf verwijdert.',
        ],
      },
    ],
  },
};

const JA: Record<DocPageId, DocPageContent> = {
  why: {
    id: 'why',
    title: 'Cissosを作った理由',
    subtitle:
      '複数のAIコーディングエージェントを使い分けるほど、指示ファイルはあちこちに散らばり、気づかないうちにズレていきます。Cissosは見えにくいMarkdownコンテキストを「目で見て検証できる仕組み」に変えるために生まれました。',
    updated: UPDATED_DATE.ja,
    sections: [
      {
        id: 'the-blind-spot',
        heading: '課題：散らばって見えなくなったルールとコンテキスト',
        paragraphs: [
          'いまの開発現場では、Claude Code・OpenAI Codex・Gemini Antigravityのように複数のAIエージェントを併用するのが当たり前になりつつあります。しかし、それぞれが参照するグローバルフォルダ、探索順、ファイル名、スキルの配置ルールはバラバラです。',
          '使い続けるうちに、個人のコーディング規約やUIの好み、スキル、プロジェクト固有の指示がローカルフォルダ・クラウドドライブ・多数のリポジトリに散乱していきます。どれが共有でどれが複製なのか、どこに何を書いたのかさえ追えなくなります。',
          '結果として、各セッションで実際に何が読み込まれているのか確認できず、何も保証（アサート）できないまま勘に頼って運用する状態に陥ります。',
        ],
      },
      {
        id: 'silent-failures',
        heading: '裏側で静かに起きているトラブル',
        bullets: [
          '気づかないサイズ制限と切り捨て：OpenAI Codexはプロジェクト指示がバイト上限（既定32 KiB）を超えると後半を静かに切り捨てます。Gemini Antigravityでもファイル上限（24 KB）や総トークン予算（20kトークン）を超えるとルールが参照のみに降格されます。',
          '親ディレクトリの見落としと上書き：エージェントは親フォルダを遡って探索し、@import展開やglob条件付き読み込み、AGENTS.override.mdによる上書きを行います。ホーム直下に忘れたファイルが配下の全リポジトリに影響することもあります。',
          'エージェント間のズレと自動編集の衝突：Claude側だけ更新してもCodexやAntigravityには反映されません。さらにClaude Codeの /memory のようにエージェント自身がファイルを書き換えるため、単純な上書きコピーではメモが消えるかズレ続けます。',
          'クラウド同期とOS差異の落とし穴：iCloud DriveやOneDriveにエージェント設定を置くと、競合コピーの発生、macOS・Windows・Linux間のシンボリックリンク破損、未ダウンロードのクラウドプレースホルダーによる停止が起きやすくなります。',
        ],
      },
      {
        id: 'why-not-dotfiles',
        heading: 'なぜ既存のdotfile管理ツールや生成ツールだけでは足りないのか',
        paragraphs: [
          '一般的なdotfile管理ツールはファイルをそのまま配置するだけで、各エージェントの読み込み優先順位、バイト上限、遅延読み込みスキル、フロントマターの違い、自動メモ保護の境界までは理解できません。',
          'また、一方向のルール生成ツールはファイルを書き出すことはできても、個人ルール・リポジトリ内の実ファイル・未管理の親ファイルを統合し、セッションの実態を検証・アサートする「デバッガー」にはなりません。',
        ],
        note: 'ファイル同期は土台にすぎません。Agent Context Managerの本質は、各エージェントが実際に何を読み込むかを理解し、可視化し、証明することにあります。',
      },
      {
        id: 'three-boundaries',
        heading: '重複とズレを防ぐ3層設計',
        paragraphs: [
          'Cissosはコンテキストの責任範囲を3つに明確に分けることで、チーム開発でも複数OSでも破綻しない構成にしています。',
        ],
        steps: [
          '共有ストア（個人ルール・スキル）：個人のルールとスクリプトやアセットを含むスキルフォルダ一式を1か所で管理します。iCloudなどの特定クラウドを強制せず、ローカル完結または任意のGitリモートで非同期同期できます。',
          'リポジトリ内ファイルはそのまま配置：チームやプロジェクト固有のファイル（AGENTS.md・CLAUDE.md・.claude/rules/・.agents/rules/）は各Gitリポジトリ内に残し、ディスクからライブ読み込みします。ブランチやCIとズレず、macOS・Windows・Linux間でも同一プロジェクトとして認識します。',
          'ローカル検証とロックファイル：生成先ごとにSHA-256ハッシュを記録して改変を検知します。フェンス付きブロックでエージェント自身の追記を守り、コミット前チェックでシークレットや個人パスの混入を防ぎます。',
        ],
      },
      {
        id: 'engineering-values',
        heading: '低メモリ・トークン消費ゼロ・オープンソース設計',
        bullets: [
          'LLMトークン消費ゼロ：探索・差分確認・ハッシュ検証・アサーションはすべてローカルの決定的な処理で行います。読み取り専用のRust製MCPサーバーもコンパクトな構造化データだけを返し、エージェント側のトークン消費を抑えます。',
          '極小フットプリント：単一のRustコアエンジンがCLI・ローカルWeb UI・MCPサーバーを共通駆動します。起動中でも数MBのメモリで動作し、閉じれば常駐ゼロです。',
          '誰でも使えるオープン設計：特定のフォルダ構成やクラウドサービスを押し付けず、macOS・Windows（WSL2含む）・Linuxでそのまま再利用できます。',
        ],
      },
    ],
  },

  privacy: {
    id: 'privacy',
    title: 'プライバシーポリシー',
    subtitle:
      'Cissosはすべてお使いの端末内で動作します。ルールやスキル、プロジェクトファイルが外部へ送信されることはありません。',
    updated: UPDATED_DATE.ja,
    sections: [
      {
        id: 'local-first',
        heading: 'ローカル完結の設計',
        paragraphs: [
          'Cissosはお使いのPC上でローカルサーバーを起動し、Claude Code・OpenAI Codex・Gemini Antigravityのコンテキストファイルを表示・編集・同期します。',
          'アカウント登録、アクセス解析、広告トラッキング、自動クラッシュ送信は一切ありません。自分でGitリモートを設定しない限り、データは端末から外に出ません。',
        ],
      },
      {
        id: 'browser-storage',
        heading: 'ブラウザ内に保存される情報',
        bullets: [
          '表示設定（テーマ、言語、開いているタブ、プロジェクト、プロファイル、検索条件）はブラウザのIndexedDBにのみ保存されます。',
          'アプリを素早く起動できるよう、静的アセットだけがService Workerにキャッシュされます。',
          'APIの応答や認証情報、編集中のファイル本文はService Workerには保存されません。',
          'ローカルネットワーク経由で別端末から開く場合は、セッショントークンでアクセスを保護します。',
        ],
      },
      {
        id: 'backups-history',
        heading: 'ローカル履歴とバックアップ',
        paragraphs: [
          'A4エディタで編集または復元すると、うっかり書き換えても戻せるよう30日間ローカルにスナップショットが保存されます。',
          '未管理ルールの取り込みやエージェント間同期の前にも、バックアップが端末内に残ります。',
        ],
      },
      {
        id: 'optional-git',
        heading: '任意のGitリモート同期',
        paragraphs: [
          '「同期設定」からGitリモートを追加した場合のみ、ご自身で設定したリモートURLと認証情報を使って共有ストアを送受信します。',
          '同期前にファイル内容を確認し、APIキーや個人用トークンを含めないようご注意ください。',
        ],
      },
      {
        id: 'delete-data',
        heading: 'データの削除について',
        paragraphs: [
          'データはすべてローカルにあるため、いつでもご自身で削除できます。アプリの削除やブラウザデータの消去は「アンインストール手順」をご覧ください。',
        ],
      },
    ],
  },

  terms: {
    id: 'terms',
    title: '利用規約',
    subtitle:
      'ローカルファイルやコーディングエージェントとあわせてCissosを安心して使うためのシンプルな条件です。',
    updated: UPDATED_DATE.ja,
    sections: [
      {
        id: 'overview',
        heading: 'ファイルの権利はユーザーにあります',
        paragraphs: [
          'Cissosが読み書きするルール、スキル、Markdown、リポジトリ、Git履歴の所有権はすべてユーザーに帰属します。',
        ],
      },
      {
        id: 'responsibility',
        heading: '変更を適用する前の確認',
        bullets: [
          '共有ストアの反映や既存ルールの取り込みを行う前に、必ず「変更をプレビュー」で内容を確認してください。',
          'Gitリモートを接続する際は、秘密情報や認証トークンがファイルに含まれていないことをご確認ください。',
          'ご自身が管理権限を持つ端末・リポジトリでのみご利用ください。',
        ],
      },
      {
        id: 'local-network',
        heading: 'ローカルネットワーク接続',
        paragraphs: [
          'LAN接続を有効にして起動すると、同じネットワーク上で専用リンクを知っている端末からCissosにアクセスできる場合があります。リンクは信頼できる端末とのみ共有してください。',
        ],
      },
      {
        id: 'availability',
        heading: '現状有姿での提供',
        paragraphs: [
          'Cissosは「現状有姿」で提供されます。バックアップや30日間の履歴機能を備えていますが、各エージェントやブラウザの今後の仕様変更に対する完全な動作保証はできません。',
        ],
      },
      {
        id: 'license',
        heading: '著作権とライセンス',
        paragraphs: [
          'Copyright © 2026 Dennis Juman. Cissos は GNU Affero General Public License v3.0（AGPL-3.0-only）のもとで公開されています。',
          'AGPL-3.0-only の条件に従い、利用・調査・共有・改変が可能です。改変版を配布またはネットワークサービスとして提供する場合は、同じライセンスでソースコードを公開し、本著作権表示を保持する必要があります。',
        ],
      },
      {
        id: 'changes',
        heading: '規約の更新',
        paragraphs: [
          '機能の追加にあわせて本規約を更新する場合があります。最新の更新日はページ上部に表示されます。',
        ],
      },
    ],
  },

  manual: {
    id: 'manual',
    title: '使い方マニュアル',
    subtitle:
      'Claude Code・OpenAI Codex・Gemini Antigravityの設定をひとつの画面でわかりやすく確認・編集・同期するためのガイドです。',
    updated: UPDATED_DATE.ja,
    sections: [
      {
        id: 'getting-started',
        heading: 'はじめかた',
        paragraphs: [
          '上部のメニューから対象プロジェクトとプロファイル（personalやworkなど）を選択します。',
          'ファイルの変更はイベント駆動で自動検知されるため、ポーリングなしで最新状態が反映されます。',
        ],
      },
      {
        id: 'session-flow',
        heading: '読み込みフロー',
        paragraphs: [
          '各エージェントが会話開始時にどのファイルをどれだけ読み込むか、サイズ・推定トークン数・上限超過・共有ストアとの一致状況を一覧で確認できます。',
        ],
        bullets: [
          '項目をクリックすると、デスクトップでは右側に詳細パネル、モバイルではボトムシートが開きます。',
          '「開く」からA4ペーパー形式で本文をそのまま確認・編集できます。',
          '「8件のエラー」や「問題なし」のバッジを押すと、確認項目一覧が開いて対象ファイルへすぐ移動できます。',
        ],
      },
      {
        id: 'parity',
        heading: '差分チェック',
        paragraphs: [
          'エージェントごとにグローバルルールとプロジェクトルールを並べて比較し、不足や外部変更をひと目で把握できます。',
        ],
        steps: [
          'タブから「差分チェック」を開きます。',
          '「変更をプレビュー」で作成・更新・整理されるファイルを確認します。',
          '行単位の比較には各行の「差分」ボタンを使います。',
          '内容に問題がなければ反映を実行します。',
        ],
      },
      {
        id: 'editor-store',
        heading: '共有ストアとA4エディタ',
        paragraphs: [
          '共有ストアではエージェント共通のMarkdownルールを管理できます。新規作成や既存フォルダからの取り込みもGUIで行えます。',
        ],
        bullets: [
          '編集ボタンを押さなくても、開いたA4ページ上をそのまま直接編集できます。',
          '見出し（H1/H2）・太字・斜体・コード・箇条書き・引用ボタンはカーソル位置に連動し、再クリックで解除できます。',
          '入力を少し止めると自動保存され、「履歴」タブに30日間のスナップショットが残ります。',
        ],
      },
      {
        id: 'overlap-graph',
        heading: '重なり分析',
        paragraphs: [
          'UpSetプロットとベン図で、特定のエージェントだけのファイルか複数で共有されているかを視覚的に確認できます。棒や領域をクリックすると下部の一覧が絞り込まれます。',
        ],
      },
      {
        id: 'git-sync',
        heading: '同期・言語・テーマ設定',
        paragraphs: [
          'ヘッダーのステータスボタン（ローカルのみ・同期済みなど）からGitリモート接続や同期を行えます。',
          '右上のメニューから言語（自動・English (US)・Nederlands・日本語）とテーマ（自動・ライト・ダーク）をいつでも切り替えられます。',
        ],
      },
      {
        id: 'pwa-install',
        heading: 'アプリとしてインストール',
        paragraphs: [
          'ブラウザで開いている間はヘッダーに「インストール」ボタンが表示されます。ホーム画面やDockに追加して起動するとボタンは自動で非表示になります。',
          'あとから削除したい場合は、フッターの「アンインストール手順」からブラウザ別の手順と管理URLを確認できます。',
        ],
      },
    ],
  },

  uninstall: {
    id: 'uninstall',
    title: 'アンインストール手順',
    subtitle:
      '主要ブラウザごとのCissosアプリの削除方法と、管理画面のURL・キャッシュ消去手順をまとめました。',
    updated: UPDATED_DATE.ja,
    sections: [
      {
        id: 'chrome-desktop',
        heading: 'Google Chrome（PC）',
        steps: [
          '下のURLをコピーして新しいタブのアドレスバーに貼り付けるか、Cissosアプリウィンドウ右上の「⋮」メニューを開きます。',
          'Cissosを右クリックして「Cissosをアンインストール」を選択します。',
          'キャッシュや設定も消したい場合は「Chromeからデータも消去する」にチェックを入れて確定します。',
        ],
        urls: [
          { label: 'Chromeアプリ一覧', url: 'chrome://apps' },
          { label: 'Chromeサイトデータ', url: 'chrome://settings/content/all' },
        ],
        note: 'アプリウィンドウ内の「⋮」→「Cissosをアンインストール」が一番手軽です。',
      },
      {
        id: 'chrome-android',
        heading: 'Google Chrome（Android）',
        steps: [
          'ホーム画面またはアプリ一覧のCissosアイコンを長押しします。',
          '「アンインストール」（または「アプリ情報」→「アンインストール」）をタップして確定します。',
          'ブラウザ側のデータのみ消す場合は、Chromeの「設定」→「サイトの設定」→「すべてのサイト」から削除できます。',
        ],
      },
      {
        id: 'edge',
        heading: 'Microsoft Edge',
        steps: [
          '下のURLをコピーしてEdgeの新しいタブに貼り付けます。',
          'Cissosの「…」メニューをクリックして「アンインストール」を選びます。',
          '必要に応じて「Microsoft Edgeのデータも消去する」にチェックを入れて確定します。',
        ],
        urls: [
          { label: 'Edgeアプリ一覧', url: 'edge://apps' },
          { label: 'Edgeサイトデータ', url: 'edge://settings/content/all' },
        ],
      },
      {
        id: 'safari-mac',
        heading: 'Safari（macOS）',
        steps: [
          'DockのCissosアイコンを右クリックし、「オプション」→「Dockから削除」を選びます。',
          'Finderで「アプリケーション」（または ~/Applications）を開き、Cissosをゴミ箱へ移動します。',
          'サイトデータも削除する場合は、Safariの「設定」→「プライバシー」→「Webサイトデータを管理」から該当アドレスを削除してください。',
        ],
      },
      {
        id: 'safari-ios',
        heading: 'Safari（iPhone・iPad）',
        steps: [
          'ホーム画面のCissosアイコンを長押しします。',
          '「アプリを削除」→「ホーム画面から削除」をタップします。',
          '保存データも消す場合は、「設定」→「アプリ」→「Safari」→「詳細」→「Webサイトデータ」から削除できます。',
        ],
      },
      {
        id: 'brave',
        heading: 'Brave Browser',
        steps: [
          '下のURLをコピーしてBraveの新しいタブに貼り付けます。',
          'Cissosを右クリックして「Cissosをアンインストール」を選びます（アプリウィンドウ内の「⋮」からも削除できます）。',
          'サイトデータも消去する場合は下のURLを開いて該当項目を削除してください。',
        ],
        urls: [
          { label: 'Braveアプリ一覧', url: 'brave://apps' },
          { label: 'Braveサイトデータ', url: 'brave://settings/content/all' },
        ],
      },
      {
        id: 'arc-vivaldi',
        heading: 'Vivaldi・Arc',
        steps: [
          'Vivaldiでは下のURLを新しいタブに貼り付け、Cissosを右クリックして「アンインストール」を選びます。',
          'ArcではサイドバーやDockからピン留めを外し、アドレスバーの鍵アイコンからサイトデータを削除してください。',
        ],
        urls: [
          { label: 'Vivaldiアプリ一覧', url: 'vivaldi://apps' },
          { label: 'Chromiumアプリ一覧', url: 'chrome://apps' },
        ],
      },
      {
        id: 'firefox',
        heading: 'Firefox',
        steps: [
          'デスクトップ版Firefoxには標準のPWAインストール機能がないため、ブックマークや固定タブの削除のみで完了します。',
          'Android版Firefoxでは、ホーム画面のショートカットを長押しして削除してください。',
          '「PWAsForFirefox」拡張機能を使っている場合は、拡張機能のポップアップからCissosをアンインストールしてください。',
        ],
        urls: [{ label: 'Firefoxプライバシー設定', url: 'about:preferences#privacy' }],
      },
      {
        id: 'clear-browser-data',
        heading: '端末内のファイルはそのまま残ります',
        paragraphs: [
          'ブラウザからアプリを削除しても、消えるのはショートカット・専用ウィンドウ・ブラウザ内キャッシュだけです。ディスク上のルール・スキル・Gitリポジトリ・ローカル履歴は削除されないため安心です。',
        ],
      },
    ],
  },
};

export const DOC_PAGES: Record<ResolvedLocale, Record<DocPageId, DocPageContent>> = {
  'en-US': EN_US,
  nl: NL,
  ja: JA,
};

export const DOC_ORDER: DocPageId[] = ['why', 'manual', 'uninstall', 'privacy', 'terms'];
