import { MoreHorizontal, Plus } from 'lucide-react';
import { problemOf, useAppStore } from '../../app/store';
import type { Project } from '../../services/types';
import { Menu } from '../../components/ui/Menu';
import { formatDay } from '../../app/format';

/** Home: eight most recently opened projects, pins stored per device, workspace status. */
export function Home() {
  const projects = useAppStore((state) => state.projects);
  const recentIds = useAppStore((state) => state.recentIds);
  const pinnedIds = useAppStore((state) => state.pinnedIds);
  const openProject = useAppStore((state) => state.openProject);
  const setRoute = useAppStore((state) => state.setRoute);
  const openProjectForm = useAppStore((state) => state.openProjectForm);
  const togglePin = useAppStore((state) => state.togglePin);
  const archiveProject = useAppStore((state) => state.archiveProject);
  const trashProject = useAppStore((state) => state.trashProject);
  const setLastError = useAppStore((state) => state.setLastError);

  const byId = new Map(projects.map((project) => [project.id, project]));
  const recent = recentIds
    .map((id) => byId.get(id))
    .filter((project): project is Project => Boolean(project))
    .slice(0, 8);
  const pinned = pinnedIds
    .map((id) => byId.get(id))
    .filter((project): project is Project => Boolean(project));

  const renderRow = (project: Project) => {
    const meta = [
      project.topicName ?? 'Unassigned',
      project.status === 'archived' ? 'Archived' : null,
      formatDay(project.updatedAt),
    ]
      .filter(Boolean)
      .join(' · ');
    const isPinned = pinnedIds.includes(project.id);
    return (
      <div className="row" key={project.id}>
        <button type="button" className="row-main" onClick={() => void openProject(project.id)}>
          <span className="row-title">{project.name}</span>
          <span className="row-meta">{meta}</span>
        </button>
        <Menu
          label={`Actions for ${project.name}`}
          trigger={<MoreHorizontal size={16} aria-hidden="true" />}
          items={[
            { label: 'Open', onSelect: () => void openProject(project.id) },
            {
              label: isPinned ? 'Unpin project' : 'Pin project',
              onSelect: () => void togglePin(project.id),
            },
            {
              label: project.status === 'archived' ? 'Unarchive' : 'Archive',
              onSelect: () => void archiveProject(project.id, project.status !== 'archived'),
            },
            {
              label: 'Move to Trash',
              danger: true,
              onSelect: () => {
                void trashProject(project.id).catch((error) => setLastError(problemOf(error)));
              },
            },
          ]}
        />
      </div>
    );
  };

  return (
    <div className="content">
      <div className="section">
        <h1>Welcome back</h1>
        <p className="secondary">Pick up where you left off. Everything is stored on this device.</p>
      </div>

      <section className="section" aria-labelledby="recent-projects-heading">
        <div className="section-header">
          <h2 id="recent-projects-heading">Recent projects</h2>
          <button
            type="button"
            className="btn btn-ghost btn-compact"
            onClick={() => setRoute({ kind: 'projects' })}
          >
            See all
          </button>
        </div>
        {recent.length === 0 ? (
          <div className="empty-state">
            <span>No recent projects yet.</span>
            <button
              type="button"
              className="btn btn-compact"
              onClick={() => openProjectForm({ mode: 'create' })}
            >
              <Plus size={14} aria-hidden="true" />
              Create a project
            </button>
          </div>
        ) : (
          <div className="list-rows" style={{ padding: 0 }}>
            {recent.map(renderRow)}
          </div>
        )}
      </section>

      <section className="section" aria-labelledby="pinned-projects-heading">
        <h2 id="pinned-projects-heading">Pinned projects</h2>
        {pinned.length === 0 ? (
          <p className="secondary">Pin a project from its menu.</p>
        ) : (
          <div className="list-rows" style={{ padding: 0 }}>
            {pinned.map(renderRow)}
          </div>
        )}
      </section>

      <section className="section" aria-labelledby="local-workspace-heading">
        <h2 id="local-workspace-heading">Local workspace</h2>
        <p className="secondary">Ready · works offline, no account needed.</p>
      </section>
    </div>
  );
}
