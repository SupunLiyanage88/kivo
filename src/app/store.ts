import { create } from 'zustand';
import * as ipc from '../services/ipc';
import { IpcError, newRequestId } from '../services/ipc';
import type {
  Context,
  Problem,
  Project,
  RecoveryState,
  SwitchResponse,
  Topic,
  WorkspaceDto,
} from '../services/types';

export type Route =
  | { kind: 'home' }
  | { kind: 'projects' }
  | { kind: 'project'; id: string }
  | { kind: 'trash' }
  | { kind: 'settings' };

export type BootStatus =
  | { status: 'loading' }
  | { status: 'error'; problem: Problem }
  | { status: 'firstRun' }
  | { status: 'welcome' }
  | { status: 'recovery'; recovery: RecoveryState }
  | { status: 'ready' };

export type ProjectFormState = { mode: 'create' } | { mode: 'edit'; id: string };
export type TopicFormState = { mode: 'create' } | { mode: 'edit'; id: string };
export type ArchiveFilter = 'active' | 'archived' | 'all';

export interface UndoAction {
  label: string;
  run: () => Promise<void>;
}

export interface ProjectDraft {
  id?: string;
  name: string;
  description: string;
  topicId: string | null;
  tags: string[];
}

export interface TopicDraft {
  id?: string;
  name: string;
  description: string;
  colorToken: string | null;
}

export function problemOf(error: unknown): Problem {
  if (error instanceof IpcError) return error.problem;
  if (
    typeof error === 'object' &&
    error !== null &&
    'code' in error &&
    'message' in error &&
    'correlationId' in error
  ) {
    return error as Problem;
  }
  return {
    code: 'UNAVAILABLE',
    retryable: true,
    correlationId: 'renderer',
    message: 'Something went wrong. Try again.',
  };
}

function parseStringArray(raw: string | null): string[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((item): item is string => typeof item === 'string');
  } catch {
    return [];
  }
}

function serializeRoute(route: Route): string {
  return route.kind === 'project' ? `project:${route.id}` : route.kind;
}

export function parseRoute(raw: string | null, projects: Project[]): Route {
  if (!raw) return { kind: 'home' };
  if (raw === 'home' || raw === 'projects' || raw === 'trash' || raw === 'settings') {
    return { kind: raw };
  }
  if (raw.startsWith('project:')) {
    const id = raw.slice('project:'.length);
    if (projects.some((project) => project.id === id)) return { kind: 'project', id };
  }
  return { kind: 'home' };
}

async function persistSetting(context: Context | null, key: string, value: string): Promise<void> {
  if (!context) return;
  try {
    await ipc.settingsSet(context, key, value);
  } catch {
    // Device preferences are best-effort; the session keeps working in memory.
  }
}

export interface AppStore {
  boot: BootStatus;
  workspaces: WorkspaceDto[];
  context: Context | null;
  buildVersion: string;
  topics: Topic[];
  projects: Project[];
  trash: Project[];
  recentIds: string[];
  pinnedIds: string[];
  route: Route;
  expandedTopics: Record<string, boolean>;
  archiveFilter: ArchiveFilter;
  filterText: string;
  sidebarOpen: boolean;
  paletteOpen: boolean;
  projectForm: ProjectFormState | null;
  topicForm: TopicFormState | null;
  headingFocusTick: number;
  loadingWorkspace: boolean;
  statusText: string;
  undo: UndoAction | null;
  lastError: Problem | null;

  init: () => Promise<void>;
  createWorkspace: (grantId: string, name: string) => Promise<void>;
  switchWorkspace: (id: string) => Promise<void>;
  retryWorkspace: (id: string) => Promise<void>;
  relinkWorkspace: (id: string, grantId: string) => Promise<void>;
  showWelcome: () => void;
  cancelWelcome: () => void;
  refresh: () => Promise<void>;
  saveProject: (draft: ProjectDraft) => Promise<Project>;
  archiveProject: (id: string, archived: boolean) => Promise<void>;
  trashProject: (id: string) => Promise<void>;
  restoreProject: (id: string, newName?: string) => Promise<Project>;
  saveTopic: (draft: TopicDraft) => Promise<Topic>;
  trashTopic: (id: string) => Promise<void>;
  restoreTopic: (id: string, revision?: number) => Promise<void>;
  openProject: (id: string) => Promise<void>;
  setRoute: (route: Route) => void;
  togglePin: (id: string) => Promise<void>;
  toggleTopic: (id: string) => void;
  setArchiveFilter: (filter: ArchiveFilter) => void;
  setFilterText: (text: string) => void;
  openProjectForm: (state: ProjectFormState | null) => void;
  openTopicForm: (state: TopicFormState | null) => void;
  setPaletteOpen: (open: boolean) => void;
  setSidebarOpen: (open: boolean) => void;
  setLastError: (problem: Problem | null) => void;
  dismissUndo: () => void;
  runUndo: () => Promise<void>;
}

