<script lang="ts">
  import { Compass, Download, Globe, Monitor, Share, Smartphone, Trash2 } from '@lucide/svelte';
  import ActionSheet from './ActionSheet.svelte';
  import { t } from '../lib/i18n.svelte';

  interface Props {
    open: boolean;
    canPrompt: boolean;
    onInstall: () => void;
    onOpenUninstall: () => void;
    onClose: () => void;
  }

  let { open, canPrompt, onInstall, onOpenUninstall, onClose }: Props = $props();

  const isIos = $derived(
    typeof navigator !== 'undefined' &&
      (/iPad|iPhone|iPod/.test(navigator.userAgent) ||
        (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1))
  );
  const isMacSafari = $derived(
    typeof navigator !== 'undefined' &&
      /Macintosh/.test(navigator.userAgent) &&
      /Safari/.test(navigator.userAgent) &&
      !/Chrome|Chromium|Edg|OPR|Brave|Firefox/.test(navigator.userAgent)
  );
  const isFirefox = $derived(
    typeof navigator !== 'undefined' && /Firefox/i.test(navigator.userAgent) && !/Seamonkey/i.test(navigator.userAgent)
  );
</script>

<ActionSheet
  {open}
  title={t('pwa.sheetTitle')}
  subtitle={t('pwa.sheetSubtitle')}
  maxWidthClass="md:max-w-[34rem]"
  {onClose}
>
  <div class="surface-soft p-4 flex items-center gap-3.5">
    <img
      src="/cissos-icon-192.png"
      alt="Cissos"
      class="w-14 h-14 rounded-[14px] shrink-0 block border border-[var(--border)] bg-white shadow-sm"
      width="56"
      height="56"
    />
    <div class="min-w-0">
      <div class="font-display font-bold text-[18px] leading-tight text-[var(--text-primary)]">Cissos</div>
      <div class="text-[13.5px] text-[var(--text-secondary)] mt-0.5 truncate">{t('footer.localBadge')}</div>
    </div>
  </div>

  {#if canPrompt}
    <div class="surface-soft p-4 flex items-start gap-3 border-[var(--accent)] bg-[var(--accent-soft)]">
      <Download size={19} strokeWidth={1.9} style="color: var(--accent);" class="shrink-0 mt-0.5" />
      <p class="text-[14.5px] text-[var(--text-primary)] m-0 leading-relaxed">
        {t('pwa.nativePromptBody')}
      </p>
    </div>
  {:else if isIos}
    <div class="surface-soft p-4 space-y-3">
      <div class="flex items-center gap-2.5 font-semibold text-[15.5px]">
        <Smartphone size={18} strokeWidth={1.9} style="color: var(--accent);" />
        {t('pwa.iosTitle')}
      </div>
      <ol class="m-0 pl-5 space-y-2 text-[14.5px] text-[var(--text-secondary)] leading-relaxed">
        <li>{t('pwa.iosStep1')}</li>
        <li>{t('pwa.iosStep2')}</li>
        <li>{t('pwa.iosStep3')}</li>
      </ol>
      <div class="pt-1 flex items-center gap-2 text-[13px] text-[var(--text-muted)]">
        <Share size={15} strokeWidth={2} class="shrink-0" />
        <span>Safari → Share → Add to Home Screen</span>
      </div>
    </div>
  {:else if isMacSafari}
    <div class="surface-soft p-4 space-y-3">
      <div class="flex items-center gap-2.5 font-semibold text-[15.5px]">
        <Compass size={18} strokeWidth={1.9} style="color: var(--accent);" />
        {t('pwa.macSafariTitle')}
      </div>
      <ol class="m-0 pl-5 space-y-2 text-[14.5px] text-[var(--text-secondary)] leading-relaxed">
        <li>{t('pwa.macSafariStep1')}</li>
        <li>{t('pwa.macSafariStep2')}</li>
      </ol>
    </div>
  {:else if isFirefox}
    <div class="surface-soft p-4 space-y-3">
      <div class="flex items-center gap-2.5 font-semibold text-[15.5px]">
        <Globe size={18} strokeWidth={1.9} style="color: var(--accent);" />
        {t('pwa.firefoxTitle')}
      </div>
      <ul class="m-0 pl-5 space-y-2 text-[14.5px] text-[var(--text-secondary)] leading-relaxed">
        <li>{t('pwa.firefoxStep1')}</li>
        <li>{t('pwa.firefoxStep2')}</li>
      </ul>
    </div>
  {:else}
    <div class="surface-soft p-4 space-y-3">
      <div class="flex items-center gap-2.5 font-semibold text-[15.5px]">
        <Monitor size={18} strokeWidth={1.9} style="color: var(--accent);" />
        {t('pwa.desktopOtherTitle')}
      </div>
      <ol class="m-0 pl-5 space-y-2 text-[14.5px] text-[var(--text-secondary)] leading-relaxed">
        <li>{t('pwa.desktopOtherStep1')}</li>
        <li>{t('pwa.desktopOtherStep2')}</li>
      </ol>
    </div>
  {/if}

  {#snippet footer()}
    <button
      type="button"
      class="btn"
      onclick={() => {
        onClose();
        onOpenUninstall();
      }}
    >
      <Trash2 size={16} strokeWidth={1.9} />
      {t('pwa.uninstallLink')}
    </button>
      {#if canPrompt}
      <button type="button" class="btn btn-primary" onclick={onInstall}>
        <Download size={17} strokeWidth={1.9} />
        {t('pwa.installNow')}
      </button>
    {:else}
      <button type="button" class="btn btn-primary" onclick={onClose}>
        {t('common.close')}
      </button>
    {/if}
  {/snippet}
</ActionSheet>
