import { useEffect, useRef } from 'react';
import { useAppStore } from './store';
import { Shell } from './Shell';
import { WorkspacePicker } from '../features/workspace/WorkspacePicker';
import { RecoveryScreen } from '../features/workspace/RecoveryScreen';
import { ProblemAlert } from '../components/ProblemAlert';

export function App() {
  const boot = useAppStore((state) => state.boot);
  const init = useAppStore((state) => state.init);
  const started = useRef(false);

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void init();
  }, [init]);

  if (boot.status === 'loading') {
    return (
      <main className="onboarding" aria-busy="true">
        <p className="secondary">Starting Kivo…</p>
      </main>
    );
  }

  if (boot.status === 'error') {
    return (
      <main className="onboarding" aria-labelledby="boot-error-title">
        <div className="onboarding-card">
          <img className="onboarding-logo" src="/k-logo.png" alt="Kivo" width={40} height={40} />
          <h1 id="boot-error-title">Kivo could not open the workspace</h1>
          <p className="secondary">
            Your workspace files and registry were not changed. Retry, or share the diagnostic ID
            with support.
          </p>
          <ProblemAlert problem={boot.problem} onRetry={() => void init()} />
        </div>
      </main>
    );
  }

  if (boot.status === 'firstRun' || boot.status === 'welcome') {
    return <WorkspacePicker />;
  }

  if (boot.status === 'recovery') {
    return <RecoveryScreen />;
  }

  return <Shell />;
}
