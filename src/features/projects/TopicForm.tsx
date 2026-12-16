import { useRef, useState, type FormEvent } from 'react';
import { problemOf, useAppStore, type TopicDraft } from '../../app/store';
import type { Problem, Topic } from '../../services/types';
import { Dialog } from '../../components/ui/Dialog';
import { ProblemAlert } from '../../components/ProblemAlert';

const COLOR_OPTIONS: { value: string; label: string }[] = [
  { value: '', label: 'No colour' },
  { value: 'blue', label: 'Blue' },
  { value: 'teal', label: 'Teal' },
  { value: 'violet', label: 'Violet' },
  { value: 'amber', label: 'Amber' },
  { value: 'rose', label: 'Rose' },
];

interface TopicFieldErrors {
  name?: string;
  description?: string;
  colorToken?: string;
}

interface TopicFormProps {
  existing?: Topic;
  onClose: () => void;
  save: (draft: TopicDraft) => Promise<Topic>;
}

function TopicForm({ existing, onClose, save }: TopicFormProps) {
  const isEdit = Boolean(existing);
  const [name, setName] = useState(existing?.name ?? '');
  const [description, setDescription] = useState(existing?.description ?? '');
  const [colorToken, setColorToken] = useState(existing?.colorToken ?? '');
  const [errors, setErrors] = useState<TopicFieldErrors>({});
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const nameRef = useRef<HTMLInputElement>(null);
  const descriptionRef = useRef<HTMLTextAreaElement>(null);
  const colorRef = useRef<HTMLSelectElement>(null);

  const submit = async (event?: FormEvent) => {
    event?.preventDefault();
    if (busyRef.current) return;
    const nextErrors: TopicFieldErrors = {};
    const trimmed = name.trim();
    if (!trimmed) nextErrors.name = 'Enter a topic name.';
    else if (trimmed.length > 100) nextErrors.name = 'Use 100 characters or fewer.';
    if (description.trim().length > 4000) nextErrors.description = 'Use 4000 characters or fewer.';
    if (Object.keys(nextErrors).length > 0) {
      setErrors(nextErrors);
      setProblem(null);
      if (nextErrors.name) nameRef.current?.focus();
      else if (nextErrors.description) descriptionRef.current?.focus();
      return;
    }
    busyRef.current = true;
    setBusy(true);
    setErrors({});
    setProblem(null);
    try {
      await save({
        ...(existing ? { id: existing.id } : {}),
        name: trimmed,
        description: description.trim(),
        colorToken: colorToken ? colorToken : null,
      });
    } catch (error) {
      const next = problemOf(error);
      if (next.field === 'name') {
        setErrors({ name: next.message });
        nameRef.current?.focus();
      } else if (next.field === 'description') {
        setErrors({ description: next.message });
        descriptionRef.current?.focus();
      } else if (next.field === 'colorToken') {
        setErrors({ colorToken: next.message });
        colorRef.current?.focus();
      } else {
        setProblem(next);
      }
      busyRef.current = false;
      setBusy(false);
    }
  };

  return (
    <Dialog
      title={isEdit ? 'Edit topic' : 'New topic'}
      onClose={onClose}
      initialFocusRef={nameRef}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            Cancel
          </button>
          <button
            type="submit"
            form="topic-form"
            className="btn btn-primary"
            disabled={busy}
            aria-busy={busy || undefined}
          >
            {busy ? 'Saving…' : isEdit ? 'Save changes' : 'Create topic'}
          </button>
        </>
      }
    >
      <form
        id="topic-form"
        onSubmit={(event) => void submit(event)}
        noValidate
        style={{ display: 'flex', flexDirection: 'column', gap: 16 }}
      >
        <div className="field">
          <label className="field-label" htmlFor="topic-name">
            Topic name
          </label>
          <input
            id="topic-name"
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
            aria-describedby={errors.name ? 'topic-name-error' : undefined}
          />
          {errors.name ? (
            <p className="field-error" id="topic-name-error" role="alert">
              {errors.name}
            </p>
          ) : null}
        </div>
        <div className="field">
          <label className="field-label" htmlFor="topic-description">
            Description
          </label>
          <textarea
            id="topic-description"
            ref={descriptionRef}
            className="textarea"
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            aria-invalid={errors.description ? true : undefined}
          />
          {errors.description ? (
            <p className="field-error" role="alert">
              {errors.description}
            </p>
          ) : null}
        </div>
        <div className="field">
          <label className="field-label" htmlFor="topic-color">
            Colour
          </label>
          <select
            id="topic-color"
            ref={colorRef}
            className="select"
            value={colorToken}
            onChange={(event) => setColorToken(event.target.value)}
          >
            {COLOR_OPTIONS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
          {errors.colorToken ? (
            <p className="field-error" role="alert">
              {errors.colorToken}
            </p>
          ) : null}
        </div>
        {problem ? <ProblemAlert problem={problem} /> : null}
      </form>
    </Dialog>
  );
}

/** Mounts the active topic form dialog from store state. */
export function TopicFormDialog() {
  const form = useAppStore((state) => state.topicForm);
  const topics = useAppStore((state) => state.topics);
  const saveTopic = useAppStore((state) => state.saveTopic);
  const openTopicForm = useAppStore((state) => state.openTopicForm);

  if (!form) return null;
  const existing = form.mode === 'edit' ? topics.find((topic) => topic.id === form.id) : undefined;

  if (form.mode === 'edit' && !existing) {
    return (
      <Dialog title="Edit topic" onClose={() => openTopicForm(null)}>
        <p className="secondary">This topic no longer exists in this workspace.</p>
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={() => openTopicForm(null)}>
            Close
          </button>
        </div>
      </Dialog>
    );
  }

  return (
    <TopicForm
      key={form.mode === 'edit' ? form.id : 'new'}
      existing={existing}
      onClose={() => openTopicForm(null)}
      save={saveTopic}
    />
  );
}
