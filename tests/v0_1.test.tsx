import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from '../src/app/App';
import { useAppStore } from '../src/app/store';
import { useUiStore } from '../src/app/uiStore';
import { createMockBackend, installMock } from './mockIpc';

const initialState = useAppStore.getState();
const initialUiState = useUiStore.getState();

beforeEach(() => {
  useAppStore.setState(initialState, true);
  useUiStore.setState(initialUiState, true);
});

async function startApp(backend = createMockBackend()) {
  installMock(backend);
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('navigation', { name: 'Workspace navigation' });
  return { backend, user };
}

describe('v0.1 shell and projects', () => {
  it('keyboard_project', async () => {
    const backend = createMockBackend();
    const { user } = await startApp(backend);

    // Create a project without a mouse.
    const newProject = within(screen.getByRole('banner')).getByRole('button', {
      name: 'New project',
    });
    newProject.focus();
    expect(newProject).toHaveFocus();
    await user.keyboard('{Enter}');

    const nameInput = await screen.findByLabelText('Name');
    await waitFor(() => expect(nameInput).toHaveFocus());
    await user.keyboard('RideOn');
    expect(nameInput).toHaveValue('RideOn');
    await user.keyboard('{Enter}');

    // After Save, focus moves to the project heading.
    const heading = await screen.findByRole('heading', { level: 1, name: 'RideOn' });
    await waitFor(() => expect(heading).toHaveFocus());
    expect(backend.projects()).toHaveLength(1);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    // Start an edit from the initiating button, then cancel with Escape.
    const editButton = screen.getByRole('button', { name: 'Edit project' });
    editButton.focus();
    await user.keyboard('{Enter}');

    const editName = await screen.findByLabelText('Name');
    expect(editName).toHaveValue('RideOn');
    await waitFor(() => expect(editName).toHaveFocus());
    await user.keyboard('X');
    expect(editName).toHaveValue('RideOnX');
    await user.keyboard('{Escape}');

    // A cancelled edit returns focus to the initiating button and keeps the stored value.
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    await waitFor(() => expect(editButton).toHaveFocus());
    expect(backend.projects()[0]?.name).toBe('RideOn');
    expect(screen.getByRole('heading', { level: 1, name: 'RideOn' })).toBeInTheDocument();
  });

  it('shows an inline duplicate-name error and keeps typed input', async () => {
    const backend = createMockBackend();
    const { user } = await startApp(backend);

    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: 'New project' }));
    await user.keyboard('RideOn{Enter}');
    await screen.findByRole('heading', { level: 1, name: 'RideOn' });

    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: 'New project' }));
    const nameInput = await screen.findByLabelText('Name');
    await waitFor(() => expect(nameInput).toHaveFocus());
    await user.keyboard('  rideon  {Enter}');

    const error = await screen.findByText('A project with this name already exists.');
    expect(error).toBeVisible();
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).getByLabelText('Name')).toHaveValue('  rideon  ');
    await waitFor(() => expect(within(dialog).getByLabelText('Name')).toHaveFocus());
    expect(backend.projects()).toHaveLength(1);

    // Escape closes and returns focus to the top-bar button that opened the form.
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(
      within(screen.getByRole('banner')).getByRole('button', { name: 'New project' }),
    ).toHaveFocus();
  });

  it('restores a trashed project after a name collision with a new name', async () => {
    const backend = createMockBackend();
    const { user } = await startApp(backend);

    // Create RideOn, then move it to Trash from the project overview.
    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: 'New project' }));
    await user.keyboard('RideOn{Enter}');
    await screen.findByRole('heading', { level: 1, name: 'RideOn' });
    await user.click(screen.getByRole('button', { name: 'Move to Trash' }));
    await screen.findByRole('heading', { level: 1, name: 'Welcome back' });
    expect(screen.getByRole('button', { name: 'Undo' })).toBeInTheDocument();

    // Recreate the same name, then restore the trashed copy from Trash.
    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: 'New project' }));
    await user.keyboard('RideOn{Enter}');
    await screen.findByRole('heading', { level: 1, name: 'RideOn' });

    await user.click(screen.getByRole('button', { name: 'Trash' }));
    const restoreButton = await screen.findByRole('button', { name: 'Restore RideOn' });
    await user.click(restoreButton);
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('A project with this name already exists')).toBeVisible();
    const input = within(dialog).getByLabelText('New name');
    expect(input).toHaveValue('RideOn (restored)');
    await user.click(within(dialog).getByRole('button', { name: 'Restore with new name' }));

    await screen.findByRole('heading', { level: 1, name: 'RideOn (restored)' });
    expect(backend.projects().map((project) => project.name).sort()).toEqual([
      'RideOn',
      'RideOn (restored)',
    ]);
  });

  it('opens the command palette with Ctrl+K and navigates by keyboard', async () => {
    const backend = createMockBackend();
    const { user } = await startApp(backend);

    expect(screen.getByText('No recent projects yet.')).toBeVisible();
    await user.keyboard('{Control>}k{/Control}');
    const paletteInput = await screen.findByLabelText('Action');
    expect(paletteInput).toHaveFocus();
    await user.keyboard('projects');
    await user.keyboard('{Enter}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(screen.getByRole('heading', { level: 1, name: 'Projects' })).toBeInTheDocument();
    expect(backend.calls.some((call) => call.command === 'boot_offline')).toBe(true);
  });

  it('shows recovery choices when the active workspace root is missing', async () => {
    const recovery = {
      workspaceId: 'ws-1',
      workspaceName: 'Personal',
      reason: 'missingRoot' as const,
      choices: ['locateFolder', 'retry', 'chooseWorkspace'],
    };
    const backend = createMockBackend({ recovery });
    installMock(backend);
    const user = userEvent.setup();
    render(<App />);

    const heading = await screen.findByRole('heading', { name: 'Workspace folder not found' });
    expect(heading).toBeVisible();
    expect(screen.getByRole('button', { name: 'Locate folder' })).toBeVisible();
    const retry = screen.getByRole('button', { name: 'Retry' });
    await user.click(retry);
    await waitFor(() =>
      expect(backend.calls.some((call) => call.command === 'workspace_retry')).toBe(true),
    );
    // Still in recovery: the mock keeps the root missing and nothing was recreated.
    expect(await screen.findByRole('heading', { name: 'Workspace folder not found' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Choose another workspace' }));
    expect(await screen.findByRole('heading', { name: 'Choose a local workspace' })).toBeVisible();
    expect(screen.getByRole('button', { name: /Personal/ })).toBeVisible();
  });

  it('creates a topic, assigns a project and trashes the topic', async () => {
    const backend = createMockBackend();
    const { user } = await startApp(backend);

    await user.click(screen.getByRole('button', { name: 'See all' }));
    await screen.findByRole('heading', { level: 2, name: 'Projects' });
    await user.click(screen.getByRole('button', { name: 'New topic' }));
    const topicName = await screen.findByLabelText('Topic name');
    await waitFor(() => expect(topicName).toHaveFocus());
    await user.keyboard('Work{Enter}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(backend.topics()).toHaveLength(1);
    const nav = screen.getByRole('navigation', { name: 'Workspace navigation' });
    expect(within(nav).getByText('Work')).toBeVisible();

    await user.click(
      within(screen.getByRole('banner')).getByRole('button', { name: 'New project' }),
    );
    const nameInput = await screen.findByLabelText('Name');
    await waitFor(() => expect(nameInput).toHaveFocus());
    await user.keyboard('RideOn');
    await user.selectOptions(screen.getByLabelText('Topic'), screen.getByRole('option', { name: 'Work' }));
    await user.click(screen.getByRole('button', { name: 'Create project' }));
    await screen.findByRole('heading', { level: 1, name: 'RideOn' });
    expect(backend.projects()[0]?.topicName).toBe('Work');

    // Trash the topic from its sidebar menu; the project survives unassigned with Undo offered.
    await user.click(screen.getByRole('button', { name: 'Actions for topic Work' }));
    await user.click(screen.getByRole('menuitem', { name: 'Move topic to Trash' }));
    await screen.findByText('Moved topic “Work” to Trash. Its projects are kept.');
    expect(backend.projects()).toHaveLength(1);
    expect(backend.projects()[0]?.topicId).toBeNull();
    expect(screen.getByRole('heading', { level: 1, name: 'RideOn' })).toBeVisible();
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Actions for topic Work' })).not.toBeInTheDocument(),
    );
  });

  it('persists the theme choice from Settings', async () => {
    const { user } = await startApp();
    await user.keyboard('{Control>},{/Control}');
    expect(await screen.findByRole('heading', { level: 1, name: 'Settings' })).toBeVisible();
    await user.click(screen.getByRole('radio', { name: 'Light' }));
    expect(document.documentElement.dataset.theme).toBe('light');
    const stored = window.localStorage.getItem('kivo.ui.prefs');
    expect(stored).toContain('"theme":"light"');
    // Version comes from the bootstrap response.
    expect(screen.getByText('Version 0.1.0')).toBeVisible();
  });
});
