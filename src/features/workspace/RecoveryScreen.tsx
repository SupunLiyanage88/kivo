import { useRef, useState } from 'react';
import { FolderOpen, RotateCw } from 'lucide-react';
import { problemOf, useAppStore } from '../../app/store';
import { chooseRoot } from '../../services/ipc';
import type { Problem, RecoveryState } from '../../services/types';
import { ProblemAlert } from '../../components/ProblemAlert';

function describe(recovery: RecoveryState): { heading: string; body: string } {
  switch (recovery.reason) {
    case 'missingRoot':
      return {
        heading: 'Workspace folder not found',
        body: 'Kivo cannot find the folder for this workspace. Kivo did not recreate the folder and did not remove any recorded projects or topics.',
      };
    case 'markerMismatch':
      return {
        heading: 'Workspace folder does not match',
        body: 'The folder no longer contains the marker for this workspace, or the marker belongs to another workspace. Kivo kept the recorded data intact.',
      };
    default:
      return {
        heading: 'Workspace could not be opened safely',
        body: 'The workspace database could not be opened. No data was reset or removed. Retry, choose another workspace, or keep the diagnostic ID for support.',
      };
  }
}

/** Explicit recovery route: Locate folder, Retry, Choose another workspace, and Cancel. */
export function RecoveryScreen() {
  const boot = useAppStore((state) => state.boot);
  const recovery = boot.status === 'recovery' ? boot.recovery : null;
  const relinkWorkspace = useAppStore((state) => state.relinkWorkspace);
  const retryWorkspace = useAppStore((state) => state.retryWorkspace);
  const showWelcome = useAppStore((state) => state.showWelcome);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState<'locate' | 'retry' | null>(null);
  const locateRef = useRef<HTMLButtonElement>(null);

  if (!recovery) return null;
  const text = describe(recovery);

  const locate = async () => {
    if (busy) return;
    setBusy('locate');
    setProblem(null);
    try {
      const grant = await chooseRoot();
      await relinkWorkspace(recovery.workspaceId, grant.grantId);
    } catch (error) {
      const next = problemOf(error);
      if (next.code !== 'CANCELLED') setProblem(next);
      setBusy(null);
      locateRef.current?.focus();
    }
  };

  const retry = async () => {
    if (busy) return;
    setBusy('retry');
    setProblem(null);
    try {
      await retryWorkspace(recovery.workspaceId);
    } catch (error) {
      setProblem(problemOf(error));
    } finally {
      setBusy(null);
    }
  };

  return (
    <main className="onboarding" aria-labelledby="recovery-title">
      <div className="onboarding-card">
        <img className="onboarding-logo" src="/k-logo.png" alt="Kivo" width={40} height={40} />
        <div className="section">
          <h1 id="recovery-title">{text.heading}</h1>
          <p className="secondary">{text.body}</p>
          <p className="secondary">
            Workspace: <strong>{recovery.workspaceName}</strong>
          </p>
        </div>
        {problem ? <ProblemAlert problem={problem} onRetry={() => void retry()} /> : null}
        <div className="action-row">
          <button
            ref={locateRef}
            type="button"
            className="btn btn-primary"
            onClick={() => void locate()}
            disabled={busy !== null}
          >
            <FolderOpen size={16} aria-hidden="true" />
            {busy === 'locate' ? 'Checking folder…' : 'Locate folder'}
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => void retry()}
            disabled={busy !== null}
          >
            <RotateCw size={16} aria-hidden="true" />
            {busy === 'retry' ? 'Retrying…' : 'Retry'}
          </button>
          <button type="button" className="btn" onClick={showWelcome} disabled={busy !== null}>
            Choose another workspace
          </button>
          <button type="button" className="btn btn-ghost" onClick={showWelcome} disabled={busy !== null}>
            Cancel
          </button>
        </div>
        <p className="field-help">
          Locate folder asks you to pick the folder that contains this workspace. Kivo checks its
          marker before relinking, so a different folder is refused.
        </p>
      </div>
    </main>
  );
}
