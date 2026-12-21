// Plain-English labels and tooltips for internal context-manager terms.
// Keeps the exact technical term available in tooltips while making the UI self-explanatory.

export interface TermInfo {
  label: string;
  description: string;
}

const LOAD_MODES: Record<string, TermInfo> = {
  always_on: {
    label: 'Always loaded',
    description: 'Read in full at the start of every conversation (always_on)',
  },
  metadata_only: {
    label: 'Summary only',
    description: 'Only the name and short description are loaded until needed (metadata_only)',
  },
  truncated: {
    label: 'Cut off',
    description: 'Exceeded the agent size limit, so part of this file was skipped (truncated)',
  },
  demoted_to_pointer: {
    label: 'Link only',
    description: 'Only the file path is loaded; the agent reads it on demand (demoted_to_pointer)',
  },
  shadowed: {
    label: 'Overridden',
    description: 'Hidden by a higher-priority file with the same name (shadowed)',
  },
  on_demand: {
    label: 'On demand',
    description: 'Loaded only when relevant to your task (on_demand)',
  },
};

const SYNC_STATES: Record<string, TermInfo> = {
  verified: {
    label: 'In sync',
    description: 'Matches your central Cissos store exactly (verified)',
  },
  unmanaged: {
    label: 'Not managed',
    description: 'Lives only in this agent folder; not tracked by Cissos yet (unmanaged)',
  },
  drifted: {
    label: 'Modified',
    description: 'Edited outside Cissos since the last sync (drifted)',
  },
  missing: {
    label: 'Missing',
    description: 'Expected file was not found on disk (missing)',
  },
  cloud_placeholder: {
    label: 'Cloud only',
    description: 'Waiting to be downloaded locally by iCloud or cloud storage (cloud_placeholder)',
  },
};

const ORIGINS: Record<string, TermInfo> = {
  central_managed: {
    label: 'Managed by Cissos',
    description: 'Synced from your central store (central_managed)',
  },
  unmanaged: {
    label: 'Local file',
    description: 'Stored directly in this agent folder (unmanaged)',
  },
  project: {
    label: 'Project file',
    description: 'Checked inside this repository (project)',
  },
};

export function loadModeInfo(mode: string): TermInfo {
  return LOAD_MODES[mode] ?? { label: mode.replace(/_/g, ' '), description: mode };
}

export function syncStateInfo(state: string): TermInfo {
  return SYNC_STATES[state] ?? { label: state.replace(/_/g, ' '), description: state };
}

export function originInfo(origin: string): TermInfo {
  return ORIGINS[origin] ?? { label: origin.replace(/_/g, ' '), description: origin };
}
