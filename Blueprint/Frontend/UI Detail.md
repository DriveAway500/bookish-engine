# Detailed UI Description

## 1. Overall Window Structure

The MosaicPlus window is organized into **four persistent layers** and one **variable content area**. None of the persistent layers disappear when navigating between domains; only the central content area changes.

```
┌────────┬──────────────────────────────────────────────────────────────────────┐
│        │  LAYER 1 — Search and settings bar                                   │
│        ├──────────────────────────────────────────────────────────────────────┤
│ LAYER  │  LAYER 2 — Open file tabs                                            │
│   0    ├──────────────────────────────────────────────────────────────────────┤
│        │                                       │                              │
│ Domains│  LAYER 3 — Domain area                │  LAYER 4 — Global editor     │
│        │  (variable content)                   │  (opens beside the domain)   │
│        │                                       │                              │
│        │                                       │                              │
└────────┴───────────────────────────────────────┴──────────────────────────────┘
```

The window width is divided horizontally between the domain sidebar (fixed, narrow), the domain area (flexible), and the editor (opens on the right, resizable, when a file is active). Layers 1 and 2 occupy the full remaining width above the domain area and the editor.

---

## 2. Layer 0 — Domain Sidebar

A fixed vertical column on the left edge of the window, narrow and constant in width. It contains three entries stacked vertically, each representing a functional domain of the application:

- **Versions** — versioning and history domain.
- **Structure** — folder, canvas, and file organization domain.
- **Book** — concatenated manuscript domain.

Each entry consists of a text label (and optionally a graphic symbol) and occupies the full width of the bar. The entry corresponding to the active domain is visually highlighted (background color or accent side bar). The active domain exclusively determines the content of Layer 3; Layers 1, 2, and 4 remain unchanged.

The bar has no additional functionality beyond navigating between domains. There are no versioning, synchronization, or editing status indicators in this layer.

---

## 3. Layer 1 — Search and Settings Bar

A thin horizontal strip at the top of the window, to the right of the domain bar. It remains visible in all domains and in all editor states.

### 3.1 Search field

Occupies most of the strip's width, aligned to the left. It is a single text field with a descriptive placeholder ("Search files, commits, settings..."). Search is unified: as the user types, results are grouped by category (Files, Commits, Settings, Manuscript excerpts). Each result is clickable and navigates to the corresponding location:

- File result → opens the file tab and the editor, in the Structure domain.
- Commit result → opens the Versions domain with the corresponding node selected.
- Setting result → opens the full settings panel with the option highlighted.
- Manuscript excerpt result → opens the Book domain with the excerpt highlighted.

The field is accessible via keyboard shortcut (Cmd+K or Ctrl+K), which focuses it regardless of the active domain.

### 3.2 Settings icons

Aligned to the right of the strip, a set of small icons, each opening a dropdown menu anchored to the icon. Menus are short, with few items, and offer quick actions plus a link to more detailed settings. The planned icons are:

- **General settings** — dropdown with appearance options (light/dark/system theme), editor typography, visibility of versioning indicators on files, and an "Open all settings" link that opens a modal panel with all options.
- **Synchronization** — dropdown with the current synchronization state with the remote repository ("Synchronized", "N commits ahead", "N commits behind", "Conflicts"), "Send" and "Receive" buttons, and a link to detailed repository configuration (which navigates to the Versions domain). This icon is the only point outside the Versions domain that exposes versioning information, and it does so in an indicative, summarized way.
- **Account and collaboration** — dropdown with user identification, collaborator list, and an invite action. May be omitted in the first version if collaboration is managed entirely by Git.
- **More options** — dropdown with auxiliary actions: open project in the system file manager, export project, keyboard shortcuts, help, and application information.

Dropdowns close when clicking outside them, pressing Esc, or selecting an item. There is no permanent overlay; the strip remains visually clean when no menu is open.

---

## 4. Layer 2 — Open File Tabs

A horizontal strip positioned immediately below Layer 1, occupying the same width. It remains visible in all domains, regardless of the central area's content.

### 4.1 Tab structure

Each tab represents a file open in the editor. The tab consists of:

- **File name** (with extension).
- **Versioning status indicator** (small circular dot, soft amber color), present only when the file has unversioned changes since the last commit. The absence of the dot indicates a clean file. The dot is accompanied by an explanatory tooltip on hover.
- **Editing status indicator** (small circular dot, distinct color, typically blue), present only when there are local changes not yet saved by autosave. It may coexist with the versioning indicator; in that case, both appear side by side.
- **Close button** (×), aligned to the right of the tab.

