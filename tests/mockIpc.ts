import { setTransport } from '../src/services/ipc';
import type {
  BootResponse,
  Context,
  Page,
  Problem,
  Project,
  RecoveryState,
  SwitchResponse,
  Topic,
  WorkspaceDto,
} from '../src/services/types';

const NOW = '2026-12-16T10:00:00.000Z';

function validation(field: string, message: string): Problem {
  return { code: 'VALIDATION', retryable: false, correlationId: 'mock-diag', field, message };
}

function conflict(field: string, message: string): Problem {
  return { code: 'CONFLICT', retryable: false, correlationId: 'mock-diag', field, message };
}

function missing(message: string): Problem {
  return { code: 'MISSING', retryable: false, correlationId: 'mock-diag', message };
}

function normalizeName(raw: string): string {
  return raw.trim().normalize('NFC').toLowerCase();
}

export interface MockOptions {
  recovery?: RecoveryState | null;
  buildVersion?: string;
}

interface WriteArgs {
  context: Context;
  requestId: string;
  expectedRevision: number;
}

/**
 * In-memory mock of the Rust command surface. It mirrors the validation and conflict
 * behavior that the real backend enforces, so UI flows can be tested deterministically.
 */
export function createMockBackend(options: MockOptions = {}) {
  const workspace: WorkspaceDto = {
    id: 'ws-1',
    name: 'Personal',
    root: 'C:\\Users\\test\\Documents\\Kivo\\Personal',
    createdAt: NOW,
  };
  let workspaces: WorkspaceDto[] = [workspace];
  let generation = 1;
  let context: Context | null = options.recovery ? null : { workspaceId: 'ws-1', generation };
  let projects: Project[] = [];
  let trash: Project[] = [];
  let topics: Topic[] = [];
  let settings = new Map<string, string>();
  let counter = 0;
  const calls: { command: string; input: unknown }[] = [];

  const fail = (problem: Problem): never => {
    throw problem;
  };

  const nextId = (prefix: string) => `${prefix}-${++counter}`;

  function ensureContext(raw: unknown): Context {
    const ctx = raw as Context | undefined;
    if (
      !ctx ||
      !context ||
      ctx.generation !== generation ||
      ctx.workspaceId !== context.workspaceId
    ) {
      fail({
        code: 'UNAVAILABLE',
        retryable: true,
        correlationId: 'mock-diag',
        message: 'The workspace session changed. Reload and try again.',
      });
    }
    return ctx as Context;
  }

  function topicCount(topicId: string): number {
    return projects.filter((project) => project.topicId === topicId).length;
  }

  function topicDto(topic: Topic): Topic {
    return { ...topic, projectCount: topic.deletedAt === null ? topicCount(topic.id) : 0 };
  }

  function bootResponse(): BootResponse {
    return {
      workspaces,
      activeId: options.recovery ? workspace.id : (context?.workspaceId ?? null),
      generation,
      buildVersion: options.buildVersion ?? '0.1.0',
      context,
      recovery: options.recovery ?? null,
      schemaVersion: context ? 1 : 0,
    };
  }

  function switchResponse(ctx: Context | null, recovery: RecoveryState | null): SwitchResponse {
    return {
      workspaces,
      activeId: ctx?.workspaceId ?? workspace.id,
      generation,
      context: ctx,
      recovery,
    };
  }

  async function handle(command: string, args?: Record<string, unknown>): Promise<unknown> {
    const input = (args?.input ?? {}) as Record<string, unknown>;
    calls.push({ command, input });

    switch (command) {
      case 'boot_offline':
        return bootResponse();

      case 'choose_root':
        return { grantId: 'grant-1', displayPath: 'C:\\Users\\test\\Documents\\Kivo\\NewWorkspace' };

      case 'workspace_list':
        return [...workspaces];

      case 'workspace_switch':
      case 'workspace_retry':
      case 'workspace_relink': {
        const id = String(input.workspaceId ?? '');
        const found = workspaces.find((item) => item.id === id) ?? workspace;
        if (options.recovery) return switchResponse(null, options.recovery);
        generation += 1;
        context = { workspaceId: found.id, generation };
        return switchResponse(context, null);
      }

      case 'workspace_create': {
        const name = String(input.name ?? '').trim();
        const created: WorkspaceDto = {
          id: `ws-${workspaces.length + 1}`,
          name: name.length > 0 ? name : 'Workspace',
          root: String(input.grantId ?? 'grant') === 'grant-1'
            ? 'C:\\Users\\test\\Documents\\Kivo\\NewWorkspace'
            : 'C:\\Users\\test\\Documents\\Kivo\\Other',
          createdAt: NOW,
        };
        workspaces = [...workspaces, created];
        generation += 1;
        context = { workspaceId: created.id, generation };
        projects = [];
        trash = [];
        topics = [];
        settings = new Map();
        return switchResponse(context, null);
      }

      case 'topic_list': {
        ensureContext(input.context);
        return topics.filter((topic) => topic.deletedAt === null).map(topicDto);
      }

      case 'topic_save': {
        const write = input as unknown as WriteArgs & {
          id?: string | null;
          name: string;
          description?: string | null;
          colorToken?: string | null;
        };
        ensureContext(write.context);
        const name = String(write.name ?? '').trim().normalize('NFC');
        if (name.length === 0) fail(validation('name', 'Enter a name.'));
        if (name.length > 100) fail(validation('name', 'Use 100 characters or fewer.'));
        const normalized = normalizeName(name);
        if (
          topics.some(
            (topic) =>
              topic.deletedAt === null &&
              normalizeName(topic.name) === normalized &&
              topic.id !== (write.id ?? ''),
          )
        ) {
          fail(validation('name', 'A topic with this name already exists.'));
        }
        if (write.id) {
          const existing = topics.find((topic) => topic.id === write.id && topic.deletedAt === null);
          if (!existing) fail(missing('That topic no longer exists.'));
          if (existing && existing.revision !== write.expectedRevision) {
            fail(conflict('revision', 'This topic changed since it was loaded. Reload and try again.'));
          }
          if (existing) {
            existing.name = name;
            existing.description = String(write.description ?? '').trim();
            existing.colorToken = write.colorToken ?? null;
            existing.revision += 1;
            existing.updatedAt = NOW;
            return topicDto(existing);
          }
        }
        const created: Topic = {
          id: nextId('topic'),
          name,
          description: String(write.description ?? '').trim(),
          colorToken: write.colorToken ?? null,
          revision: 1,
          createdAt: NOW,
          updatedAt: NOW,
          deletedAt: null,
          projectCount: 0,
        };
        topics = [...topics, created];
        return topicDto(created);
      }

      case 'topic_trash': {
        const write = input as unknown as WriteArgs & { id: string };
        ensureContext(write.context);
        const topic = topics.find((item) => item.id === write.id && item.deletedAt === null);
        if (!topic) fail(missing('That topic no longer exists.'));
        if (topic && topic.revision !== write.expectedRevision) {
          fail(conflict('revision', 'This topic changed since it was loaded. Reload and try again.'));
        }
        if (topic) {
          topic.deletedAt = NOW;
          topic.revision += 1;
          topic.updatedAt = NOW;
          projects = projects.map((project) =>
            project.topicId === topic.id
              ? { ...project, topicId: null, topicName: null, revision: project.revision + 1, updatedAt: NOW }
              : project,
          );
          return topicDto(topic);
        }
        return null;
      }

      case 'topic_restore': {
        const write = input as unknown as WriteArgs & { id: string };
        ensureContext(write.context);
        const topic = topics.find((item) => item.id === write.id && item.deletedAt !== null);
        if (!topic) fail(missing('That topic is not in Trash.'));
        if (topic && topic.revision !== write.expectedRevision) {
          fail(conflict('revision', 'This topic changed since it was loaded. Reload and try again.'));
        }
        if (topic) {
          topic.deletedAt = null;
          topic.revision += 1;
          topic.updatedAt = NOW;
          return topicDto(topic);
        }
        return null;
      }

      case 'project_list': {
        ensureContext(input.context);
        const status = typeof input.status === 'string' ? input.status : 'active';
        const q = typeof input.q === 'string' ? input.q.trim().toLowerCase() : '';
        const topicId = typeof input.topicId === 'string' ? input.topicId : '';
        const items = projects
          .filter((project) => project.deletedAt === null)
          .filter((project) =>
            status === 'all' ? true : status === 'archived' ? project.status === 'archived' : project.status === 'active',
          )
          .filter((project) =>
            topicId === '' ? true : topicId === 'none' ? project.topicId === null : project.topicId === topicId,
          )
          .filter((project) => (q === '' ? true : project.name.toLowerCase().includes(q)))
          .sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id));
        return { items, next: null } satisfies Page<Project>;
      }

      case 'project_list_trash': {
        ensureContext(input.context);
        return { items: [...trash], next: null } satisfies Page<Project>;
      }

      case 'project_get': {
        ensureContext(input.context);
        const id = String(input.id ?? '');
        const found = projects.find((project) => project.id === id);
        if (!found) fail(missing('That project no longer exists.'));
        return found;
      }

      case 'project_save': {
        const write = input as unknown as WriteArgs & {
          id?: string | null;
          name: string;
          description?: string | null;
          topicId?: string | null;
          color?: string | null;
          icon?: string | null;
          tags?: string[] | null;
        };
        ensureContext(write.context);
        const name = String(write.name ?? '').trim().normalize('NFC');
        if (name.length === 0) fail(validation('name', 'Enter a name.'));
        if (name.length > 100) fail(validation('name', 'Use 100 characters or fewer.'));
        if (String(write.description ?? '').trim().length > 4000) {
          fail(validation('description', 'Use 4000 characters or fewer.'));
        }
        const tags = (write.tags ?? []).map((tag) => tag.trim()).filter(Boolean);
        if (tags.length > 20) fail(validation('tags', 'Use at most 20 tags.'));
        const topicId = write.topicId ?? null;
        const topic = topicId ? topics.find((item) => item.id === topicId && item.deletedAt === null) : null;
        if (topicId && !topic) fail(validation('topicId', 'Choose an existing active topic.'));
        const normalized = normalizeName(name);
        if (
          projects.some(
            (project) =>
              project.deletedAt === null &&
              normalizeName(project.name) === normalized &&
              project.id !== (write.id ?? ''),
          )
        ) {
          fail(validation('name', 'A project with this name already exists.'));
        }
        if (write.id) {
          const existing = projects.find((project) => project.id === write.id);
          if (!existing) fail(missing('That project no longer exists.'));
          if (existing && existing.revision !== write.expectedRevision) {
            fail(conflict('revision', 'This project changed since it was loaded. Reload and try again.'));
          }
          if (existing) {
            existing.name = name;
            existing.description = String(write.description ?? '').trim();
            existing.topicId = topicId;
            existing.topicName = topic?.name ?? null;
            existing.tags = tags;
            existing.revision += 1;
            existing.updatedAt = NOW;
            return existing;
          }
        }
        const id = nextId('project');
        const created: Project = {
          id,
          name,
          description: String(write.description ?? '').trim(),
          status: 'active',
          topicId,
          topicName: topic?.name ?? null,
          color: write.color ?? null,
          icon: write.icon ?? null,
          folderKey: `${normalized.replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'project'}-${id}`,
          tags,
          revision: 1,
          createdAt: NOW,
          updatedAt: NOW,
          deletedAt: null,
        };
        projects = [...projects, created];
        return created;
      }

      case 'project_archive': {
        const write = input as unknown as WriteArgs & { id: string; archived: boolean };
        ensureContext(write.context);
        const existing = projects.find((project) => project.id === write.id);
        if (!existing) fail(missing('That project no longer exists.'));
        if (existing && existing.revision !== write.expectedRevision) {
          fail(conflict('revision', 'This project changed since it was loaded. Reload and try again.'));
        }
        if (existing) {
          existing.status = write.archived ? 'archived' : 'active';
          existing.revision += 1;
          existing.updatedAt = NOW;
          return existing;
        }
        return null;
      }

      case 'project_trash': {
        const write = input as unknown as WriteArgs & { id: string };
        ensureContext(write.context);
        const existing = projects.find((project) => project.id === write.id);
        if (!existing) fail(missing('That project no longer exists.'));
        if (existing && existing.revision !== write.expectedRevision) {
          fail(conflict('revision', 'This project changed since it was loaded. Reload and try again.'));
        }
        if (existing) {
          existing.deletedAt = NOW;
          existing.revision += 1;
          existing.updatedAt = NOW;
          projects = projects.filter((project) => project.id !== existing.id);
          trash = [existing, ...trash];
          return existing;
        }
        return null;
      }

      case 'project_restore': {
        const write = input as unknown as WriteArgs & { id: string; newName?: string };
        ensureContext(write.context);
        const existing = trash.find((project) => project.id === write.id);
        if (!existing) fail(missing('That project is no longer in Trash.'));
        if (existing && existing.revision !== write.expectedRevision) {
          fail(conflict('revision', 'This project changed since it was loaded. Reload and try again.'));
        }
        if (!existing) return null;
        const newName = typeof write.newName === 'string' ? write.newName.trim() : undefined;
        if (newName !== undefined && newName.length === 0) {
          fail(validation('newName', 'Enter a valid name (1 to 100 characters).'));
        }
        const targetName = newName ?? existing.name;
        const normalized = normalizeName(targetName);
        if (projects.some((project) => normalizeName(project.name) === normalized)) {
          const field = newName !== undefined ? 'newName' : 'name';
          fail(
            conflict(
              field,
              'An active project with this name already exists. Choose a new name to restore it.',
            ),
          );
        }
        existing.name = targetName;
        existing.deletedAt = null;
        existing.revision += 1;
        existing.updatedAt = NOW;
        trash = trash.filter((project) => project.id !== existing.id);
        projects = [...projects, existing];
        return existing;
      }

      case 'project_touch': {
        ensureContext(input.context);
        const id = String(input.id ?? '');
        const current = settings.get('recentProjects');
        let ids: string[] = [];
        try {
          const parsed: unknown = JSON.parse(current ?? '[]');
          if (Array.isArray(parsed)) ids = parsed.filter((item): item is string => typeof item === 'string');
        } catch {
          ids = [];
        }
        ids = [id, ...ids.filter((item) => item !== id)].slice(0, 8);
        settings.set('recentProjects', JSON.stringify(ids));
        return ids;
      }

      case 'settings_get': {
        ensureContext(input.context);
        return settings.get(String(input.key ?? '')) ?? null;
      }

      case 'settings_set': {
        ensureContext(input.context);
        settings.set(String(input.key ?? ''), String(input.value ?? ''));
        return null;
      }

      case 'diagnostics': {
        ensureContext(input.context);
        return { schemaVersion: 1, integrity: 'ok', foreignKeyViolations: 0 };
      }

      default:
        fail({
          code: 'UNAVAILABLE',
          retryable: false,
          correlationId: 'mock-diag',
          message: `The mock backend has no handler for ${command}.`,
        });
    }
  }

  return {
    handle,
    calls,
    projects: () => projects,
    trash: () => trash,
    topics: () => topics,
    settings,
  };
}

export type MockBackend = ReturnType<typeof createMockBackend>;

export function installMock(backend: MockBackend): void {
  setTransport((command, args) => backend.handle(command, args));
}
