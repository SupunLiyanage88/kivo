-- Kivo v0.1 foundation schema. Immutable once distributed.
-- Shared domain columns: id TEXT PRIMARY KEY NOT NULL, revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0),
-- created_at TEXT NOT NULL, updated_at TEXT NOT NULL, deleted_at TEXT NULL.

CREATE TABLE workspace_info (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    workspace_uuid TEXT NOT NULL,
    format_version INTEGER NOT NULL,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE topics (
    id TEXT PRIMARY KEY NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    color_token TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE UNIQUE INDEX topics_active_name ON topics (normalized_name) WHERE deleted_at IS NULL;
CREATE INDEX topics_deleted_at ON topics (deleted_at);

CREATE TABLE projects (
    id TEXT PRIMARY KEY NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    topic_id TEXT REFERENCES topics (id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    color TEXT,
    icon TEXT,
    folder_key TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE UNIQUE INDEX projects_active_name ON projects (normalized_name) WHERE deleted_at IS NULL;
CREATE INDEX projects_topic_id ON projects (topic_id);
CREATE INDEX projects_status ON projects (status);
CREATE INDEX projects_updated_at ON projects (updated_at);
CREATE INDEX projects_deleted_at ON projects (deleted_at);

CREATE TABLE tags (
    id TEXT PRIMARY KEY NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    normalized_name TEXT NOT NULL,
    label TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

CREATE UNIQUE INDEX tags_active_name ON tags (normalized_name) WHERE deleted_at IS NULL;

CREATE TABLE project_tags (
    project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    PRIMARY KEY (project_id, tag_id)
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL,
    device_scope TEXT NOT NULL DEFAULT 'device'
);

CREATE TABLE changes (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    operation TEXT NOT NULL,
    committed_at TEXT NOT NULL,
    UNIQUE (kind, entity_id, revision)
);

CREATE INDEX changes_committed_at ON changes (committed_at);

CREATE TABLE receipts (
    request_id TEXT NOT NULL,
    operation TEXT NOT NULL,
    scope TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    result_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    PRIMARY KEY (request_id, operation, scope)
);

CREATE TABLE pending_file_operations (
    op_id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    source_relative_path TEXT,
    target_relative_path TEXT,
    base_hash TEXT,
    target_hash TEXT,
    phase TEXT NOT NULL,
    created_at TEXT NOT NULL
);