The tab corresponding to the active file in the editor is visually highlighted (differentiated background and/or accent underline).

### 4.2 Behavior

- **Clicking a tab** activates the corresponding file in the editor. If the editor is closed, it reopens.
- **Closing a tab** removes the file from the set of open tabs. If the closed tab was active, the tab to the right (or left, if none to the right) becomes active. If no tabs remain, the editor closes and the domain area expands to full available width.
- **Dragging tabs** allows horizontal reordering.
- **Context menu** (right-click) on a tab offers: close, close others, close all, pin tab, reveal file in folder tree (when applicable), and reveal piece on canvas (when applicable).
- **"+" button** at the end of the tab strip opens a project file selector, allowing opening a file not yet open. The selector provides search and a file list organized by folder.

### 4.3 Empty state

When no file is open, the strip remains visible, displaying indicative text ("No file open") and the "+" button. The strip does not collapse; its constant presence reinforces the persistence of the layers.

### 4.4 Persistence across domains

Open tabs are global: they remain visible and functional in all domains. Clicking a tab from any domain opens the editor to the right of the current domain, without switching the active domain. The author can, for example, be in the Versions domain and open a file in the editor to the right of the commit tree.

---

## 5. Layer 3 — Domain Area

Central region of the window, whose content varies according to the domain selected in Layer 0. It occupies the full available width when the editor is closed, or the remaining width to the left of the editor when it is open. It is resizable relative to the editor via a draggable divider.

### 5.1 Structure Domain

Divided horizontally into two internal zones: **Folder Navigation** (left) and **Canvas** (right, occupying the rest of the domain area).

#### 5.1.1 Folder Navigation

A vertical column of medium width, resizable. It presents the complete tree of folders and files in the project.

- **Column header**: local search field (filters the tree in real time) and a "+" button that opens a menu with the options "New folder" and "New file".
- **Project root**: the first row of the tree is the project itself. Selecting it shows the root's canvas, which works exactly like the canvas of any other folder.
- **Tree**: each folder is an expandable node, listing its internal files. Folders that contain Markdown documents (and can therefore be shown as a canvas) are identified by a distinct visual indicator next to the name. The app's own data (the hidden `.mosaicplus/` folder) never appears in the tree.
- **Files**: listed under the corresponding folder, with the name and, when applicable, the versioning indicator (amber dot). Files currently open in the editor may receive an additional subtle indicator (for example, a vertical line to the left of the name or a slight background color change).
- **Interactions**:
  - Click a folder: selects the folder and displays its canvas in the adjacent zone.
  - Click a file: opens the corresponding tab (if not already open) and opens the editor on the right with the file.
  - Drag a file from the tree to the canvas: adds the file as a piece to the displayed folder's canvas.
  - Context menu on folder or file: rename, move, delete, reveal on canvas, reveal in editor.

#### 5.1.2 Canvas

Main zone of the Structure domain, occupying the remaining space. It displays exclusively the contents of the folder selected in Folder Navigation (or of the project root), represented as visual pieces freely arranged on a surface: each Markdown file is a piece, and each sub-folder that contains documents is a piece too (a folder card), which can be connected like any other. Every folder, the root included, keeps its own layout and connections.

- **Pieces**: each piece is a rectangular card containing the file name, a preview of the first lines of content, and, when applicable, the versioning indicator (amber dot in the top-right corner of the card). The piece can be positioned, resized, collapsed (showing only the title), and manually colored by the author.
- **Connections**: arrows connect pieces, with free labels editable inline (clicking the label opens a small text field). Arrow style (straight, curved, dashed) is configurable. An arrow means "comes before" when the manuscript is generated; an arrow whose order could not be honored (a cycle, or a heavier chain taking precedence) is drawn in red with an explanatory tooltip.
- **Interactions**:
  - Click a piece: selects the piece (visual highlight) and opens the corresponding tab and the editor on the right.
  - Ctrl/Cmd+click: multiple selection of pieces, without opening the editor.
  - Double-click on empty area: creates a new piece (file) on the canvas, with the name editable on the card itself.
  - Drag pieces: repositions.
  - Drag handles: resizes.
  - Context menu on piece: open in editor, open in external editor, collapse, color, remove from canvas (without deleting the file), view history (navigates to the Versions domain filtered by the file).
