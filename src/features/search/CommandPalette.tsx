import { useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { useAppStore } from '../../app/store';
import { useUiStore } from '../../app/uiStore';
import { Dialog } from '../../components/ui/Dialog';

interface PaletteAction {
  id: string;
  label: string;
  shortcut?: string;
  run: () => void;
}

function PaletteInner() {
  const setPaletteOpen = useAppStore((state) => state.setPaletteOpen);
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);

  const actions = useMemo<PaletteAction[]>(() => {
    const store = useAppStore.getState();
    return [
      { id: 'home', label: 'Go to Home', run: () => store.setRoute({ kind: 'home' }) },
      { id: 'projects', label: 'Go to Projects', run: () => store.setRoute({ kind: 'projects' }) },
      { id: 'new-project', label: 'New project', run: () => store.openProjectForm({ mode: 'create' }) },
      { id: 'new-topic', label: 'New topic', run: () => store.openTopicForm({ mode: 'create' }) },
      { id: 'trash', label: 'Go to Trash', run: () => store.setRoute({ kind: 'trash' }) },
      { id: 'settings', label: 'Go to Settings', shortcut: 'Ctrl+,', run: () => store.setRoute({ kind: 'settings' }) },
      {
        id: 'theme',
        label: 'Toggle dark or light theme',
        run: () => {
          const ui = useUiStore.getState();
          ui.setTheme(ui.theme === 'light' ? 'dark' : 'light');
        },
      },
    ];
  }, []);

  const needle = query.trim().toLowerCase();
  const filtered = actions.filter((action) => action.label.toLowerCase().includes(needle));
  const boundedIndex = filtered.length === 0 ? 0 : Math.min(activeIndex, filtered.length - 1);

  const execute = (action: PaletteAction | undefined) => {
    if (!action) return;
    setPaletteOpen(false);
    action.run();
  };

  const handleInputKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      if (filtered.length > 0) setActiveIndex((boundedIndex + 1) % filtered.length);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      if (filtered.length > 0) setActiveIndex((boundedIndex - 1 + filtered.length) % filtered.length);
    } else if (event.key === 'Enter') {
      event.preventDefault();
      execute(filtered[boundedIndex]);
    }
  };

  return (
    <Dialog title="Search actions" onClose={() => setPaletteOpen(false)} initialFocusRef={inputRef}>
      <div className="field">
        <label className="field-label" htmlFor="palette-query">
          Action
        </label>
        <input
          id="palette-query"
          ref={inputRef}
          className="input"
          placeholder="Type to filter actions"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActiveIndex(0);
          }}
          onKeyDown={handleInputKeyDown}
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-list"
          aria-activedescendant={filtered[boundedIndex] ? `palette-option-${filtered[boundedIndex]?.id}` : undefined}
          autoComplete="off"
        />
      </div>
      <div className="palette-list" id="palette-list" role="listbox" aria-label="Actions">
        {filtered.length === 0 ? (
          <p className="secondary">No actions match.</p>
        ) : (
          filtered.map((action, index) => (
            <button
              key={action.id}
              id={`palette-option-${action.id}`}
              type="button"
              role="option"
              aria-selected={index === boundedIndex}
              className="palette-item"
              onMouseEnter={() => setActiveIndex(index)}
              onClick={() => execute(action)}
            >
              {action.label}
              {action.shortcut ? <span className="shortcut">{action.shortcut}</span> : null}
            </button>
          ))
        )}
      </div>
    </Dialog>
  );
}

/** Command palette for currently implemented actions only. */
export function CommandPalette() {
  const open = useAppStore((state) => state.paletteOpen);
  if (!open) return null;
  return <PaletteInner />;
}
