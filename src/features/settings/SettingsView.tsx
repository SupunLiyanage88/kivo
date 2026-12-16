import { useState } from 'react';
import { problemOf, useAppStore } from '../../app/store';
import { useUiStore, type AccentPref, type ThemePref } from '../../app/uiStore';
import type { Problem } from '../../services/types';
import { ProblemAlert } from '../../components/ProblemAlert';

const THEMES: { value: ThemePref; label: string }[] = [
  { value: 'system', label: 'System' },
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
];

const ACCENTS: { value: AccentPref; label: string }[] = [
  { value: 'blue', label: 'Blue' },
  { value: 'teal', label: 'Teal' },
  { value: 'violet', label: 'Violet' },
];

export function SettingsView() {
  const theme = useUiStore((state) => state.theme);
  const accent = useUiStore((state) => state.accent);
  const reducedMotion = useUiStore((state) => state.reducedMotion);
  const setTheme = useUiStore((state) => state.setTheme);
  const setAccent = useUiStore((state) => state.setAccent);
  const setReducedMotion = useUiStore((state) => state.setReducedMotion);
  const resetPrefs = useUiStore((state) => state.resetPrefs);

  const workspaces = useAppStore((state) => state.workspaces);
  const context = useAppStore((state) => state.context);
  const buildVersion = useAppStore((state) => state.buildVersion);
  const switchWorkspace = useAppStore((state) => state.switchWorkspace);
  const showWelcome = useAppStore((state) => state.showWelcome);
  const [problem, setProblem] = useState<Problem | null>(null);

  const currentWorkspace = workspaces.find((workspace) => workspace.id === context?.workspaceId);

  const openWorkspace = async (id: string) => {
    if (id === context?.workspaceId) return;
    setProblem(null);
    try {
      await switchWorkspace(id);
    } catch (error) {
      setProblem(problemOf(error));
    }
  };

  return (
    <div className="content">
      <div className="section">
        <h1>Settings</h1>
        <p className="secondary">Appearance is stored on this device. Workspace settings stay with each workspace.</p>
      </div>

      {problem ? <ProblemAlert problem={problem} /> : null}

      <section className="section" aria-labelledby="settings-appearance">
        <h2 id="settings-appearance">Appearance</h2>
        <fieldset className="section" style={{ border: 'none', padding: 0, margin: 0 }}>
          <legend className="field-label">Theme</legend>
          <div className="action-row" role="radiogroup" aria-label="Theme">
            {THEMES.map((option) => (
              <label key={option.value} className="action-row" style={{ gap: 6 }}>
                <input
                  type="radio"
                  name="theme"
                  value={option.value}
                  checked={theme === option.value}
                  onChange={() => setTheme(option.value)}
                />
                {option.label}
              </label>
            ))}
          </div>
        </fieldset>
        <fieldset className="section" style={{ border: 'none', padding: 0, margin: 0 }}>
          <legend className="field-label">Accent</legend>
          <div className="action-row" role="radiogroup" aria-label="Accent">
            {ACCENTS.map((option) => (
              <label key={option.value} className="action-row" style={{ gap: 6 }}>
                <input
                  type="radio"
                  name="accent"
                  value={option.value}
                  checked={accent === option.value}
                  onChange={() => setAccent(option.value)}
                />
                {option.label}
              </label>
            ))}
          </div>
        </fieldset>
        <label className="action-row" style={{ gap: 8 }}>
          <input
            type="checkbox"
            checked={reducedMotion}
            onChange={(event) => setReducedMotion(event.target.checked)}
          />
          Reduce motion
        </label>
        <div>
          <button type="button" className="btn btn-compact" onClick={resetPrefs}>
            Reset appearance
          </button>
        </div>
      </section>

      <hr className="divider" />

      <section className="section" aria-labelledby="settings-workspace">
        <h2 id="settings-workspace">Workspace</h2>
        {currentWorkspace ? (
          <p className="secondary">
            Current workspace: <strong>{currentWorkspace.name}</strong>
            <br />
            <span className="mono">{currentWorkspace.root}</span>
          </p>
        ) : null}
        <div className="section" role="list" aria-label="Registered workspaces">
          {workspaces.map((workspace) => {
            const isCurrent = workspace.id === context?.workspaceId;
            return (
              <div className="row" role="listitem" key={workspace.id}>
                <span className="row-main">
                  <span className="row-title">{workspace.name}</span>
                  <span className="row-meta mono">{workspace.root}</span>
                </span>
                {isCurrent ? (
                  <span className="badge">Current</span>
                ) : (
                  <button
                    type="button"
                    className="btn btn-compact"
                    aria-label={`Open workspace ${workspace.name}`}
                    onClick={() => void openWorkspace(workspace.id)}
                  >
                    Open
                  </button>
                )}
              </div>
            );
          })}
        </div>
        <div>
          <button type="button" className="btn" onClick={showWelcome}>
            Create a workspace…
          </button>
        </div>
        <p className="field-help">
          Markdown files live in the workspace folder you chose. Projects and topics live in Kivo's
          private local database.
        </p>
      </section>

      <hr className="divider" />

      <section className="section" aria-labelledby="settings-about">
        <h2 id="settings-about">About</h2>
        <div className="action-row">
          <img className="onboarding-logo" src="/k-logo.png" alt="Kivo" width={40} height={40} />
          <div>
            <div>Kivo</div>
            <div className="secondary">Version {buildVersion || '0.1.0'}</div>
          </div>
        </div>
        <p className="secondary">
          A local workspace for your projects. Works offline, needs no account, and sends no data.
        </p>
      </section>
    </div>
  );
}