- **Navigator**: on extensive canvases, in the bottom-right corner, a mini-map that indicates the viewport position (click or drag to move) with the zoom controls beneath it.
- **Semantic zoom**: when zoomed out, pieces display only the title; when zoomed in, they display the content preview.
- **No inline editing**: the canvas is a viewer. There is no file text editing within pieces. Editing occurs exclusively in the global editor (Layer 4). Exception: arrow labels, which are canvas data and editable inline.

### 5.2 Versions Domain

Divided horizontally into two zones: **Commit Tree** (left, medium width) and **Commit Detail** (right, occupying the rest). A bottom action bar runs across the entire domain width.

#### 5.2.1 Action bar

Horizontal strip at the bottom of the domain, containing:

- "Create version" button, which opens a modal with a message field and a list of changed files (with checkboxes to choose which changes to include, in advanced mode; all checked by default).
- Synchronization indicator and buttons ("Synchronized", "Send", "Receive"), with a visual alert in case of conflicts.
- Filters (by file, by canvas, by period).
- Search field for commit messages.

#### 5.2.2 Commit Tree

Vertical column that graphically represents the project history as a graph.

- **Nodes**: each commit is a circular node. The current commit (HEAD) is highlighted by an accent ring or larger size. Commits that touched the filtered file are highlighted when a filter is active.
- **Lines**: connect nodes vertically. The main line is neutral; branches have distinct colors. Merges are represented by line convergence.
- **Labels**: next to each node, relative date and commit message. Commits that changed canvas layout may receive a subtle additional indicator.
- **Ghost node**: when there are unversioned changes, a dashed node appears above HEAD, with an indicative label ("unversioned changes"), clickable to open the version creation modal.
- **Interactions**:
  - Click a node: selects the commit and displays its detail in the adjacent zone.
  - Ctrl/Cmd+click two nodes: selection of two commits for direct comparison (diff between them).
  - Context menu: open as parallel folder, restore this version, copy message, view changed files. In advanced mode, additional branch actions (create, merge, rebase).
- **Navigation**: vertical scrolling. Commits very close together may be grouped with an expansion option. Extensive histories use virtualization.

#### 5.2.3 Commit Detail

Zone to the right of the tree, displaying information about the selected commit.

- **Header**: commit message, date, author (when applicable), and quantitative summary ("N files, +X −Y words").
- **Internal tabs**: "Text" (diff of markdown files, side by side or unified), "Canvas" (layout diff, by before/after thumbnails or translucent overlay), and "Files" (list of changed files, clickable to open the specific diff).
- **Actions**: "Open as parallel folder" button (creates a read-only copy in a temporary folder and displays it in the Structure or Book domain, with a context indicator), "Restore this version" (with confirmation modal and option to create a version before restoring), and "View history of this piece" (filters the tree by the file selected in the diff).
- **Read-only viewer**: the diff is not editable. Clicking a file in the diff opens the file in the global editor (current state, not the old version).

### 5.3 Book Domain

Divided horizontally into two zones: **Reading Order** (left, medium width) and **Manuscript** (right, occupying the rest). A top action bar runs across the entire domain width.

The manuscript is **generated from a canvas graph**: the author chooses a source canvas (any folder, or the project root) and the order follows the pieces and arrows drawn there. The author shapes the book on the canvas, not in a list.

#### 5.3.1 Action bar

Horizontal strip at the top of the domain, with a selector for the source canvas (including "Project root"), "Export" (menu with Markdown and DOCX options), and "Preview" (toggles to reading mode without origin indicators) buttons.

#### 5.3.2 Reading Order

Vertical column that shows the resulting order of the manuscript.

- **Read-only items**: each document occurrence in the manuscript, in order, with its position, name, title and word count. A document can appear more than once when a branch of the graph repeats its junction.
- **Graph notes**: short lines above the list when the graph branches, converges, is split into separate sections or contains a cycle, so the author understands why the order is what it is.
- **Interactions**: click an item to open the file in the editor.

#### 5.3.3 Manuscript

Main zone, displaying the concatenated text of files in the defined order.

- **Text**: rendered in reading format, with appropriate typography. **Read-only**: does not receive a cursor or allow direct editing.
- **Separators**: between each file, a visual separator with the source file name ("end of act-1/chapter-1.md"). The separator is clickable and opens the corresponding file in the editor.
- **Origin indicators**: subtle markers in the left margin, associated with each block, allowing visual identification of which file each excerpt belongs to.
- **Active block highlight**: when a file is open in the editor, the corresponding block in the manuscript receives a subtle highlight (accent side bar or slightly differentiated background).
- **Clicking a block**: opens the corresponding file in the global editor. The manuscript does not become editable.
- **Table of contents**: automatically generated from the structure, with clickable items that scroll to the corresponding section.

