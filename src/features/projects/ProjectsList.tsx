import { Plus } from 'lucide-react';
import { useAppStore, type ArchiveFilter } from '../../app/store';

interface ProjectsListProps {
  selectedId?: string | null;
  listOnly?: boolean;
}

const FILTERS: { value: ArchiveFilter; label: string }[] = [
  { value: 'active', label: 'Active' },
  { value: 'archived', label: 'Archived' },
  { value: 'all', label: 'All' },
];

/** Contextual project list pane shared by the Projects and project routes. */
export function ProjectsList({ selectedId = null, listOnly = false }: ProjectsListProps) {
  const projects = useAppStore((state) => state.projects);
  const filterText = useAppStore((state) => state.filterText);
  const archiveFilter = useAppStore((state) => state.archiveFilter);
  const setFilterText = useAppStore((state) => state.setFilterText);
  const setArchiveFilter = useAppStore((state) => state.setArchiveFilter);
  const openProject = useAppStore((state) => state.openProject);
  const openProjectForm = useAppStore((state) => state.openProjectForm);
  const openTopicForm = useAppStore((state) => state.openTopicForm);

  const needle = filterText.trim().toLowerCase();
  const filtered = projects
    .filter((project) => {
      if (archiveFilter === 'active' && project.status !== 'active') return false;
      if (archiveFilter === 'archived' && project.status !== 'archived') return false;
      return true;
    })
    .filter((project) => {
      if (!needle) return true;
      return (
        project.name.toLowerCase().includes(needle) ||
        (project.topicName ?? '').toLowerCase().includes(needle) ||
        project.tags.some((tag) => tag.toLowerCase().includes(needle))
      );
    })
    .sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id));

  const hasAnyFilter = needle.length > 0 || archiveFilter !== 'all';
  const clearFilters = () => {
    setFilterText('');
    setArchiveFilter('all');
  };

  return (
    <aside
      className={`list-pane${listOnly ? ' list-only' : ''}`}
      aria-label="Projects"
    >
      <div className="list-toolbar">
        <div className="section-header">
          <h2>Projects</h2>
          <div className="action-row">
            <button
              type="button"
              className="btn btn-compact"
              onClick={() => openTopicForm({ mode: 'create' })}
            >
              <Plus size={14} aria-hidden="true" />
              New topic
            </button>
            <button
              type="button"
              className="btn btn-primary btn-compact"
              onClick={() => openProjectForm({ mode: 'create' })}
            >
              <Plus size={14} aria-hidden="true" />
              New project
            </button>
          </div>
        </div>
        <label className="field-label" htmlFor="project-filter">
          Filter projects
        </label>
        <input
          id="project-filter"
          className="input"
          type="search"
          placeholder="Filter by name, tag or topic"
          value={filterText}
          onChange={(event) => setFilterText(event.target.value)}
          autoComplete="off"
        />
        <div className="segmented" role="group" aria-label="Archive filter">
          {FILTERS.map((filter) => (
            <button
              key={filter.value}
              type="button"
              aria-pressed={archiveFilter === filter.value}
              onClick={() => setArchiveFilter(filter.value)}
            >
              {filter.label}
            </button>
          ))}
        </div>
      </div>
      <div className="list-rows">
        {projects.length === 0 ? (
          <div className="empty-state">
            <span>No projects yet.</span>
            <button
              type="button"
              className="btn btn-compact"
              onClick={() => openProjectForm({ mode: 'create' })}
            >
              Create a project
            </button>
          </div>
        ) : filtered.length === 0 ? (
          <div className="empty-state">
            <span>No projects match this filter.</span>
            {hasAnyFilter ? (
              <button type="button" className="btn btn-compact" onClick={clearFilters}>
                Clear filters
              </button>
            ) : null}
          </div>
        ) : (
          filtered.map((project) => (
            <button
              key={project.id}
              type="button"
              className="row"
              aria-current={selectedId === project.id ? 'true' : undefined}
              onClick={() => void openProject(project.id)}
            >
              <span className="row-main">
                <span className="row-title">{project.name}</span>
                <span className="row-meta">
                  {project.topicName ?? 'Unassigned'}
                  {project.status === 'archived' ? ' · Archived' : ''}
                </span>
              </span>
            </button>
          ))
        )}
      </div>
    </aside>
  );
}
