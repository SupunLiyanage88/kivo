# Kivo help (v0.1)

Kivo is a local workspace for your projects. v0.1 stores topics and projects offline on this
device. It needs no account and makes no network requests.

## Create a workspace

1. On first run, enter a name (default `Personal`).
2. Click **Browse…** and choose a new or empty folder.
3. Click **Create workspace**.

Kivo writes a small `.kivo-workspace` marker and the folders `Projects`, `Inbox`, `General`,
`Attachments` and `Templates` into that folder. Its database stays in `%LOCALAPPDATA%\Kivo`.

## Work with projects

- Create a project with the top-bar **New project** button, `Ctrl+K` → **New project**, or the
  `+` next to Projects in the sidebar.
- Name, description, topic and tags are validated. Names are unique among active projects
  (case-insensitive, whitespace trimmed, Unicode NFC).
- A project opens to its overview: title, status, topic, description, tags, timestamps and
  actions (Edit project, Archive or Unarchive, Pin or Unpin, Move to Trash).
- After Save, focus moves to the project heading. Cancelling an edit returns focus to the button
  that opened the form.
- `F2` opens the rename form for the current project.

## Trash and restore

- **Move to Trash** keeps the project's files and tags. An **Undo** offer appears for 10 seconds.
- **Trash** in the sidebar lists deleted projects. **Restore** returns a project to the active
  list.
- If another active project has the same name, Kivo refuses the restore and asks for a new name.
  Both records stay intact until you confirm.

## Topics

- In **Projects**, click **New topic** (or use `Ctrl+K` → **New topic**). Enter a name, optional
  description and optional colour, then **Create topic**.
- Topics group projects in the sidebar. Click a topic name to expand or collapse its group.
- Use the `…` menu next to a topic to **Edit topic** or **Move topic to Trash**.
- Moving a topic to Trash keeps its projects and removes only their topic assignment. An **Undo**
  offer appears for 10 seconds.
- Assign a project to a topic with the Topic field in the project form.

## Missing folder recovery

If the workspace folder is moved or disconnected, Kivo shows a recovery screen:

- **Locate folder** — pick the folder that contains the workspace marker. Kivo refuses a folder
  whose marker does not match.
- **Retry** — check again after the folder is available.
- **Choose another workspace** — open a different workspace or create one.
- **Cancel** — return to the workspace list.

Kivo never recreates a missing folder automatically and never removes recorded entries.

## Appearance

Settings → Appearance: Theme (System, Dark, Light; default Dark), Accent (Blue, Teal, Violet),
Reduce motion and Reset appearance. Choices are stored on this device.