---

## 6. Layer 4 — Global Editor

Vertical panel to the right of the domain area, present in all domains when there is an active file. Its opening is triggered by any click on a file — whether on a Layer 2 tab, a canvas piece, the folder tree, a manuscript separator, or a file in the diff.

### 6.1 Editor structure

- **Header**: file name and, when applicable, parallel version indicator (if the displayed file is from an old version, with a "read-only" notice and a button to return to the present).
- **Body**: Markdown text editing area, with an option for side-by-side view (text and rendered preview) that can be toggled.
- **Footer**: word count, autosave status indicator ("Saved" or "Saving..."), and "Open in external editor" button.

### 6.2 Behavior

- **Opening**: occurs when clicking a file anywhere in the application. If the editor is already open, the content is replaced by the clicked file.
- **Closing**: via the close button in the editor panel (closes the panel, keeping tabs open) or by closing the last tab. Clicking a tab again reopens the panel.
- **Resizing**: draggable divider between the domain area and the editor, with minimum widths for both. Editor width is persisted globally.
- **Empty state**: when there is no active file, the editor is not displayed and the domain area occupies the full width.
- **Parallel versions**: when opening an old version (via "Open as parallel folder"), the editor displays the content in read-only mode, with a header indicating the version and a "Return to present" button. In this state, no editing is permitted.
- **Focus mode**: a button in the editor header expands it to occupy the full window width, temporarily hiding the domain area. A corresponding button restores the previous layout.

---

## 7. Versioning Indicators

Versioning indicators are deliberately discreet and non-invasive, restricted to small circular dots in soft amber. They appear in three places:

- **File tabs** (Layer 2): to the right of the name, before the close button.
- **Folder tree** (Structure domain): to the right of the file name.
- **Canvas pieces** (Structure domain): in the top-right corner of the card.

In all cases, the absence of the dot indicates a file with no changes since the last commit. The dot is accompanied by a tooltip with contextual information ("Changed since last version", with date). There is no display of commit counts, messages, or diffs outside the Versions domain. An option in general settings allows hiding all versioning indicators, for authors who prefer absolute visual focus.

---

## 8. Cross-Cutting Behaviors

### 8.1 File click rule

Any click on a file — in any viewer (canvas, folder tree, tabs, manuscript separators, Book file list, changed files list of a commit) — produces the same effect: opens (or activates) the corresponding tab in Layer 2 and opens (or updates) the global editor on the right. The viewer never becomes editable inline.

### 8.2 Viewer read-only

The canvas, commit tree, diff, and manuscript are strictly viewers. They do not receive a text cursor or allow direct editing. The only exceptions are canvas metadata (arrow labels, positions, sizes, colors), which are properties of the visualization, not file content.

### 8.3 Layer persistence

Layers 0, 1, and 2 remain visible and functional in all domains and in all editor states. The active domain changes only the content of Layer 3. The editor (Layer 4) is orthogonal to the domain and can be opened beside any of them.

### 8.4 Empty states

- **No file open**: the tab strip displays indicative text and the "+" button; the editor is not displayed; the domain area occupies the full width.
- **No folder selected** (Structure domain): the canvas displays indicative text ("Select a folder to view its canvas").
- **No commits** (Versions domain): the tree displays an initial state with the project creation node.
- **No files in the list** (Book domain): the manuscript displays indicative text and the add files button.

### 8.5 Accessibility and shortcuts

The interface is keyboard-navigable. Main shortcuts include: Cmd/Ctrl+K for global search, Cmd/Ctrl+Enter to create version, Cmd/Ctrl+T to focus the commit tree, Cmd/Ctrl+W to close the active tab. Light and dark themes are supported, respecting the operating system preference.

---

## 9. Principles Reflected in the UI

- **Domain isolation**: versioning information (timeline, diff, detailed synchronization) exists exclusively in the Versions domain. Outside it, only point indicators and a synchronization shortcut in the top bar.
- **Viewer versus editor**: the separation is absolute. Viewers show; the editor edits. There is no inline editing of file content.
- **Global editor**: the editor is a cross-cutting tool, available beside any domain, and not a property of the Structure domain.
- **Layer persistence**: the author always knows where the domains, search, tabs, and editor are. Only the central content changes.
- **Indicator discretion**: versioning dots are small, stable, and optional, never overlaying content or competing for attention.