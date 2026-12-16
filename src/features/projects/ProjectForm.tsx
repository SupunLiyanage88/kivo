import { useRef, useState, type FormEvent } from 'react';
import { X } from 'lucide-react';
import { problemOf, useAppStore, type ProjectDraft } from '../../app/store';
import type { Problem, Project, Topic } from '../../services/types';
import { Dialog } from '../../components/ui/Dialog';
import { ProblemAlert } from '../../components/ProblemAlert';

interface FieldErrors {
  name?: string;
  description?: string;
  tags?: string;
  topicId?: string;
}

interface ProjectFormProps {
  existing?: Project;
  topics: Topic[];
  onClose: () => void;
  save: (draft: ProjectDraft) => Promise<Project>;
}

function ProjectForm({ existing, topics, onClose, save }: ProjectFormProps) {
  const isEdit = Boolean(existing);
  const [name, setName] = useState(existing?.name ?? '');
  const [description, setDescription] = useState(existing?.description ?? '');
  const [topicId, setTopicId] = useState(existing?.topicId ?? '');
  const [tags, setTags] = useState<string[]>(existing?.tags ?? []);
  const [tagInput, setTagInput] = useState('');
  const [errors, setErrors] = useState<FieldErrors>({});
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const nameRef = useRef<HTMLInputElement>(null);
  const descriptionRef = useRef<HTMLTextAreaElement>(null);
  const tagsRef = useRef<HTMLInputElement>(null);
  const topicRef = useRef<HTMLSelectElement>(null);

  const focusField = (errorsToFocus: FieldErrors) => {
    if (errorsToFocus.name) nameRef.current?.focus();
    else if (errorsToFocus.description) descriptionRef.current?.focus();
    else if (errorsToFocus.tags) tagsRef.current?.focus();
    else if (errorsToFocus.topicId) topicRef.current?.focus();
  };

  const addTag = () => {
    const value = tagInput.trim();
    if (!value) return;
    if (tags.length >= 20) {
      setErrors((current) => ({ ...current, tags: 'Use at most 20 tags.' }));
      return;
    }
    if (value.length > 40) {
      setErrors((current) => ({ ...current, tags: 'Use 40 characters or fewer for each tag.' }));
      return;
    }
    if (!tags.some((tag) => tag.toLowerCase() === value.toLowerCase())) {
      setTags((current) => [...current, value]);
    }
    setTagInput('');
    setErrors((current) => ({ ...current, tags: undefined }));
  };

  const removeTag = (tag: string) => {
    setTags((current) => current.filter((existingTag) => existingTag !== tag));
  };

  const submit = async (event?: FormEvent) => {
    event?.preventDefault();
    if (busyRef.current) return;
    const nextErrors: FieldErrors = {};
    const trimmedName = name.trim();
    if (!trimmedName) nextErrors.name = 'Enter a project name.';
    else if (trimmedName.length > 100) nextErrors.name = 'Use 100 characters or fewer.';
    if (description.trim().length > 4000) nextErrors.description = 'Use 4000 characters or fewer.';
    if (tags.length > 20) nextErrors.tags = 'Use at most 20 tags.';
    if (Object.keys(nextErrors).length > 0) {
      setErrors(nextErrors);
      setProblem(null);
      focusField(nextErrors);
      return;
    }
    busyRef.current = true;
    setBusy(true);
    setErrors({});
    setProblem(null);
    try {
      await save({
        ...(existing ? { id: existing.id } : {}),
        name: trimmedName,
        description: description.trim(),
        topicId: topicId ? topicId : null,
        tags,
      });
    } catch (error) {
      const next = problemOf(error);
      if (next.field === 'name') {
        setErrors({ name: next.message });
        nameRef.current?.focus();
      } else if (next.field === 'description') {
        setErrors({ description: next.message });
        descriptionRef.current?.focus();
      } else if (next.field === 'tags') {
        setErrors({ tags: next.message });
        tagsRef.current?.focus();
      } else if (next.field === 'topicId') {
        setErrors({ topicId: next.message });
        topicRef.current?.focus();
      } else {
        setProblem(next);
      }
      busyRef.current = false;
      setBusy(false);
    }
  };

  return (
    <Dialog
      title={isEdit ? 'Edit project' : 'New project'}
      onClose={onClose}
      initialFocusRef={nameRef}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button
            type="submit"
            form="project-form"
            className="btn btn-primary"
            disabled={busy}
            aria-busy={busy || undefined}
          >
            {busy ? 'Saving…' : isEdit ? 'Save changes' : 'Create project'}
          </button>
        </>
      }
    >
      <form
        id="project-form"
        onSubmit={(event) => void submit(event)}
        noValidate
        style={{ display: 'flex', flexDirection: 'column', gap: 16 }}
      >
        <div className="field">
          <label className="field-label" htmlFor="project-name">
            Name
          </label>
          <input
            id="project-name"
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
            aria-invalid={errors.name ? true : undefined}
            aria-describedby={errors.name ? 'project-name-error' : undefined}
          />
          {errors.name ? (
            <p className="field-error" id="project-name-error" role="alert">
              {errors.name}
            </p>
          ) : null}
        </div>
        <div className="field">
          <label className="field-label" htmlFor="project-description">
            Description
          </label>
          <textarea
            id="project-description"
            ref={descriptionRef}
            className="textarea"
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            aria-invalid={errors.description ? true : undefined}
            aria-describedby={errors.description ? 'project-description-error' : undefined}
          />
          {errors.description ? (
            <p className="field-error" id="project-description-error" role="alert">
              {errors.description}
            </p>
          ) : null}
        </div>
        <div className="field">
          <label className="field-label" htmlFor="project-topic">
            Topic
          </label>
          <select
            id="project-topic"
            ref={topicRef}
            className="select"
            value={topicId}
            onChange={(event) => setTopicId(event.target.value)}
            aria-invalid={errors.topicId ? true : undefined}
          >
            <option value="">No topic</option>
            {topics.map((topic) => (
              <option key={topic.id} value={topic.id}>
                {topic.name}
              </option>
            ))}
          </select>
          {errors.topicId ? (
            <p className="field-error" role="alert">
              {errors.topicId}
            </p>
          ) : null}
        </div>
        <div className="field">
          <label className="field-label" htmlFor="project-tags">
            Tags
          </label>
          <div className="tag-editor">
            {tags.map((tag) => (
              <span className="chip" key={tag}>
                {tag}
                <button
                  type="button"
                  aria-label={`Remove tag ${tag}`}
                  onClick={() => removeTag(tag)}
                >
                  <X size={12} aria-hidden="true" />
                </button>
              </span>
            ))}
            <input
              id="project-tags"
              ref={tagsRef}
              value={tagInput}
              onChange={(event) => setTagInput(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter' || event.key === ',') {
                  event.preventDefault();
                  addTag();
                }
              }}
              placeholder={tags.length === 0 ? 'Add a tag and press Enter' : 'Add another tag'}
              aria-describedby="project-tags-help"
              autoComplete="off"
            />
          </div>
          <p className="field-help" id="project-tags-help">
            Press Enter to add a tag. Up to 20 tags, 40 characters each.
          </p>
          {errors.tags ? (
            <p className="field-error" role="alert">
              {errors.tags}
            </p>
          ) : null}
        </div>
        {problem ? <ProblemAlert problem={problem} /> : null}
      </form>
    </Dialog>
  );
}

/** Mounts the active project form dialog from store state. */
export function ProjectFormDialog() {
  const form = useAppStore((state) => state.projectForm);
  const projects = useAppStore((state) => state.projects);
  const topics = useAppStore((state) => state.topics);
  const saveProject = useAppStore((state) => state.saveProject);
  const openProjectForm = useAppStore((state) => state.openProjectForm);

  if (!form) return null;
  const existing = form.mode === 'edit' ? projects.find((project) => project.id === form.id) : undefined;

  if (form.mode === 'edit' && !existing) {
    return (
      <Dialog title="Edit project" onClose={() => openProjectForm(null)}>
        <p className="secondary">This project no longer exists in this workspace.</p>
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={() => openProjectForm(null)}>
            Close
          </button>
        </div>
      </Dialog>
    );
  }

  return (
    <ProjectForm
      key={form.mode === 'edit' ? form.id : 'new'}
      existing={existing}
      topics={topics}
      onClose={() => openProjectForm(null)}
      save={saveProject}
    />
  );
}
