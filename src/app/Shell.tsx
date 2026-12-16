import { useEffect, useRef, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from 'react';
import {
  ChevronDown,
  ChevronRight,
  Home as HomeIcon,
  Menu as MenuIcon,
  MoreHorizontal,
  Plus,
  Search,
  Settings as SettingsIcon,
  Trash2,
  X,
} from 'lucide-react';
import { problemOf, useAppStore } from './store';
import {
  SIDEBAR_DEFAULT,
  SIDEBAR_MAX,
  SIDEBAR_MIN,
  SIDEBAR_STEP,
  useUiStore,
} from './uiStore';
import { Menu, type MenuItem } from '../components/ui/Menu';
import { CommandPalette } from '../features/search/CommandPalette';
import { Home } from '../features/home/Home';
import { ProjectsList } from '../features/projects/ProjectsList';
import { ProjectOverview } from '../features/projects/ProjectOverview';
import { ProjectFormDialog } from '../features/projects/ProjectForm';
import { TopicFormDialog } from '../features/projects/TopicForm';
import { TrashView } from '../features/trash/TrashView';
import { SettingsView } from '../features/settings/SettingsView';

/** Application shell: toolbar, resizable icon-free navigation sidebar, content, status bar. */
export function Shell() {
  const route = useAppStore((state) => state.route);
  const workspaces = useAppStore((state) => state.workspaces);
  const context = useAppStore((state) => state.context);
  const topics = useAppStore((state) => state.topics);
  const projects = useAppStore((state) => state.projects);
  const expandedTopics = useAppStore((state) => state.expandedTopics);
  const sidebarOpen = useAppStore((state) => state.sidebarOpen);
  const loadingWorkspace = useAppStore((state) => state.loadingWorkspace);
  const statusText = useAppStore((state) => state.statusText);
  const undo = useAppStore((state) => state.undo);
  const lastError = useAppStore((state) => state.lastError);
  const setRoute = useAppStore((state) => state.setRoute);
  const openProject = useAppStore((state) => state.openProject);
  const openProjectForm = useAppStore((state) => state.openProjectForm);
  const openTopicForm = useAppStore((state) => state.openTopicForm);
  const trashTopic = useAppStore((state) => state.trashTopic);
  const toggleTopic = useAppStore((state) => state.toggleTopic);
  const switchWorkspace = useAppStore((state) => state.switchWorkspace);
  const showWelcome = useAppStore((state) => state.showWelcome);
  const setPaletteOpen = useAppStore((state) => state.setPaletteOpen);
  const setSidebarOpen = useAppStore((state) => state.setSidebarOpen);
  const setLastError = useAppStore((state) => state.setLastError);
  const dismissUndo = useAppStore((state) => state.dismissUndo);
  const runUndo = useAppStore((state) => state.runUndo);

  const sidebarWidth = useUiStore((state) => state.sidebarWidth);
  const setSidebarWidth = useUiStore((state) => state.setSidebarWidth);

  const navRef = useRef<HTMLElement>(null);
  const mainRef = useRef<HTMLElement>(null);

  const activeWorkspace = workspaces.find((workspace) => workspace.id === context?.workspaceId);

  // Global shortcuts. Text editing and IME composition stay with the focused control.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.isComposing) return;
      const mod = event.ctrlKey || event.metaKey;
      if (mod && !event.altKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        const store = useAppStore.getState();
        store.setPaletteOpen(!store.paletteOpen);
        return;
      }
      if (mod && !event.altKey && event.key === ',') {
        event.preventDefault();
        useAppStore.getState().setRoute({ kind: 'settings' });
        return;
      }
      if (event.key === 'F6' && !mod && !event.altKey) {
        event.preventDefault();
        const nav = navRef.current;
        const main = mainRef.current;
        if (nav && nav.contains(document.activeElement)) {
          main?.focus();
        } else {
          nav?.focus();
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // The undo offer expires on its own; errors stay until dismissed.
  useEffect(() => {
    if (!undo) return;
    const timer = window.setTimeout(() => dismissUndo(), 10_000);
    return () => window.clearTimeout(timer);
  }, [undo, dismissUndo]);

  const handleSwitch = async (id: string) => {
    if (id === context?.workspaceId) return;
    try {
      await switchWorkspace(id);
    } catch (error) {
      setLastError(problemOf(error));
    }
  };

  const workspaceItems: MenuItem[] = [
    ...workspaces.map((workspace) => ({
      label:
        workspace.id === context?.workspaceId
          ? `${workspace.name} (current)`
          : `Switch to ${workspace.name}`,
      onSelect: () => void handleSwitch(workspace.id),
    })),
    { label: 'Create workspace…', onSelect: showWelcome },
  ];

  const isExpanded = (key: string) => expandedTopics[key] !== false;
  const sortedProjects = [...projects].sort(
    (a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id),
  );
  const unassigned = sortedProjects.filter((project) => project.topicId === null);
  const isCurrentProject = (id: string) => route.kind === 'project' && route.id === id;
  const projectButton = (project: (typeof sortedProjects)[number]) => (
    <button
      key={project.id}
      type="button"
      className="nav-item"
      aria-current={isCurrentProject(project.id) ? 'page' : undefined}
      onClick={() => void openProject(project.id)}
    >
      <span className="label">{project.name}</span>
      {project.status === 'archived' ? <span className="count">Archived</span> : null}
    </button>
  );

  const onSplitterKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      setSidebarWidth(sidebarWidth - SIDEBAR_STEP);
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      setSidebarWidth(sidebarWidth + SIDEBAR_STEP);
    } else if (event.key === 'Home') {
      event.preventDefault();
      setSidebarWidth(SIDEBAR_MIN);
    } else if (event.key === 'End') {
      event.preventDefault();
      setSidebarWidth(SIDEBAR_MAX);
    }
  };

  const onSplitterPointerDown = (event: ReactPointerEvent<HTMLButtonElement>) => {
    event.preventDefault();
    const startX = event.clientX;
    const startWidth = sidebarWidth;
    const onMove = (moveEvent: PointerEvent) => {
      setSidebarWidth(startWidth + (moveEvent.clientX - startX));
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  };

  return (
    <div className="app-shell">
      <header className="toolbar">
        <button
          type="button"
          className="btn btn-ghost btn-icon narrow-only"
          aria-label="Open navigation"
          onClick={() => setSidebarOpen(!sidebarOpen)}
        >
          <MenuIcon size={18} aria-hidden="true" />
        </button>
        <Menu
          label="Switch workspace"
          triggerClassName="btn btn-ghost"
          trigger={
            <>
              <span>Kivo</span>
              <span className="secondary">/ {activeWorkspace?.name ?? 'No workspace'}</span>
              <ChevronDown size={14} aria-hidden="true" />
            </>
          }
          items={workspaceItems}
        />
        <button
          type="button"
          className="btn"
          onClick={() => setPaletteOpen(true)}
          aria-label="Search actions"
          style={{ minWidth: 190, justifyContent: 'space-between' }}
        >
          <span className="action-row" style={{ gap: 6 }}>
            <Search size={16} aria-hidden="true" />
            <span>Search actions</span>
          </span>
          <span className="secondary">Ctrl K</span>
        </button>
        <span className="spacer" />
        <button
          type="button"
          className="btn btn-primary"
          onClick={() => openProjectForm({ mode: 'create' })}
        >
          <Plus size={16} aria-hidden="true" />
          <span>New project</span>
        </button>
      </header>

      <div className="shell-body">
        <aside
          id="kivo-sidebar"
          ref={navRef}
          tabIndex={-1}
          className={`sidebar${sidebarOpen ? ' drawer-open' : ''}`}
          style={{ width: sidebarWidth }}
          aria-label="Sidebar"
        >
          <nav className="sidebar-nav" aria-label="Workspace navigation">
            <button
              type="button"
              className="nav-item"
              aria-current={route.kind === 'home' ? 'page' : undefined}
              onClick={() => setRoute({ kind: 'home' })}
            >
              <HomeIcon size={16} aria-hidden="true" />
              <span className="label">Home</span>
            </button>

            <div className="nav-section-label">
              <button
                type="button"
                className="nav-item"
                aria-expanded={isExpanded('projects-section')}
                onClick={() => toggleTopic('projects-section')}
              >
                {isExpanded('projects-section') ? (
                  <ChevronDown size={14} aria-hidden="true" />
                ) : (
                  <ChevronRight size={14} aria-hidden="true" />
                )}
                <span className="label">Projects</span>
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-icon"
                aria-label="Add project"
                onClick={() => openProjectForm({ mode: 'create' })}
              >
                <Plus size={16} aria-hidden="true" />
              </button>
            </div>

            {isExpanded('projects-section') ? (
              topics.length === 0 && unassigned.length === 0 ? (
                <p className="secondary" style={{ padding: '4px 8px' }}>
                  No projects yet.
                </p>
              ) : (
                <>
                  {topics.map((topic) => {
                    const items = sortedProjects.filter((project) => project.topicId === topic.id);
                    const open = isExpanded(topic.id);
                    return (
                      <div key={topic.id}>
                        <div className="nav-topic-row">
                          <button
                            type="button"
                            className="nav-topic"
                            aria-expanded={open}
                            onClick={() => toggleTopic(topic.id)}
                          >
                            {open ? (
                              <ChevronDown size={14} aria-hidden="true" />
                            ) : (
                              <ChevronRight size={14} aria-hidden="true" />
                            )}
                            <span className="label">{topic.name}</span>
                            <span className="count">{items.length}</span>
                          </button>
                          <Menu
                            label={`Actions for topic ${topic.name}`}
                            trigger={<MoreHorizontal size={14} aria-hidden="true" />}
                            items={[
                              {
                                label: 'Edit topic',
                                onSelect: () => openTopicForm({ mode: 'edit', id: topic.id }),
                              },
                              {
                                label: 'Move topic to Trash',
                                danger: true,
                                onSelect: () => {
                                  void trashTopic(topic.id).catch((error) =>
                                    setLastError(problemOf(error)),
                                  );
                                },
                              },
                            ]}
                          />
                        </div>
                        {open ? <div className="nav-nested">{items.map(projectButton)}</div> : null}
                      </div>
                    );
                  })}
                  {unassigned.length > 0 ? (
                    <div>
                      <button
                        type="button"
                        className="nav-topic"
                        aria-expanded={isExpanded('__unassigned')}
                        onClick={() => toggleTopic('__unassigned')}
                      >
                        {isExpanded('__unassigned') ? (
                          <ChevronDown size={14} aria-hidden="true" />
                        ) : (
                          <ChevronRight size={14} aria-hidden="true" />
                        )}
                        <span className="label">Unassigned</span>
                        <span className="count">{unassigned.length}</span>
                      </button>
                      {isExpanded('__unassigned') ? (
                        <div className="nav-nested">{unassigned.map(projectButton)}</div>
                      ) : null}
                    </div>
                  ) : null}
                </>
              )
            ) : null}
          </nav>
          <div className="sidebar-footer">
            <button
              type="button"
              className="nav-item"
              aria-current={route.kind === 'trash' ? 'page' : undefined}
              onClick={() => setRoute({ kind: 'trash' })}
            >
              <Trash2 size={16} aria-hidden="true" />
              <span className="label">Trash</span>
            </button>
            <button
              type="button"
              className="nav-item"
              aria-current={route.kind === 'settings' ? 'page' : undefined}
              onClick={() => setRoute({ kind: 'settings' })}
            >
              <SettingsIcon size={16} aria-hidden="true" />
              <span className="label">Settings</span>
            </button>
          </div>
        </aside>

        <button
          type="button"
          className="splitter splitter-sidebar"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize navigation"
          aria-valuenow={sidebarWidth}
          aria-valuemin={SIDEBAR_MIN}
          aria-valuemax={SIDEBAR_MAX}
          onKeyDown={onSplitterKeyDown}
          onDoubleClick={() => setSidebarWidth(SIDEBAR_DEFAULT)}
          onPointerDown={onSplitterPointerDown}
        />

        {route.kind === 'projects' || route.kind === 'project' ? (
          <ProjectsList
            selectedId={route.kind === 'project' ? route.id : null}
            listOnly={route.kind === 'projects'}
          />
        ) : null}

        <main
          id="kivo-main"
          ref={mainRef}
          tabIndex={-1}
          className={`main-pane${route.kind === 'projects' ? ' content-hidden' : ''}`}
        >
          {loadingWorkspace && projects.length === 0 && topics.length === 0 ? (
            <div className="content" aria-busy="true">
              <p className="secondary">Loading workspace…</p>
            </div>
          ) : route.kind === 'home' ? (
            <Home />
          ) : route.kind === 'projects' ? (
            <div className="content">
              <div className="section">
                <h1>Projects</h1>
                <p className="secondary">Select a project to see its details, or create a new one.</p>
              </div>
              <div>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => openProjectForm({ mode: 'create' })}
                >
                  <Plus size={16} aria-hidden="true" />
                  Create a project
                </button>
              </div>
            </div>
          ) : route.kind === 'project' ? (
            <ProjectOverview projectId={route.id} />
          ) : route.kind === 'trash' ? (
            <TrashView />
          ) : (
            <SettingsView />
          )}
        </main>
      </div>

      <footer className="status-bar">
        <span>{context ? `Local workspace · ${activeWorkspace?.name ?? ''}` : 'No workspace open'}</span>
        <span className="spacer" />
        <span role="status" aria-live="polite">
          {loadingWorkspace ? 'Loading workspace…' : statusText}
        </span>
      </footer>

      {undo ? (
        <div className="toast" role="status" aria-live="polite">
          <span>{undo.label}</span>
          <button type="button" className="btn btn-compact" onClick={() => void runUndo()}>
            Undo
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Dismiss notification"
            onClick={dismissUndo}
          >
            <X size={14} aria-hidden="true" />
          </button>
        </div>
      ) : null}

      {lastError ? (
        <div className="toast" role="alert" style={{ bottom: undo ? 84 : 40 }}>
          <span>{lastError.message}</span>
          <span className="secondary mono">{lastError.correlationId}</span>
          <button type="button" className="btn btn-compact" onClick={() => setLastError(null)}>
            Dismiss
          </button>
        </div>
      ) : null}

      <CommandPalette />
      <ProjectFormDialog />
      <TopicFormDialog />
    </div>
  );
}
