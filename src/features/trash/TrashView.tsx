import { useRef, useState, type FormEvent } from 'react';
import { RotateCw } from 'lucide-react';
import { problemOf, useAppStore } from '../../app/store';
import type { Problem, Project } from '../../services/types';
import { Dialog } from '../../components/ui/Dialog';
import { ProblemAlert } from '../../components/ProblemAlert';
import { formatDateTime } from '../../app/format';

interface RestoreDialogProps {
  project: Project;
  onClose: () => void;
}

function RestoreCollisionDialog({ project, onClose }: RestoreDialogProps) {
  const restoreProject = useAppStore((state) => state.restoreProject);
  const [newName, setNewName] = useState(`${project.name} (restored)`);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const inputRef = useRef<HTMLInputElement>(null);

  const submit = async (event?: FormEvent) => {
    event?.preventDefault();
    if (busyRef.current) return;
    const trimmed = newName.trim();
    if (!trimmed) {
      setFieldError('Enter a different name to restore this copy.');
      inputRef.current?.focus();
      return;
    }
    busyRef.current = true;
    setBusy(true);
    setFieldError(null);
    setProblem(null);
    try {
      await restoreProject(project.id, trimmed);
    } catch (error) {
      const next = problemOf(error);
      if (next.field === 'newName' || next.field === 'name') {
        setFieldError(next.message);
        inputRef.current?.focus();
      } else {
        setProblem(next);
      }
      busyRef.current = false;
      setBusy(false);
    }
  };

  return (
    <Dialog
      title="A project with this name already exists"
      onClose={onClose}
      initialFocusRef={inputRef}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button
            type="submit"
            form="restore-form"
            className="btn btn-primary"
            disabled={busy}
            aria-busy={busy || undefined}
          >
            {busy ? 'Restoring…' : 'Restore with new name'}
          </button>
        </>
      }
    >
      <p className="secondary">
        Both the active project and the copy in Trash are kept. Enter a different name for the
        restored copy.
      </p>
      <form
        id="restore-form"
        onSubmit={(event) => void submit(event)}
        noValidate
        style={{ display: 'flex', flexDirection: 'column', gap: 8 }}
      >
        <label className="field-label" htmlFor="restore-new-name">
          New name
        </label>
        <input
          id="restore-new-name"
          ref={inputRef}
          className="input"
          value={newName}
          onChange={(event) => setNewName(event.target.value)}
          aria-invalid={fieldError ? true : undefined}
          aria-describedby={fieldError ? 'restore-new-name-error' : undefined}
          autoComplete="off"
        />
        {fieldError ? (
          <p className="field-error" id="restore-new-name-error" role="alert">
            {fieldError}
          </p>
        ) : null}
        {problem ? <ProblemAlert problem={problem} /> : null}
      </form>
    </Dialog>
  );
}

/** Trash: deleted projects stay here until restored. Deleted projects never delete files. */
export function TrashView() {
  const trash = useAppStore((state) => state.trash);
  const restoreProject = useAppStore((state) => state.restoreProject);
  const [collisionTarget, setCollisionTarget] = useState<Project | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  const handleRestore = async (project: Project) => {
    if (busyId) return;
    setProblem(null);
    setBusyId(project.id);
    try {
      await restoreProject(project.id);
    } catch (error) {
      const next = problemOf(error);
      if (next.code === 'CONFLICT') setCollisionTarget(project);
      else setProblem(next);
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="content">
      <div className="section">
        <h1>Trash</h1>
        <p className="secondary">
          Deleted projects stay here until you restore them. Deleting a project never deletes its
          files in the workspace folder.
        </p>
      </div>
      {problem ? <ProblemAlert problem={problem} /> : null}
      {trash.length === 0 ? (
        <div className="empty-state">
          <span>Trash is empty.</span>
          <span>Projects you move to Trash appear here so you can restore them later.</span>
        </div>
      ) : (
        <div className="section" role="list" aria-label="Deleted projects">
          {trash.map((project) => (
            <div className="row" role="listitem" key={project.id}>
              <span className="row-main">
                <span className="row-title">{project.name}</span>
                <span className="row-meta">
                  Deleted {formatDateTime(project.deletedAt)} · {project.topicName ?? 'Unassigned'}
                </span>
              </span>
              <button
                type="button"
                className="btn btn-compact"
                aria-label={`Restore ${project.name}`}
                onClick={() => void handleRestore(project)}
                disabled={busyId !== null}
              >
                <RotateCw size={14} aria-hidden="true" />
                {busyId === project.id ? 'Restoring…' : 'Restore'}
              </button>
            </div>
          ))}
        </div>
      )}
      {collisionTarget ? (
        <RestoreCollisionDialog
          project={collisionTarget}
          onClose={() => setCollisionTarget(null)}
        />
      ) : null}
    </div>
  );
}
