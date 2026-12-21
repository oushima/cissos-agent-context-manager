//! Event-driven live update subscription via Server-Sent Events (`GET /api/events`).
//! Zero polling: the backend pushes only when OS filesystem watchers report a
//! change in the project, central store, config dir, or agent homes.

import { IS_DEMO } from './demoData';

export function subscribeContextEvents(
  projectPath: string,
  onChange: () => void,
  onStatus?: (connected: boolean) => void
): () => void {
  if (IS_DEMO) {
    onStatus?.(true);
    return () => {};
  }
  if (!projectPath || typeof EventSource === 'undefined') {
    return () => {};
  }

  const qs = new URLSearchParams({ project: projectPath });
  const source = new EventSource(`/api/events?${qs.toString()}`, {
    withCredentials: true,
  });

  source.addEventListener('open', () => onStatus?.(true));
  source.addEventListener('change', () => onChange());
  source.addEventListener('error', () => onStatus?.(false));

  const onVisible = () => {
    if (document.visibilityState === 'visible') {
      onChange();
    }
  };
  const onOnline = () => onChange();

  document.addEventListener('visibilitychange', onVisible);
  window.addEventListener('online', onOnline);

  return () => {
    source.close();
    document.removeEventListener('visibilitychange', onVisible);
    window.removeEventListener('online', onOnline);
  };
}
