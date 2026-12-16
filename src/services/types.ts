// Shared DTO shapes. These match the Rust serde DTOs (camelCase fields, snake_case command names).

export type ProblemCode =
  | 'VALIDATION'
  | 'DENIED'
  | 'MISSING'
  | 'CONFLICT'
  | 'BUSY'
  | 'IO'
  | 'LOCKED'
  | 'CORRUPT'
  | 'CANCELLED'
  | 'UNAVAILABLE';

export interface Problem {
  code: ProblemCode;
  retryable: boolean;
  correlationId: string;
  field?: string;
  message: string;
}

export interface Context {
  workspaceId: string;
  generation: number;
}

export interface WriteEnvelope {
  context: Context;
  requestId: string;
  expectedRevision: number;
}

export interface WorkspaceDto {
  id: string;
  name: string;
  root: string;
  createdAt: string;
}

export type RecoveryReason = 'missingRoot' | 'markerMismatch' | 'corrupt';

export interface RecoveryState {
  workspaceId: string;
  workspaceName: string;
  reason: RecoveryReason;
  choices: string[];
}

export interface BootResponse {
  workspaces: WorkspaceDto[];
  activeId: string | null;
  generation: number;
  buildVersion: string;
  context: Context | null;
  recovery: RecoveryState | null;
  schemaVersion: number;
}

export interface SwitchResponse {
  workspaces: WorkspaceDto[];
  activeId: string | null;
  generation: number;
  context: Context | null;
  recovery: RecoveryState | null;
}

export interface Grant {
  grantId: string;
  displayPath: string;
}

export interface Topic {
  id: string;
  name: string;
  description: string;
  colorToken: string | null;
  revision: number;
  createdAt: string;
  updatedAt: string;
  deletedAt: string | null;
  projectCount: number;
}

export type ProjectStatus = 'active' | 'archived';

export interface Project {
  id: string;
  name: string;
  description: string;
  status: ProjectStatus;
  topicId: string | null;
  topicName: string | null;
  color: string | null;
  icon: string | null;
  folderKey: string;
  tags: string[];
  revision: number;
  createdAt: string;
  updatedAt: string;
  deletedAt: string | null;
}

export interface Page<T> {
  items: T[];
  next: string | null;
}

export interface TopicSaveInput {
  id?: string | null;
  name: string;
  description?: string | null;
  colorToken?: string | null;
}

export interface ProjectSaveInput {
  id?: string | null;
  name: string;
  description?: string | null;
  topicId?: string | null;
  color?: string | null;
  icon?: string | null;
  tags?: string[] | null;
}

export interface ProjectListInput {
  status?: 'active' | 'archived' | 'all' | null;
  topicId?: string | null;
  q?: string | null;
  cursor?: string | null;
}
