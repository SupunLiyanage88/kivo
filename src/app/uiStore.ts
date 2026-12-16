import { create } from 'zustand';

export type ThemePref = 'system' | 'dark' | 'light';
export type AccentPref = 'blue' | 'teal' | 'violet';

export interface UiPrefs {
  theme: ThemePref;
  accent: AccentPref;
  reducedMotion: boolean;
  sidebarWidth: number;
}

export const SIDEBAR_MIN = 180;
export const SIDEBAR_MAX = 320;
export const SIDEBAR_DEFAULT = 220;
export const SIDEBAR_STEP = 8;

const STORAGE_KEY = 'kivo.ui.prefs';

export const DEFAULT_PREFS: UiPrefs = {
  theme: 'dark',
  accent: 'blue',
  reducedMotion: false,
  sidebarWidth: SIDEBAR_DEFAULT,
};

function clampWidth(value: unknown): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) return SIDEBAR_DEFAULT;
  return Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Math.round(value)));
}

export function normalizePrefs(raw: unknown): UiPrefs {
  const source = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>;
  const theme =
    source.theme === 'system' || source.theme === 'light' || source.theme === 'dark'
      ? source.theme
      : DEFAULT_PREFS.theme;
  const accent =
    source.accent === 'teal' || source.accent === 'violet' || source.accent === 'blue'
      ? source.accent
      : DEFAULT_PREFS.accent;
  return {
    theme,
    accent,
    reducedMotion: source.reducedMotion === true,
    sidebarWidth: clampWidth(source.sidebarWidth),
  };
}

export function loadUiPrefs(): UiPrefs {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_PREFS;
    return normalizePrefs(JSON.parse(raw));
  } catch {
    return DEFAULT_PREFS;
  }
}

function persist(prefs: UiPrefs): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Local storage may be unavailable; preferences stay in memory for this session.
  }
}

export function applyUiPrefs(prefs: UiPrefs): void {
  const root = document.documentElement;
  root.dataset.theme = prefs.theme;
  root.dataset.accent = prefs.accent;
  root.dataset.reducedMotion = prefs.reducedMotion ? 'true' : 'false';
}

interface UiStore extends UiPrefs {
  setTheme: (theme: ThemePref) => void;
  setAccent: (accent: AccentPref) => void;
  setReducedMotion: (enabled: boolean) => void;
  setSidebarWidth: (width: number) => void;
  resetPrefs: () => void;
}

function update(patch: Partial<UiPrefs>): void {
  useUiStore.setState((state) => {
    const next = normalizePrefs({ ...state, ...patch });
    persist(next);
    applyUiPrefs(next);
    return next;
  });
}

export const useUiStore = create<UiStore>()((set) => ({
  ...DEFAULT_PREFS,
  setTheme: (theme) => update({ theme }),
  setAccent: (accent) => update({ accent }),
  setReducedMotion: (reducedMotion) => update({ reducedMotion }),
  setSidebarWidth: (sidebarWidth) => update({ sidebarWidth: clampWidth(sidebarWidth) }),
  resetPrefs: () => {
    persist(DEFAULT_PREFS);
    applyUiPrefs(DEFAULT_PREFS);
    set({ ...DEFAULT_PREFS });
  },
}));
