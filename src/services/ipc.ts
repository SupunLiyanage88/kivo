import type {
  BootResponse,
  Context,
  Grant,
  Page,
  Problem,
  Project,
  ProjectListInput,
  ProjectSaveInput,
  SwitchResponse,
  Topic,
  TopicSaveInput,
  WriteEnvelope,
  WorkspaceDto,
} from './types';

/** Typed failure returned by every Rust command. */
export class IpcError extends Error {
  readonly problem: Problem;

  constructor(problem: Problem) {
    super(problem.message);
    this.name = 'IpcError';
    this.problem = problem;
  }
}

export type Transport = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

let customTransport: Transport | null = null;

/** Tests inject a mocked transport. Production uses the Tauri IPC bridge only. */
export function setTransport(transport: Transport | null): void {
  customTransport = transport;
}

function isProblem(value: unknown): value is Problem {
  if (typeof value !== 'object' || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.code === 'string' &&
    typeof candidate.message === 'string' &&
    typeof candidate.correlationId === 'string'
  );
}

function unavailable(message: string): IpcError {
  return new IpcError({
    code: 'UNAVAILABLE',
    retryable: true,
    correlationId: 'renderer',
    message,
  });
}

async function defaultTransport(command: string, args?: Record<string, unknown>): Promise<unknown> {
  const internals = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  if (!internals) {
    throw unavailable('The Kivo desktop runtime is not available.');
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke(command, args);
}

export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const transport = customTransport ?? defaultTransport;
  try {
    return (await transport(command, args)) as T;
  } catch (error) {
    if (error instanceof IpcError) throw error;
    if (isProblem(error)) throw new IpcError(error);
    throw unavailable('The request failed. Try again.');
  }
}

export function newRequestId(): string {
  const c = globalThis.crypto as Crypto | undefined;
  if (c && typeof c.randomUUID === 'function') return c.randomUUID();
  const rand = Math.random().toString(16).slice(2);
  return `req-${Date.now().toString(16)}-${rand}`;
}

// ---------------------------------------------------------------------------
// Workspace lifecycle
// ---------------------------------------------------------------------------

export function bootOffline(): Promise<BootResponse> {
  return call<BootResponse>('boot_offline');
}

export function chooseRoot(): Promise<Grant> {
  return call<Grant>('choose_root');
}

export function workspaceList(): Promise<WorkspaceDto[]> {
  return call<WorkspaceDto[]>('workspace_list');
}

export function workspaceCreate(input: { grantId: string; name: string }): Promise<SwitchResponse> {
  return call<SwitchResponse>('workspace_create', { input });
}

export function workspaceSwitch(workspaceId: string): Promise<SwitchResponse> {
  return call<SwitchResponse>('workspace_switch', { input: { workspaceId } });
}

export function workspaceRelink(workspaceId: string, grantId: string): Promise<SwitchResponse> {
  return call<SwitchResponse>('workspace_relink', { input: { workspaceId, grantId } });
}

export function workspaceRetry(workspaceId: string): Promise<SwitchResponse> {
  return call<SwitchResponse>('workspace_retry', { input: { workspaceId } });
}

// ---------------------------------------------------------------------------
// Topics and projects
// ---------------------------------------------------------------------------

export function topicList(context: Context): Promise<Topic[]> {
  return call<Topic[]>('topic_list', { input: { context } });
}

export function topicSave(
  write: WriteEnvelope,
  input: TopicSaveInput,
): Promise<Topic> {
  return call<Topic>('topic_save', { input: { ...write, ...input } });
}

export function topicTrash(write: WriteEnvelope, id: string): Promise<Topic> {
  return call<Topic>('topic_trash', { input: { ...write, id } });
}

export function topicRestore(write: WriteEnvelope, id: string): Promise<Topic> {
  return call<Topic>('topic_restore', { input: { ...write, id } });
}

export function projectList(context: Context, query: ProjectListInput = {}): Promise<Page<Project>> {
  return call<Page<Project>>('project_list', { input: { context, ...query } });
}

export function projectGet(context: Context, id: string): Promise<Project> {
  return call<Project>('project_get', { input: { context, id } });
}

export function projectSave(write: WriteEnvelope, input: ProjectSaveInput): Promise<Project> {
  return call<Project>('project_save', { input: { ...write, ...input } });
}

export function projectArchive(
  write: WriteEnvelope,
  id: string,
  archived: boolean,
): Promise<Project> {
  return call<Project>('project_archive', { input: { ...write, id, archived } });
}

export function projectTrash(write: WriteEnvelope, id: string): Promise<Project> {
  return call<Project>('project_trash', { input: { ...write, id } });
}

export function projectRestore(
  write: WriteEnvelope,
  id: string,
  newName?: string,
): Promise<Project> {
  return call<Project>('project_restore', {
    input: { ...write, id, ...(newName !== undefined ? { newName } : {}) },
  });
}

export function projectListTrash(context: Context): Promise<Page<Project>> {
  return call<Page<Project>>('project_list_trash', { input: { context } });
}

export function projectTouch(context: Context, id: string): Promise<string[]> {
  return call<string[]>('project_touch', { input: { context, id } });
}

// ---------------------------------------------------------------------------
// Device settings and diagnostics
// ---------------------------------------------------------------------------

export function settingsGet(context: Context, key: string): Promise<string | null> {
  return call<string | null>('settings_get', { input: { context, key } });
}

export function settingsSet(context: Context, key: string, value: string): Promise<void> {
  return call<void>('settings_set', { input: { context, key, value } });
}

export interface Diagnostics {
  schemaVersion: number;
  integrity: string;
  foreignKeyViolations: number;
}

export function diagnostics(context: Context): Promise<Diagnostics> {
  return call<Diagnostics>('diagnostics', { input: { context } });
}
