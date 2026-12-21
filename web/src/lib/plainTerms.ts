// Locale-aware plain-language labels and tooltips for internal context-manager terms.
// Exact technical identifiers stay visible in tooltips.
import { t, type MessageKey } from './i18n.svelte';

export interface TermInfo {
  label: string;
  description: string;
}

const LOAD_KEYS = ['always_on', 'metadata_only', 'truncated', 'demoted_to_pointer', 'shadowed', 'on_demand'];
const SYNC_KEYS = ['verified', 'unmanaged', 'drifted', 'missing', 'cloud_placeholder'];
const ORIGIN_KEYS = ['central_managed', 'unmanaged', 'project'];

export function loadModeInfo(mode: string): TermInfo {
  if (LOAD_KEYS.includes(mode)) {
    return {
      label: t(`term.load.${mode}` as MessageKey),
      description: t(`term.load.${mode}.desc` as MessageKey),
    };
  }
  return { label: mode.replace(/_/g, ' '), description: mode };
}

export function syncStateInfo(state: string): TermInfo {
  if (SYNC_KEYS.includes(state)) {
    return {
      label: t(`term.sync.${state}` as MessageKey),
      description: t(`term.sync.${state}.desc` as MessageKey),
    };
  }
  return { label: state.replace(/_/g, ' '), description: state };
}

export function originInfo(origin: string): TermInfo {
  if (ORIGIN_KEYS.includes(origin)) {
    return {
      label: t(`term.origin.${origin}` as MessageKey),
      description: t(`term.origin.${origin}.desc` as MessageKey),
    };
  }
  return { label: origin.replace(/_/g, ' '), description: origin };
}
