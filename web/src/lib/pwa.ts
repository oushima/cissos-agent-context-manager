import type { ThemeMode } from './types';

declare const __CISSOS_BUILD_HASH__: string;

export const CURRENT_BUILD_HASH =
  typeof __CISSOS_BUILD_HASH__ !== 'undefined' ? __CISSOS_BUILD_HASH__ : 'dev';

/**
 * Keep <meta name="theme-color"> synchronized with the active theme so iOS
 * Safari's status bar and bottom toolbar show zero color seam.
 */
export function syncThemeColorMeta(mode: ThemeMode): void {
  const dark =
    mode === 'dark' ||
    (mode === 'auto' && window.matchMedia('(prefers-color-scheme: dark)').matches);
  const color = dark ? '#0A0A0B' : '#FAFAFB';
  document.querySelectorAll('meta[name="theme-color"]').forEach((el) => el.remove());
  const meta = document.createElement('meta');
  meta.name = 'theme-color';
  meta.content = color;
  document.head.appendChild(meta);
}

/**
 * Register the build-hash versioned service worker and check for fresh app
 * updates whenever the PWA opens or returns from background.
 */
export function registerPwaUpdates(onUpdateReady: () => void): () => void {
  if (!('serviceWorker' in navigator) || import.meta.env.VITE_DEMO === 'true') {
    return () => {};
  }
  if (import.meta.env.DEV) {
    // Ensure lingering production service workers never serve stale Vite dev modules.
    navigator.serviceWorker
      .getRegistrations()
      .then((regs) => Promise.all(regs.map((r) => r.unregister())))
      .catch(() => {});
    if ('caches' in window) {
      caches
        .keys()
        .then((keys) =>
          Promise.all(keys.filter((k) => k.startsWith('cissos-static-')).map((k) => caches.delete(k)))
        )
        .catch(() => {});
    }
    return () => {};
  }

  let notified = false;
  const notify = () => {
    if (!notified) {
      notified = true;
      onUpdateReady();
    }
  };

  navigator.serviceWorker
    .register('/sw.js', { updateViaCache: 'none' })
    .then((reg) => {
      if (reg.waiting) notify();
      reg.addEventListener('updatefound', () => {
        const next = reg.installing;
        if (!next) return;
        next.addEventListener('statechange', () => {
          if (next.state === 'installed' && navigator.serviceWorker.controller) {
            notify();
          }
        });
      });
    })
    .catch(() => {
      // Ignore registration failures in restricted browser contexts.
    });

  const checkVersion = async () => {
    try {
      const res = await fetch('/version.json', { cache: 'no-store' });
      if (!res.ok) return;
      const data = (await res.json()) as { build_hash?: string };
      if (data.build_hash && data.build_hash !== CURRENT_BUILD_HASH) {
        const reg = await navigator.serviceWorker.getRegistration();
        await reg?.update();
        notify();
      }
    } catch {
      // Offline — ignore.
    }
  };

  const onVisible = () => {
    if (document.visibilityState === 'visible') {
      void checkVersion();
    }
  };
  document.addEventListener('visibilitychange', onVisible);
  void checkVersion();

  return () => {
    document.removeEventListener('visibilitychange', onVisible);
  };
}

export async function applyPwaUpdate(): Promise<void> {
  try {
    const reg = await navigator.serviceWorker.getRegistration();
    reg?.waiting?.postMessage('SKIP_WAITING');
    const keys = await caches.keys();
    await Promise.all(keys.filter((k) => k.startsWith('cissos-static-')).map((k) => caches.delete(k)));
  } catch {
    // Proceed to reload regardless.
  }
  window.location.reload();
}
