import { useRef, useState, type FormEvent } from 'react';
import { FolderOpen } from 'lucide-react';
import { useAppStore, problemOf } from '../../app/store';
import { chooseRoot } from '../../services/ipc';
import type { Grant, Problem } from '../../services/types';
import { ProblemAlert } from '../../components/ProblemAlert';

/**
 * First-run form ("Create a local workspace", centered 460px) and the welcome screen used when
 * workspaces exist but none is open. Create and cancel keep the typed input on failure.
 */
export function WorkspacePicker() {
  const boot = useAppStore((state) => state.boot);
  const workspaces = useAppStore((state) => state.workspaces);
  const context = useAppStore((state) => state.context);
  const createWorkspace = useAppStore((state) => state.createWorkspace);
  const switchWorkspace = useAppStore((state) => state.switchWorkspace);
  const cancelWelcome = useAppStore((state) => state.cancelWelcome);

  const isFirstRun = boot.status === 'firstRun';
  const [name, setName] = useState('Personal');
  const [grant, setGrant] = useState<Grant | null>(null);
  const [fieldError, setFieldError] = useState<{ field: 'name' | 'folder'; message: string } | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [listProblem, setListProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const [browsing, setBrowsing] = useState(false);
  const nameRef = useRef<HTMLInputElement>(null);
  const folderRef = useRef<HTMLButtonElement>(null);

  const browse = async () => {
    if (browsing) return;
    setBrowsing(true);
    setProblem(null);
    try {
      const chosen = await chooseRoot();
      setGrant(chosen);
      setFieldError((current) => (current?.field === 'folder' ? null : current));
    } catch (error) {
      const next = problemOf(error);
      if (next.code !== 'CANCELLED') setProblem(next);
    } finally {
      setBrowsing(false);
    }
  };

  const submit = async (event?: FormEvent) => {
    event?.preventDefault();
    if (busy) return;
    const trimmed = name.trim();
    if (!trimmed) {
      setFieldError({ field: 'name', message: 'Enter a workspace name.' });
      nameRef.current?.focus();
      return;
    }
    if (trimmed.length > 100) {
      setFieldError({ field: 'name', message: 'Use 100 characters or fewer.' });
      nameRef.current?.focus();
      return;
    }
    if (!grant) {
      setFieldError({ field: 'folder', message: 'Choose an empty folder for the workspace.' });
      folderRef.current?.focus();
      return;
    }
    setBusy(true);
    setFieldError(null);
    setProblem(null);
    try {
      await createWorkspace(grant.grantId, trimmed);
    } catch (error) {
      const next = problemOf(error);
      if (next.field === 'folder') {
        setFieldError({ field: 'folder', message: next.message });
        folderRef.current?.focus();
      } else if (next.field === 'name') {
        setFieldError({ field: 'name', message: next.message });
        nameRef.current?.focus();
      } else {
        setProblem(next);
      }
      setBusy(false);
    }
  };

  const openExisting = async (id: string) => {
    setListProblem(null);
    try {
      await switchWorkspace(id);
    } catch (error) {
      setListProblem(problemOf(error));
    }
  };

  const createForm = (
    <form
      className="section"
      onSubmit={(event) => void submit(event)}
      noValidate
      aria-label="Create a local workspace"
    >
      <div className="field">
        <label className="field-label" htmlFor="workspace-name">
          Workspace name
        </label>
        <input
          id="workspace-name"
          ref={nameRef}
          className="input"
          value={name}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              void submit();
            }
          }}
          autoComplete="off"
          aria-invalid={fieldError?.field === 'name' ? true : undefined}
          aria-describedby={fieldError?.field === 'name' ? 'workspace-name-error' : undefined}
        />
        {fieldError?.field === 'name' ? (
          <p className="field-error" id="workspace-name-error" role="alert">
            {fieldError.message}
          </p>
        ) : null}
      </div>
      <div className="field">
        <span className="field-label" id="workspace-folder-label">
          Folder
        </span>
        <div className="secondary mono" data-testid="folder-preview" aria-live="polite">
          {grant ? grant.displayPath : 'No folder selected yet.'}
        </div>
        <div>
          <button
            ref={folderRef}
            type="button"
            className="btn"
            onClick={() => void browse()}
            disabled={browsing}
            aria-describedby={fieldError?.field === 'folder' ? 'workspace-folder-error' : 'workspace-folder-help'}
          >
            <FolderOpen size={16} aria-hidden="true" />
            {browsing ? 'Choosing…' : 'Browse…'}
          </button>
        </div>
        <p className="field-help" id="workspace-folder-help">
          Markdown files are written to the chosen folder. You can open them in any editor. Kivo keeps
          its private database separately and never stores it in this folder.
        </p>
        {fieldError?.field === 'folder' ? (
          <p className="field-error" id="workspace-folder-error" role="alert">
            {fieldError.message}
          </p>
        ) : null}
      </div>
      {problem ? <ProblemAlert problem={problem} /> : null}
      <div className="action-row">
        <button type="submit" className="btn btn-primary" disabled={busy} aria-busy={busy || undefined}>
          {busy ? 'Creating workspace…' : 'Create workspace'}
        </button>
        {!isFirstRun && context ? (
          <button type="button" className="btn" onClick={cancelWelcome} disabled={busy}>
            Cancel
          </button>
        ) : null}
      </div>
    </form>
  );

  if (isFirstRun) {
    return (
      <main className="onboarding" aria-labelledby="onboarding-title">
        <div className="onboarding-card">
          <img className="onboarding-logo" src="/k-logo.png" alt="Kivo" width={40} height={40} />
          <div className="section">
            <h1 id="onboarding-title">Create a local workspace</h1>
            <p className="secondary">
              A local workspace for your projects. Your notes are Markdown files that you can read in
              the folder you choose. Kivo works offline.
            </p>
          </div>
          {createForm}
        </div>
      </main>
    );
  }

  return (
    <main className="onboarding" aria-labelledby="welcome-title">
      <div className="onboarding-card" style={{ width: 560 }}>
        <img className="onboarding-logo" src="/k-logo.png" alt="Kivo" width={40} height={40} />
        <div className="section">
          <h1 id="welcome-title">Choose a local workspace</h1>
          <p className="secondary">Open a workspace stored on this device, or create a new one.</p>
        </div>
        {listProblem ? <ProblemAlert problem={listProblem} /> : null}
        <ul className="workspace-list" aria-label="Local workspaces">
          {workspaces.map((workspace) => (
            <li key={workspace.id}>
              <button type="button" className="row" onClick={() => void openExisting(workspace.id)}>
                <span className="row-main">
                  <span className="row-title">{workspace.name}</span>
                  <span className="row-meta mono">{workspace.root}</span>
                </span>
                <span className="secondary">Open</span>
              </button>
            </li>
          ))}
        </ul>
        <hr className="divider" />
        <h2>Create a local workspace</h2>
        {createForm}
      </div>
    </main>
  );
}