interface WorkspaceData {
  topics: Topic[];
  projects: Project[];
  trash: Project[];
  route: Route;
  pinnedIds: string[];
  recentIds: string[];
}

async function loadWorkspaceData(context: Context): Promise<WorkspaceData> {
  const [topics, all, trash, routeRaw, pinsRaw, recentRaw] = await Promise.all([
    ipc.topicList(context),
    ipc.projectList(context, { status: 'all' }),
    ipc.projectListTrash(context),
    ipc.settingsGet(context, 'ui.activeRoute').catch(() => null),
    ipc.settingsGet(context, 'pins').catch(() => null),
    ipc.settingsGet(context, 'recentProjects').catch(() => null),
  ]);
  const ids = new Set(all.items.map((project) => project.id));
  return {
    topics,
    projects: all.items,
    trash: trash.items,
    route: parseRoute(routeRaw, all.items),
    pinnedIds: parseStringArray(pinsRaw).filter((id) => ids.has(id)),
    recentIds: parseStringArray(recentRaw).filter((id) => ids.has(id)),
  };
}

export const useAppStore = create<AppStore>()((set, get) => {
  async function applySwitch(response: SwitchResponse): Promise<void> {
    set({
      workspaces: response.workspaces,
      context: response.context,
      projectForm: null,
      topicForm: null,
      paletteOpen: false,
      lastError: null,
      undo: null,
      sidebarOpen: false,
    });
    const context = response.context;
    if (context) {
      set({ boot: { status: 'ready' }, loadingWorkspace: true });
      try {
        const data = await loadWorkspaceData(context);
        const current = get().context;
        if (!current || current.generation !== context.generation || current.workspaceId !== context.workspaceId) {
          return;
        }
        set({ ...data, loadingWorkspace: false, statusText: 'Saved' });
      } catch (error) {
        const problem = problemOf(error);
        set({ loadingWorkspace: false, boot: { status: 'error', problem } });
      }
    } else if (response.recovery) {
      set({
        boot: { status: 'recovery', recovery: response.recovery },
        topics: [],
        projects: [],
        trash: [],
        recentIds: [],
        pinnedIds: [],
        route: { kind: 'home' },
        loadingWorkspace: false,
      });
    } else {
      set({
        boot: { status: response.workspaces.length === 0 ? 'firstRun' : 'welcome' },
        topics: [],
        projects: [],
        trash: [],
        recentIds: [],
        pinnedIds: [],
        route: { kind: 'home' },
        loadingWorkspace: false,
      });
    }
  }

  return {
    boot: { status: 'loading' },
    workspaces: [],
    context: null,
    buildVersion: '',
    topics: [],
    projects: [],
    trash: [],
    recentIds: [],
    pinnedIds: [],
    route: { kind: 'home' },
    expandedTopics: {},
    archiveFilter: 'active',
    filterText: '',
    sidebarOpen: false,
    paletteOpen: false,
    projectForm: null,
    topicForm: null,
    headingFocusTick: 0,
    loadingWorkspace: false,
    statusText: 'Ready',
    undo: null,
    lastError: null,

    init: async () => {
      set({ boot: { status: 'loading' }, lastError: null });
      try {
        const response = await ipc.bootOffline();
        set({ workspaces: response.workspaces, buildVersion: response.buildVersion });
        if (response.context) {
          await applySwitch({
            workspaces: response.workspaces,
            activeId: response.activeId,
            generation: response.generation,
            context: response.context,
            recovery: response.recovery,
          });
        } else if (response.recovery) {
          set({ boot: { status: 'recovery', recovery: response.recovery }, context: null });
        } else if (response.workspaces.length === 0) {
          set({ boot: { status: 'firstRun' }, context: null });
        } else {
          set({ boot: { status: 'welcome' }, context: null });
        }
      } catch (error) {
        set({ boot: { status: 'error', problem: problemOf(error) } });
      }
    },

    createWorkspace: async (grantId, name) => {
      const response = await ipc.workspaceCreate({ grantId, name });
      set({ workspaces: response.workspaces });
      await applySwitch(response);
    },

    switchWorkspace: async (id) => {
      const response = await ipc.workspaceSwitch(id);
      await applySwitch(response);
    },

    retryWorkspace: async (id) => {
      const response = await ipc.workspaceRetry(id);
      await applySwitch(response);
    },

    relinkWorkspace: async (id, grantId) => {
      const response = await ipc.workspaceRelink(id, grantId);
      await applySwitch(response);
    },

    showWelcome: () => {
      set((state) => ({
        boot: { status: state.workspaces.length === 0 ? 'firstRun' : 'welcome' },
        projectForm: null,
        paletteOpen: false,
      }));
    },

    cancelWelcome: () => {
      if (get().context) {
        set({ boot: { status: 'ready' } });
      }
    },

    refresh: async () => {
      const context = get().context;
      if (!context) return;
      const [topics, all, trash] = await Promise.all([
        ipc.topicList(context),
        ipc.projectList(context, { status: 'all' }),
        ipc.projectListTrash(context),
      ]);
      const current = get().context;
      if (!current || current.generation !== context.generation || current.workspaceId !== context.workspaceId) {
        return;
      }
      const ids = new Set(all.items.map((project) => project.id));
      const state = get();
      let route = state.route;
      if (route.kind === 'project' && !ids.has(route.id)) {
        route = { kind: 'projects' };
        void persistSetting(context, 'ui.activeRoute', 'projects');
      }
      set({
        topics,
        projects: all.items,
        trash: trash.items,
        route,
        pinnedIds: state.pinnedIds.filter((id) => ids.has(id)),
        recentIds: state.recentIds.filter((id) => ids.has(id)),
      });
    },

    saveProject: async (draft) => {
      const state = get();
      const context = state.context;
      if (!context) {
        throw new IpcError({
          code: 'UNAVAILABLE',
          retryable: true,
          correlationId: 'renderer',
          message: 'No workspace is open.',
        });
      }
      const existing = draft.id ? state.projects.find((project) => project.id === draft.id) : undefined;
      if (draft.id && !existing) {
        throw new IpcError({
          code: 'MISSING',
          retryable: false,
          correlationId: 'renderer',
          message: 'That project no longer exists. Reload the list.',
        });
      }
      const saved = await ipc.projectSave(
        {
          context,
          requestId: newRequestId(),
          expectedRevision: existing ? existing.revision : 0,
        },
        {
          id: draft.id ?? null,
          name: draft.name,
          description: draft.description,
          topicId: draft.topicId,
          tags: draft.tags,
        },
      );
      await get().refresh();
      const route: Route = { kind: 'project', id: saved.id };
      set((prev) => ({
        projectForm: null,
        route,
        statusText: 'Saved',
        headingFocusTick: prev.headingFocusTick + 1,
      }));
      void persistSetting(context, 'ui.activeRoute', serializeRoute(route));
      return saved;
    },

    archiveProject: async (id, archived) => {
      const state = get();
      const context = state.context;
      const existing = state.projects.find((project) => project.id === id);
      if (!context || !existing) return;
      try {
        const saved = await ipc.projectArchive(
          { context, requestId: newRequestId(), expectedRevision: existing.revision },
          id,
          archived,
        );
        await get().refresh();
        set({
          statusText: 'Saved',
          undo: {
            label: archived ? `Archived “${saved.name}”.` : `Unarchived “${saved.name}”.`,
            run: async () => {
              await get().archiveProject(saved.id, !archived);
            },
          },
        });
      } catch (error) {
        set({ lastError: problemOf(error) });
      }
    },

    trashProject: async (id) => {
      const state = get();
      const context = state.context;
      const existing = state.projects.find((project) => project.id === id);
      if (!context || !existing) return;
      const wasViewing = state.route.kind === 'project' && state.route.id === id;
      const saved = await ipc.projectTrash(
        { context, requestId: newRequestId(), expectedRevision: existing.revision },
        id,
      );
      await get().refresh();
      if (wasViewing) {
        set({ route: { kind: 'home' } });
        void persistSetting(context, 'ui.activeRoute', 'home');
      }
      set({
        statusText: 'Saved',
        undo: {
          label: `Moved “${saved.name}” to Trash. You can restore it.`,
          run: async () => {
            await get().restoreProject(saved.id);
          },
        },
      });
    },

    restoreProject: async (id, newName) => {
      const state = get();
      const context = state.context;
      if (!context) {
        throw new IpcError({
          code: 'UNAVAILABLE',
          retryable: true,
          correlationId: 'renderer',
          message: 'No workspace is open.',
        });
      }
      const trashed = state.trash.find((project) => project.id === id);
      if (!trashed) {
        throw new IpcError({
          code: 'MISSING',
          retryable: false,
          correlationId: 'renderer',
          message: 'That project is no longer in Trash. Reload the list.',
        });
      }
      const saved = await ipc.projectRestore(
        { context, requestId: newRequestId(), expectedRevision: trashed.revision },
        id,
        newName,
      );
      await get().refresh();
      const route: Route = { kind: 'project', id: saved.id };
      set((prev) => ({
        route,
        undo: null,
        statusText: 'Saved',
        headingFocusTick: prev.headingFocusTick + 1,
      }));
      void persistSetting(context, 'ui.activeRoute', serializeRoute(route));
      return saved;
    },

    saveTopic: async (draft) => {
      const state = get();
      const context = state.context;
      if (!context) {
        throw new IpcError({
          code: 'UNAVAILABLE',
          retryable: true,
          correlationId: 'renderer',
          message: 'No workspace is open.',
        });
      }
      const existing = draft.id ? state.topics.find((topic) => topic.id === draft.id) : undefined;
      if (draft.id && !existing) {
        throw new IpcError({
          code: 'MISSING',
          retryable: false,
          correlationId: 'renderer',
          message: 'That topic no longer exists. Reload the list.',
        });
      }
      const saved = await ipc.topicSave(
        {
          context,
          requestId: newRequestId(),
          expectedRevision: existing ? existing.revision : 0,
        },
        {
          id: draft.id ?? null,
          name: draft.name,
          description: draft.description,
          colorToken: draft.colorToken,
        },
      );
      await get().refresh();
      set({ topicForm: null, statusText: 'Saved' });
      return saved;
    },

    trashTopic: async (id) => {
      const state = get();
      const context = state.context;
      const existing = state.topics.find((topic) => topic.id === id);
      if (!context || !existing) return;
      const saved = await ipc.topicTrash(
        { context, requestId: newRequestId(), expectedRevision: existing.revision },
        id,
      );
      await get().refresh();
      set({
        statusText: 'Saved',
        undo: {
          label: `Moved topic “${saved.name}” to Trash. Its projects are kept.`,
          run: async () => {
            await get().restoreTopic(saved.id, saved.revision);
          },
        },
      });
    },

    restoreTopic: async (id, revision) => {
      const state = get();
      const context = state.context;
      if (!context) return;
      const expected = revision ?? 2;
      await ipc.topicRestore(
        { context, requestId: newRequestId(), expectedRevision: expected },
        id,
      );
      await get().refresh();
      set({ statusText: 'Saved', undo: null });
    },

    openProject: async (id) => {
      const state = get();
      const context = state.context;
      const route: Route = { kind: 'project', id };
      set({ route, paletteOpen: false, sidebarOpen: false });
      void persistSetting(context, 'ui.activeRoute', serializeRoute(route));
      if (!context) return;
      try {
        const recent = await ipc.projectTouch(context, id);
        const current = get().context;
        if (current && current.generation === context.generation) {
          set({ recentIds: recent });
        }
      } catch {
        // The recent list is a device preference; opening still succeeds.
      }
    },

    setRoute: (route) => {
      const context = get().context;
      set({ route, paletteOpen: false, sidebarOpen: false });
      void persistSetting(context, 'ui.activeRoute', serializeRoute(route));
    },

    togglePin: async (id) => {
      const state = get();
      const has = state.pinnedIds.includes(id);
      const next = has ? state.pinnedIds.filter((existing) => existing !== id) : [...state.pinnedIds, id];
      set({ pinnedIds: next });
      await persistSetting(state.context, 'pins', JSON.stringify(next));
    },

    toggleTopic: (id) => {
      set((state) => ({
        expandedTopics: { ...state.expandedTopics, [id]: !state.expandedTopics[id] },
      }));
    },

    setArchiveFilter: (filter) => set({ archiveFilter: filter }),
    setFilterText: (text) => set({ filterText: text }),
    openProjectForm: (form) => set({ projectForm: form }),
    openTopicForm: (form) => set({ topicForm: form }),
    setPaletteOpen: (open) => set({ paletteOpen: open }),
    setSidebarOpen: (open) => set({ sidebarOpen: open }),
    setLastError: (problem) => set({ lastError: problem }),

    dismissUndo: () => set({ undo: null }),

    runUndo: async () => {
      const undo = get().undo;
      if (!undo) return;
      set({ undo: null });
      try {
        await undo.run();
      } catch (error) {
        const problem = problemOf(error);
        set({ lastError: problem });
        if (problem.code === 'CONFLICT') {
          get().setRoute({ kind: 'trash' });
        }
      }
    },
  };
});
