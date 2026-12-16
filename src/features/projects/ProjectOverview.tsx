import { useEffect, useRef } from 'react';
import { problemOf, useAppStore } from '../../app/store';
import { formatDateTime } from '../../app/format';

/** Project overview: title, status, topic, description, tags, timestamps and overflow actions. */
export function ProjectOverview({ projectId }: { projectId: string }) {
  const project = useAppStore((state) => state.projects.find((item) => item.id === projectId));
  const pinned = useAppStore((state) => state.pinnedIds.includes(projectId));
  const headingTick = useAppStore((state) => state.headingFocusTick);
  const openProjectForm = useAppStore((state) => state.openProjectForm);
  const togglePin = useAppStore((state) => state.togglePin);
  const archiveProject = useAppStore((state) => state.archiveProject);
  const trashProject = useAppStore((state) => state.trashProject);
  const setLastError = useAppStore((state) => state.setLastError);
  const setRoute = useAppStore((state) => state.setRoute);

  const headingRef = useRef<HTMLHeadingElement>(null);
  const editRef = useRef<HTMLButtonElement>(null);

  // After Save (create or edit) focus moves to the project heading.
  useEffect(() => {
    headingRef.current?.focus();
  }, [projectId, headingTick]);

  // F2 renames the current item outside editors.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'F2' || event.ctrlKey || event.metaKey || event.altKey) return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
        return;
      }
      if (document.querySelector('[role="dialog"]')) return;
      event.preventDefault();
      editRef.current?.focus();
      openProjectForm({ mode: 'edit', id: projectId });
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [projectId, openProjectForm]);

  if (!project) {
    return (
      <div className="content">
        <h1 tabIndex={-1} ref={headingRef}>
          Project not found
        </h1>
        <p className="secondary">This project is no longer in this workspace.</p>
        <div>
          <button type="button" className="btn" onClick={() => setRoute({ kind: 'projects' })}>
            Back to projects
          </button>
        </div>
      </div>
    );
  }

  const handleTrash = async () => {
    try {
      await trashProject(project.id);
    } catch (error) {
      setLastError(problemOf(error));
    }
  };

  return (
    <div className="content">
      <nav className="secondary action-row" aria-label="Breadcrumb">
        <button
          type="button"
          className="btn btn-ghost btn-compact"
          onClick={() => setRoute({ kind: 'projects' })}
        >
          Projects
        </button>
        <span aria-hidden="true">/</span>
        <span>{project.topicName ?? 'Unassigned'}</span>
        <span aria-hidden="true">/</span>
        <span aria-current="page">{project.name}</span>
      </nav>

      <div className="content-header">
        <div className="section">
          <h1 ref={headingRef} tabIndex={-1}>
            {project.name}
          </h1>
          <div className="action-row">
            <span className="badge">{project.status === 'archived' ? 'Archived' : 'Active'}</span>
            <span className="badge">{project.topicName ?? 'Unassigned'}</span>
          </div>
        </div>
        <div className="action-row">
          <button
            ref={editRef}
            type="button"
            className="btn"
            onClick={() => openProjectForm({ mode: 'edit', id: project.id })}
          >
            Edit project
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => void archiveProject(project.id, project.status !== 'archived')}
          >
            {project.status === 'archived' ? 'Unarchive' : 'Archive'}
          </button>
          <button
            type="button"
            className="btn"
            aria-pressed={pinned}
            onClick={() => void togglePin(project.id)}
          >
            {pinned ? 'Unpin' : 'Pin'}
          </button>
          <button type="button" className="btn btn-danger" onClick={() => void handleTrash()}>
            Move to Trash
          </button>
        </div>
      </div>

      <section className="section" aria-labelledby="project-description-heading">
        <h2 id="project-description-heading">Description</h2>
        {project.description ? (
          <p>{project.description}</p>
        ) : (
          <p className="secondary">No description yet. Use Edit project to add one.</p>
        )}
      </section>

      <section className="section" aria-labelledby="project-tags-heading">
        <h2 id="project-tags-heading">Tags</h2>
        {project.tags.length === 0 ? (
          <p className="secondary">No tags yet. Use Edit project to add tags.</p>
        ) : (
          <div className="action-row">
            {project.tags.map((tag) => (
              <span className="badge" key={tag}>
                {tag}
              </span>
            ))}
          </div>
        )}
      </section>

      <section className="section" aria-labelledby="project-details-heading">
        <h2 id="project-details-heading">Details</h2>
        <dl className="details-grid">
          <dt>Folder</dt>
          <dd className="mono">Projects/{project.folderKey}</dd>
          <dt>Created</dt>
          <dd>{formatDateTime(project.createdAt)}</dd>
          <dt>Updated</dt>
          <dd>{formatDateTime(project.updatedAt)}</dd>
        </dl>
      </section>
    </div>
  );
}
