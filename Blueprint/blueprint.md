# MosaicPlus: Complete Product Description

## 1. What It Is

**MosaicPlus** is a tool for writers to plan and assemble books as if they were a large visual puzzle. The author organizes the story on a canvas, dragging chapters, scenes, excerpts, and character sheets around like pieces, and the app generates the final version of the book based on how the text was assembled.

Under the hood, the project is treated as a **real repository of versioned files**: each folder the author creates is a canvas, each file is a piece, and the complete history of the work is saved as in a software project. The author can return to any previous version, compare what changed, study how characters evolved, and keep everything saved even if the computer is lost.

MosaicPlus does not try to predict what the writer needs. It offers an open structure of folders, text files, a visual canvas, and versioning that works for writing a book, a screenplay, a worldbuilding wiki, or any alternative use the author invents.

---

## 2. The Problem It Solves

Writing a book usually means dealing with a giant text file that can only be seen from above, or with a PDF that does not let you change the structure. Replacing an entire chapter, testing an alternative ending, comparing the version from six months ago with today's version, or noticing how a character changed over the course of writing: none of this is natural in traditional editors.

MosaicPlus treats the book as a **real and highly controllable project**, not as a passive text. The author assembles the story visually, versions it the way a developer versions code, and never loses what was written, whether through carelessness or through disk loss.

---

## 3. Core Concept: Folders, Files, and Canvas

### The folder is the canvas
The author creates a folder with any name: `characters`, `act-1`, `world`, `scenes`. That folder becomes a canvas. Inside it, the author creates text files with any names: `john.md`, `anna.md`, `chapter-1.md`, `notes.md`.

### The file is the piece
Each `.md` file is a piece of the puzzle. The author writes whatever content they want in it: a character sheet, a chapter, a scene, a note. The app does not impose what each file should be. The author decides.

### The canvas is the assembly
On the folder's canvas, the author drags files around like pieces, positions them, resizes them, collapses them, and **connects** one to another with arrows the author labels ("sister", "protagonist", "causes", "next chapter"). The canvas shows the story as a visual map, not as a list.

### The project root is a canvas too
The project itself is the top-level canvas: its files and folders are pieces that can be arranged and connected like any other. Every folder, from the root down, keeps its own layout.

### The invisible data
Everything the app needs to draw the canvases (positions, sizes, connections, view state) and its few settings live in a single hidden folder at the project root, **`.mosaicplus/`**. Inside it, the canvases mirror the project's folders: `characters/` has its canvas at `.mosaicplus/canvases/characters/.canvas.json`, and the project root at `.mosaicplus/canvases/.canvas.json`. The author's own folders contain nothing but the author's files. The app manages this folder fully, never shows it in the interface, and it is only seen if the author opens the project folder manually or the repository. It is human-readable and versioned along with everything else, so nothing is hidden in an opaque database. Renaming or deleting a folder in the app moves or removes its canvases with it.

### The app does not hijack the structure
MosaicPlus does not create `chapters/` or `characters/` folders on its own, does not infer that a file is a chapter, and does not rename anything the author created. It only writes canvas data (inside `.mosaicplus/`) when the author creates or edits a canvas. Everything else belongs to the author. If MosaicPlus disappeared tomorrow, the files would remain readable, organized, and usable in any editor.

---

## 4. How It Works in Practice

1. The author opens a folder as a project, or creates an empty folder and starts.
2. The author picks a folder, or the project root, and works on its canvas; the app saves that canvas inside `.mosaicplus/`.
3. The author adds pieces: choosing files that already exist in the folder or creating new files with any name.
4. The author positions the pieces and connects them with free labels.
5. The author clicks a piece to write in the built-in text editor, or opens it in any external editor.
6. The author moves, resizes, and collapses pieces, all saved automatically.
7. When the author wants to mark a milestone, they create a version (commit) manually, with a message.
8. The author browses the timeline, compares versions, goes back in time, and connects to GitHub.

---

## 5. Saving Is Not Versioning

The app clearly separates two concepts:

**Saving** is automatic. While the author moves pieces, writes, and connects, the app saves the state to the files with a small delay (debounce). The indicator shows "Saved" and, next to it, how many changes have not yet been versioned.

**Versioning (commit)** is manual. Only when the author decides to create a version does the current state become part of the history. The author writes a message ("End of act 2", "Character Anna rewritten") and the app records a point on the timeline. The app never commits on its own. The author has full control over what enters the history.

This separation is what allows the author to experiment freely without polluting the history, while at the same time having the safety of knowing the work is saved locally.

---

## 6. Real Versioning

MosaicPlus uses **real Git** under the hood. It is not a simulation of history. It is a real repository in the standard format, which any Git tool can read.

- **Timeline**: a list of versions with date, message, and a summary of what changed.
- **Compare versions**: side-by-side diff showing what changed in the text and, optionally, what changed in the canvas layout.
- **Go back in time**: open an old version as a parallel folder without touching the current version, to compare side by side, or restore it as the current version with confirmation.
- **History per piece**: each file has its own history, in addition to the project's overall history.
- **Literary blame**: see when each excerpt was written or changed.

Because the canvas layout is only versioned at commit time, the history is not polluted by every piece drag. The author chooses when the layout enters the version.

---

## 7. Collaboration, Backup, and Disaster Survival

The app is **offline-first**: everything works locally, without depending on a server or the internet. But because the project is a real Git repository, the author can:

- **Connect to a GitHub repository** and send the project there, keeping a remote copy.
- **Receive collaboration from multiple people**: another person clones the repository, edits, and sends changes; the author pulls the changes.
- **Recover everything on another machine**: clone the repository, open the folder in MosaicPlus, and all canvases, connections, and versions are there, because they are files.
- **Survive disk loss**: with the remote repository, the entire project, including very old versions, can be restored.

MosaicPlus does not maintain its own synchronization API. Synchronization is Git itself, which means the author is not locked into a service. They can use GitHub, GitLab, or any Git server.

---

## 8. Characters and Story Evolution

Character sheets are just `.md` files in a canvas folder (for example, `characters/john.md`). The author writes whatever they want in them: appearance, motivation, arc, relationships. On the canvas, the author connects characters to one another with free labels ("sister", "rival", "mentor").

Because each file has versioned history, the author can study how a character evolved: open the version of `john.md` from three months ago, compare it with the current one, and see what changed in motivation, arc, and relationships. The same applies to the character canvas: the old version of the characters canvas (`.mosaicplus/canvases/characters/.canvas.json`) shows how the connections between characters looked before.

---

## 9. Generating the Final Book

The book is generated from a canvas. The author chooses a source canvas (a folder, or the whole project root), and the arrows drawn there say what comes before what. The app resolves a linear **reading order** from the graph: the longest chain leads, branches that merge back are placed after the merge, cycles are broken, and the app tells the author about every branch, merge, cycle or disconnected section it found, so nothing is decided silently. Sub-folders count as one block whose weight is the number of documents they hold.

From that order the author can read the manuscript inside the app, generate a table of contents, number chapters, and export to Markdown or DOCX. Export is an optional tool. The author may never use it and keep working only in the files, but it is there for those who want to close the loop.

---

## 10. Design Principles

- **The author controls the structure.** The app does not impose folders, names, formats, or workflows. It only offers the canvas, the connections, and versioning.
- **Nothing is opaque.** Everything the app manages is human-readable and versioned in Git. The author can open the folder, read the files, and inspect the history with external tools.
- **Saving is automatic; versioning is a decision.** The author never loses saved work, and the history is never polluted by automatic decisions.
- **The app does not predict what you need.** It does not infer that a file is a chapter, does not add pieces to the canvas without the author asking, and does not suggest structure. It creates the possibility and lets the author use it however they want, including for alternative purposes.
- **Future-proof.** If MosaicPlus disappears, the project remains usable: it is text files organized in folders, with a real Git repository. The author is not locked into the app.
- **Open to all writers.** There is no distinction between "technical writer" and "normal writer". The interface speaks the language of people who write ("version", "timeline", "what changed"), but those who want Git's technical terms can find them in an advanced mode.

---

## 11. The Magic Moment

What surprises people about MosaicPlus is not an isolated feature, but the realization that **the book has become a real and highly controllable project**, instead of a text observed passively in a PDF.

This realization comes in three discoveries:

1. **"My project is a folder I understand."** The author opens it in Finder or Explorer and sees `characters/john.md` and a hidden `.mosaicplus/` folder with plain JSON files, and understands it. It is not an opaque database. If the app disappears, the book remains readable.

2. **"I can go back in time without losing the present."** The author opens the timeline, chooses a version from six months ago, sees the diff, opens it as a parallel folder, and compares side by side. The story is controllable in a way no text editor offers.

3. **"Nothing is lost."** With the repository on GitHub, the author clones the project on another machine, opens it in MosaicPlus, and all canvases, connections, and old versions are there. Disk loss stops being an existential threat to the work.

---

## 12. Audience

Fiction and nonfiction writers, screenwriters, worldbuilders, and people who already organize their ideas in files and folders and want a visual and versioned layer on top. It does not require technical knowledge, but it also does not hide what it does under the hood. Those who want to understand Git can; those who do not can simply use the timeline.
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
# MosaicPlus Frontend — Technical Documentation

> React 18 + TypeScript + Vite frontend for **MosaicPlus**, a Tauri desktop writing tool where authors assemble books as visual puzzles.

---

## Table of contents

1. [Overview](#1-overview)
2. [Getting started](#2-getting-started)
3. [Tech stack](#3-tech-stack)
4. [Project structure](#4-project-structure)
5. [Architecture and layer rules](#5-architecture-and-layer-rules)
6. [Application lifecycle](#6-application-lifecycle)
7. [State stores](#7-state-stores)
8. [Backend integration](#8-backend-integration)
9. [Hooks reference](#9-hooks-reference)
10. [UI layers and shared components](#10-ui-layers-and-shared-components)
11. [Domains](#11-domains)
12. [Cross-cutting behaviors](#12-cross-cutting-behaviors)
13. [Design system](#13-design-system)
14. [Persistence reference](#14-persistence-reference)
15. [Error handling](#15-error-handling)
16. [Known limitations and backend gaps](#16-known-limitations-and-backend-gaps)
17. [Extending the app](#17-extending-the-app)
18. [Testing and verification checklist](#18-testing-and-verification-checklist)
19. [Glossary](#19-glossary)

---

## 1. Overview

MosaicPlus organizes an author's work into **three domains**, always viewed through the same persistent chrome:

|Domain|Purpose|Main surface|
|---|---|---|
|**Structure**|Arrange the pieces (files) of a folder on a free-form canvas|Folder tree + canvas|
|**Versions**|Browse history, inspect diffs, create versions, sync|Commit tree + commit detail|
|**Book**|Define the reading order and preview/export the manuscript|Reading order + manuscript|

A **global editor** (CodeMirror 6, Markdown) opens beside whichever domain is active. Tabs and the editor are orthogonal to the domain: switching domains never closes a tab.

The frontend talks to the Rust backend exclusively through the typed bridge in `src/backend/` (not part of this documentation's scope and **never modified**). The frontend does not implement any backend behavior.

### Key design principles

- **One owner per piece of data.** Each datum lives in exactly one store; other stores read it with `getState()`.
- **Viewers are read-only.** Canvas, commit tree, diff and manuscript never allow inline text editing. Only the editor edits file content.
- **Autosave, manual commit.** File and canvas edits are saved automatically with debounce; versions (commits) are created only from the _Create version_ modal.
- **Strict layering.** UI components cannot reach the backend; an ESLint rule enforces it.

---

## 2. Getting started

### Requirements

- Node.js 20.19+ (or 22.12+) and npm — required by Vite 7
- A Tauri shell (Rust) that loads the Vite dev server and registers the commands/events used by `src/backend/`

### Scripts

```bash
npm install
npm run dev         # Vite dev server on http://localhost:1420 (strict port)
npm run typecheck   # tsc --noEmit
npm run build       # tsc --noEmit && vite build
npm run preview     # preview the production build
npm run tauri dev   # the full desktop app (needs the Rust toolchain and the Tauri system libraries)
```

The project ships no ESLint setup (see [§5.3](#53-enforcement)); `typecheck` and `build` are the frontend's gates, and the
Rust crate has its own test suite (`Backend-Doc.md` §11).

### Tauri plugins required

Outside the bridge the app uses two Tauri plugins, wrapped in `src/platform/`:

|Plugin|Used for|Wrapper|
|---|---|---|
|`@tauri-apps/plugin-dialog`|Folder chooser (open/create/clone project), "Save as" for exports|`platform/dialog.ts`|
|`@tauri-apps/plugin-opener`|Open a file in the external editor, reveal in the file manager|`platform/opener.ts`|

Register both in the Rust shell and allow them in the Tauri capabilities file.

> **Running in a plain browser** (without Tauri) the bridge calls fail, `EventsBridge` silently skips subscriptions, and `Bootstrap` falls through to the Project Picker. The UI is only fully functional inside the Tauri shell.

---

## 3. Tech stack

|Concern|Library|
|---|---|
|Framework|React 18, TypeScript 5.6 (strict), Vite 7 with `@vitejs/plugin-react` 5|
|State|Zustand 4 (`devtools`, `persist`)|
|UI primitives|Radix UI (`dropdown-menu`, `context-menu`, `dialog`, `switch`) + Tailwind CSS 3|
|Resizable layout|`react-resizable-panels` 2.x|
|Drag and drop|`@dnd-kit/core`, `sortable`, `utilities`|
|Editor|CodeMirror 6 (`state`, `view`, `commands`, `language`, `lang-markdown`, `@lezer/highlight`)|
|Validation|`zod` 4 (persisted UI config, `.mosaicplus/book.json`)|
|Toasts|`sonner`|
|Icons|`lucide-react`|
|Fonts|`@fontsource-variable/inter`, `lora`, `jetbrains-mono` (bundled, works offline)|
|Utilities|`clsx`, `tailwind-merge`|

Explicitly **not** used: React Router, TanStack Query, Redux.

---

## 4. Project structure

```
src/
├─ main.tsx                  Entry point (mounts <App/>, imports the store barrel)
├─ index.css                 Tailwind layers, CSS design tokens (light/dark), utility classes
│
├─ app/                      Composition root
│  ├─ App.tsx                Providers → EventsBridge → Bootstrap
│  ├─ Providers.tsx          Theme class management + <Toaster/>
│  ├─ EventsBridge.tsx       The ONLY subscriber to backend events
│  ├─ Bootstrap.tsx          Restores last project or shows the picker
│  └─ AppLayout.tsx          Sidebar + TopBar + TabsBar + domain area + editor panel
│
├─ backend/                  L0 — typed Tauri bridge (existing, untouched)
│  ├─ commands.ts  events.ts  errors.ts  invoke.ts  types.ts  index.ts
│
├─ platform/                 Thin wrappers over Tauri plugins (dialog, opener)
├─ lib/                      Pure helpers (paths incl. the `.mosaicplus/` constants, words, time, diff parser, markdown renderer, utils)
│
├─ state/                    L1 — Zustand stores
│  ├─ project.ts  editor.ts  structure.ts  versions.ts  book.ts
│  ├─ uiConfig.ts conflicts.ts notices.ts  lifecycle.ts types.ts  index.ts
│
├─ hooks/                    L2 — domain hooks (orchestrate stores + backend)
│
├─ shared/                   L3/L4 — components used by several domains
│  ├─ layout/    DomainSidebar, TopBar, TabsBar, FilePicker, ProjectPicker,
│  │             CloneDialog, ErrorBanner, ConflictModal
│  ├─ editor/    EditorPanel, EditorBody, MarkdownPreview
│  ├─ search/    SearchPalette
│  ├─ settings/  SettingsModal
│  └─ ui/        button, dialog, menu, switch, misc (L4 primitives)
│
└─ domains/                  L3 — feature components
   ├─ structure/ StructureDomain, FolderTree, Canvas, Piece, Connection, CanvasNavigator, CanvasToolbar, geometry
   ├─ versions/  VersionsDomain, CommitTree, CommitNode, CommitDetail, DiffView,
   │             CreateVersionModal, VersionsActionBar
   └─ book/      BookDomain, BookActionBar, ReadingOrder, Manuscript, ExportModal
```

Path alias: `@/*` → `src/*` (configured in `tsconfig.json` and `vite.config.ts`).

---

## 5. Architecture and layer rules

### 5.1 Layers

```
L4  shared/ui/*                   UI primitives (Radix/Tailwind) — no domain imports
L3  domains/*, shared/*           Feature components — may use L1, L2, L4
L2  hooks/*                       Orchestrate several stores + call the backend
L1  state/*, platform/*           Stores call the backend; EventsBridge is the only event subscriber
L0  backend/*                     Typed Tauri bridge (existing)
    app/*                         Composition root (may use everything)
```

### 5.2 Rules

1. **L3 components never import from `@/backend` (or `@tauri-apps/*`).** They call hooks (L2) or store actions (L1).
2. **L2 hooks** orchestrate multi-store operations and may call the backend.
3. **L1 stores** call the backend and expose typed actions.
4. **Only `EventsBridge` subscribes to backend events.**
5. **Every datum has exactly one owning store.** Others use `useXStore.getState()`.
6. **Backend types** reach L3 through `@/state`, which re-exports them (`export type * from "@/backend/types"`).

### 5.3 Enforcement

The layer rules are a convention upheld in review: this package ships **no ESLint configuration** (no
`eslint.config.js`, no `lint` script), so nothing fails automatically when a domain component imports `@/backend`.
Two things keep the code honest in practice: `tsc --noEmit` catches the type-level consequences, and the dependency
direction is small enough to check by search (`grep -rn "@/backend\|@tauri-apps" src/domains src/shared` must return
nothing).

If you want the rules enforced mechanically, add ESLint with `eslint-plugin-boundaries` (`default: "disallow"` plus an
allow-list per element type) and `no-restricted-imports` on `domains/**` and `shared/**`. The allow-list that
matches the rules above is:

|From|May import|
|---|---|
|`backend`|backend|
|`platform`|platform, lib|
|`lib`|lib|
|`state`|state, backend, platform, lib|
|`hooks`|hooks, state, backend, platform, lib|
|`ui`|ui, lib|
|`shared`|shared, ui, state, hooks, platform, lib|
|`domains`|domains, shared, ui, state, hooks, lib, platform|
|`app`|everything|
|`entry` (`main.tsx`)|app, state, lib|

### 5.4 Avoiding circular store dependencies

The store graph is intentionally acyclic:

```
conflicts → editor → structure, book, uiConfig, notices
project   → uiConfig, notices, lifecycle
versions  → notices, lifecycle           (does not import project)
```

- Project close is coordinated through `state/lifecycle.ts` (`onBeforeProjectClose` / `onProjectClosed`). Each store registers its own flush/reset callbacks; `projectStore.close()` just runs them.
- `versionsStore` does not read the project author. The `useCommitFlow` hook passes the author in.
- `notices` exposes `registerConflictSink` so it can route `CONFLICT` errors to `conflictsStore` without importing it.

> **Pitfall:** Zustand runs the initializer immediately inside `create(...)`. Never reference the store's own `useXStore` constant inside its initializer (it is still in the temporal dead zone). Use a module-level variable instead (see `flushPersistFn` in `state/book.ts`).

---

## 6. Application lifecycle

### 6.1 Mount order (`app/App.tsx`)

```tsx
<Providers>          // theme + toaster
  <EventsBridge />   // backend event subscription (renders null)
  <Bootstrap />      // restore project or show picker
</Providers>
```

### 6.2 Bootstrap sequence (`app/Bootstrap.tsx`)

1. `Providers` mounts (theme class on `<html>`, `Toaster`).
2. `EventsBridge` mounts and subscribes.
3. Persisted `uiConfig` is already hydrated from `localStorage` (validated by zod).
4. If `lastProjectPath` exists → `projectStore.open(path)`. On failure the path is cleared, an error line is shown on the picker, and flow continues at step 6.
5. On success, `bookStore.load()` runs (triggered by `info.path`), and — if the persisted domain is Structure — `StructureDomain` restores the persisted `selectedFolder` canvas once the tree is available.
6. No project (or open failed) → `ProjectPicker` (Open / Create / Clone). **The rest of the app is not mounted.**
7. Once `projectStore.info` is non-null → `AppLayout` renders with the persisted domain.

While booting, a centered logo is shown (no full-page spinner).

### 6.3 Closing a project

`projectStore.close()`:

1. `runBeforeClose()` — editor flushes all buffers, structure flushes the canvas, book flushes a pending `.mosaicplus/book.json` write.
2. `projectApi.flush()` then `projectApi.close()`.
3. `runClosed()` — every store resets its project-bound state; the editor panel is hidden.
4. `lastProjectPath` is cleared; `info` becomes `null` → the picker is shown.

The editor also flushes on `beforeunload`.

---

## 7. State stores

All stores are Zustand, wrapped in `devtools`. They are exported from `state/index.ts` as `useXStore` hooks (use `useXStore.getState()` outside React).

### 7.1 `projectStore` (`state/project.ts`) — persisted: none

**State**

|Field|Type|Notes|
|---|---|---|
|`info`|`ProjectInfo \| null`|`null` → picker is shown|
|`tree`|`DirEntryDto[]`|Flat listing from the backend|
|`gitStatus`|`GitStatus \| null`|Source of truth for "unversioned"|
|`dirty`|`number`|Pending + in-flight backend writes|
|`author`|`Author \| null`|See below|
|`loading`|`boolean`|Open/create/clone in progress|

**Derived:** `selectUncommittedCount(state)` = modified + added + deleted + untracked. It is **never stored**.

**Actions**

|Action|Behavior|
|---|---|
|`open(path)` / `create(path)`|Adopts the returned `ProjectInfo`, stores `lastProjectPath`, refreshes git status, resolves the author|
|`clone(url, dest)`|`gitApi.clone` then open `dest`|
|`close()`|See [6.3](#63-closing-a-project)|
|`refreshTree()` / `refreshGitStatus()`|Re-fetch from the backend|
|`flush()`|`projectApi.flush()`|
|`setAuthor(a)`|Updates state and persists to `uiConfig.settings`|
|`createFile`, `createFolder`, `renamePath`, `deletePath`|File operations; each refreshes the tree|
|`onTreeChanged()`, `onUncommittedChanged(count)`, `onDirtyChanged(count)`|Event handlers called by `EventsBridge`|

**Author resolution** (the bridge exposes no `git config`): Settings author if both name and email are set; otherwise the author of the latest commit (`gitApi.log(1, 0)`); otherwise `null` (the commit modal then warns).

### 7.2 `editorStore` (`state/editor.ts`)

**Tab**

```ts
interface Tab {
  id: string;            // `${kind}:${path}`
  path: string;
  kind: "current" | "parallel";
  label: string;
  readOnly: boolean;
  pinned?: boolean;
  hash?: string;         // short commit hash (parallel versions)
  currentPath?: string;  // present-day path of a parallel file
}
```

**State:** `tabs`, `activeTabId`, `buffers[tabId]`, `savedContent[tabId]`, `saveState[tabId]` (`"clean" | "pending" | "saving" | "error"`). `saveState` is **per tab** (an extension of the original single value).

**Autosave state machine**

```
clean ──setBuffer──▶ pending ──(300 ms)──▶ saving ──file:saved──▶ clean
                         │                     │
                         └── content equals saved ──▶ clean      └── write fails ──▶ error
```

- `setBuffer` also patches live previews in `structureStore` (piece excerpt) and `bookStore` (manuscript doc).
- "Saved" is displayed **only after** `file:saved` (`onFileSaved`); `fileApi.write` resolving moves the tab to `saving`, not `clean`.
- `flush(tabId)` is called on tab close, project close, and `beforeunload`.

**Actions**

|Action|Behavior|
|---|---|
|`open(path, opts?)`|Reads the file if not already open, adds the tab, activates it, shows the editor panel. `opts`: `kind`, `label`, `readOnly`, `hash`, `currentPath`|
|`close(id)`|Flushes, removes the tab, activates a neighbor. Closing the **last** tab hides the panel|
|`closeOthers`, `closeAll`, `closeByPath`|Respect `pinned` where applicable|
|`activate(id)`, `togglePin(id)`, `reorder(from, to)`|Tab management|
|`setBuffer`, `flush`, `flushAll`|Editing / saving|
|`reloadFromDisk(path)`|Replaces the buffer with disk content (clean state)|
|`returnToPresent(id)`|Closes a parallel tab and opens its `currentPath`|
|`onFileSaved(path)`|Marks the in-flight content as saved if the buffer still equals it|
|`onExternalChange(path, kind)`|Clean tabs follow disk (or close on `Removed`); dirty tabs are left to the conflict flow|

### 7.3 `structureStore` (`state/structure.ts`) — persists `selectedFolder` only

**`selectedFolder`** is `null` when nothing is selected, **`""` for the project root** and a project-relative path for
any other folder. The root has a real canvas, exactly like every other folder, so code must compare with
`=== null` (never test it for truthiness).

**State:** `selectedFolder`, `canvas` (`CanvasMeta \| null`), `canvasDirty`, `canvasLoading`, `edgeResolutions`
(per-connection status from the reading flow), `selection` (piece paths), `tool` (`"select" \| "hand"`),
`excerpts[path]` (`{ title, excerpt, words }`).

**Actions**

|Action|Behavior|
|---|---|
|`selectFolder(folder, files?)`|**Awaits `flush()` first** so no edits are lost, then loads the canvas (`canvasApi.load`; `NOT_FOUND` means "no canvas saved yet" and starts from an empty one). `files` are the folder's direct pieces (see `canvasEntriesForFolder`)|
|`reloadCanvas()`|Flush then reload the current folder|
|`recreateFromVirtualLayout()`|Rewrites the canvas file from the in-memory layout (the "Retry"/repair path)|
|`renamePaths(from, to)` / `removePaths(path)`|Keep the canvas, selection and excerpts consistent after a rename/delete in the tree|
|`updatePiece`, `addPiece`, `removePiece`|Mutate pieces (removal also drops attached connections)|
|`addConnection`, `updateConnection`, `removeConnection`|Connection ids are `max(id) + 1`|
|`setViewState(pan, zoom)`|Stored in `canvas.view_state`|
|`refreshEdgeResolutions()`|Debounced `canvasApi.readingOrder(folder)`; fills `edgeResolutions` so overridden arrows can be painted|
|`setSelection`, `setTool`|UI state|
|`loadExcerpts`, `patchExcerpt`|Card previews|
|`flush()`|Save now|

**Autosave (500 ms) with a single-flight guard**

- Every mutation marks `canvasDirty` and (re)starts a 500 ms timer.
- `flush()` shares one in-flight promise; edits that happen _while saving_ trigger exactly one more pass.
- On failure the dirty flag is restored and the error is reported.
- There is no backend event for canvas saves — the resolved promise is the confirmation.

**Virtual layout.** Markdown files and non-empty directories that are direct children of the selected folder and are
missing from `canvas.pieces` are laid out in a 3-column grid _in memory only_. They become persisted the first time the
canvas is edited. The same applies to a folder (or the project root) that has no canvas file yet.

### 7.4 `versionsStore` (`state/versions.ts`)

**State:** `log`, `hasMore`, `page`, `selectedId`, `compareId`, `diff`, `isRoot`, `diffMode` (`"commit" | "current"`), `stats[commitId]`, `filters` (`{ query, path }`), `fileTouchIds`, `unpushed`, `createOpen`, loading flags (`loadingLog`, `loadingMore`, `loadingDiff`), `busy` (`push`, `pull`, `commit`).

**Actions**

|Action|Behavior|
|---|---|
|`loadLog({ reset })` / `loadMore()`|Pages of 50 via `gitApi.log`; with a path filter it uses `gitApi.fileHistory` (not paginated). Auto-selects HEAD if nothing is selected and prefetches stats for the first 12 commits|
|`selectCommit(id)`|Loads the diff (see below)|
|`setCompare(id)`|Compare two commits (older → newer)|
|`setDiffMode(mode)`|`"commit"`: parent → selected. `"current"`: selected → HEAD|
|`setFilters(patch)`|Changing `path` reloads the log; `query` is applied client-side by `selectVisibleLog`|
|`loadFileHistory(path)`|Fills `fileTouchIds` (accent dot on nodes that touched the open file)|
|`createCommit(message, author)`|Commit, toast, reload the log, select the new commit, `unpushed += 1`|
|`push()` / `pull()`|Toasts; `pull` returns the `PullReport` so the caller can route conflicts|
|`openParallel(id)`|Returns the parallel folder from `checkoutParallel`|
|`restore(id)`|`gitApi.restore`, toast, reload log|
|`onUncommittedChanged()`|300 ms debounce, probes HEAD with `log(1, 0)` and reloads only if HEAD moved|

Diff loading is protected by a token so a slow response never overwrites a newer selection. A commit's diff is taken against its first parent (`CommitInfo.parents[0]`). A commit without parents is the root commit: `isRoot` is set and no diff is requested.

### 7.5 `bookStore` (`state/book.ts`)

The manuscript is **generated from a canvas graph**: the author picks a source canvas (any folder, or the project
root) and the backend resolves its reading order from the pieces and arrows. The Book domain does not reorder files by
hand.

**State:** `sourceFolder` (`string \| null`; `""` is the project root), `readingOrder` (document occurrences, paths may
repeat), `orderFolder`, `orderLoading`, `orderWarnings` (`ExportWarning[]`), `includeToc`, `numberChapters`,
`readingView`, `originLabels`, `saving`, `exporting`, `loaded`, `docs[path]` (`{ text, title, words }`).

**`.mosaicplus/book.json`** (validated with zod; invalid content falls back to the defaults and shows a warning toast):

```json
{ "version": 2, "sourceFolder": "manuscript", "includeToc": true, "numberChapters": true }
```

Files with `version: 1` (the former manual `readingOrder`) still load, but carry no source canvas.

|Action|Behavior|
|---|---|
|`load()`|Reads and validates the book file (a missing file means defaults), then regenerates the order|
|`selectSource(folder)`|Chooses the source canvas, persists it and reloads the order|
|`refreshOrder()`|Flushes the structure store if it shows the same folder, calls `canvasApi.readingOrder(sourceFolder)`, stores `paths` and `warnings`, then loads the documents. Protected by a request id so a slow answer never overwrites a newer one|
|`renamePaths(from, to)` / `removePaths(path)`|Follow tree renames/deletes (a deleted source clears the selection)|
|`setOptions(patch)`|`includeToc`, `numberChapters` — persisted|
|`toggleReadingView`, `toggleOriginLabels`|View flags|
|`loadDocs`, `patchDoc`|Document cache (patched live while typing)|
|`export(format, output)`|Refreshes the order, flushes pending persistence, then calls `exportApi.markdown`/`docx` with `source: { type: "folder", folder: sourceFolder }` and `ordering: "reading_flow"`; toasts the result|

Persistence is debounced (400 ms) and **serialized** through a promise chain so writes never overlap. If
`fileApi.write(BOOK_FILE)` fails with `NOT_FOUND` (the file does not exist yet) it falls back to `fileApi.create` and
writes again; the backend creates `.mosaicplus/` on demand.

### 7.6 `uiConfigStore` (`state/uiConfig.ts`) — persisted in `localStorage` (`mosaicplus.ui`)

|Field|Persisted|Notes|
|---|---|---|
|`domain`|✅|`"versions" \| "structure" \| "book"`|
|`theme`|✅|`"light" \| "dark" \| "system"`|
|`editorWidth`|✅|**Pixels**, min 300|
|`panelWidths`|✅|Percent layouts per `PanelGroup` key|
|`settings`|✅|`authorName`, `authorEmail`, `advancedMode`|
|`lastProjectPath`|✅|Used by Bootstrap|
|`pieceColors`|✅|`path → color` (no backend field exists)|
|`connStyles`|✅|`"<folder>:<id>" → { dashed, straight }` (no backend field exists)|
|`editorVisible`, `editorMaximized`|❌|Transient|

On hydrate, the persisted blob is parsed with a zod schema (`merge`); anything malformed falls back to defaults.

### 7.7 `conflictsStore` (`state/conflicts.ts`)

`conflicts: FileConflict[]` (`{ path, kind, at }`), `activePath`.

|Action|Behavior|
|---|---|
|`push(event)`|Adds/replaces by path; first conflict becomes active|
|`resolveKeepMine(path)`|Writes the editor buffer over the disk file, dismisses|
|`resolveKeepDisk(path)`|Reloads from disk (or closes the tab for `DeletedExternally`), dismisses|
|`dismiss(path)`, `setActive(path)`|Housekeeping|

### 7.8 `noticesStore` (`state/notices.ts`) — extra store

Central error funnel `report(error, context?)` and the current `banner`. See [15. Error handling](#15-error-handling).

---

## 8. Backend integration

### 8.1 Bridge surface (`src/backend`, read-only)

|API|Commands|
|---|---|
|`projectApi`|`open`, `create`, `close`, `flush`, `dirtySummary`, `reconcile`, `recentList`, `recentRemove`|
|`fileApi`|`read`, `write`, `create`, `rename`, `delete`, `list`, `tree`, `snapshot`, `createDir`, `resolveConflict`|
|`canvasApi`|`load(folder)`, `readingOrder(folder)`, `save(folder, meta)`, `create(folder)` — `folder` may be `""` (the project root)|
|`gitApi`|`status`, `commit`, `log`, `diff`, `fileHistory`, `blame`, `fileAt`, `checkoutParallel`, `restore`, `clone`, `push`, `pull`|
|`exportApi`|`markdown(opts)`, `docx(opts)`|

The app's own files are addressed by path through `fileApi` (`BOOK_FILE`) and `canvasApi` (canvases); the helpers
`APP_DIR`, `BOOK_FILE`, `canvasFilePath(folder)`, `isAppPath(path)` and `canvasFolders(tree)` live in `lib/paths.ts` and
mirror the backend layout (`.mosaicplus/…`). The backend never lists `.mosaicplus/` in the tree.

Errors are normalized into `MosaicBackendError` with a stable `code` (`IO`, `INVALID_PATH`, `INVALID_METADATA`,
`NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `GIT`, `CONFLICT`, `NOT_A_PROJECT`, `NO_PROJECT_OPEN`, `AUTH_REQUIRED`,
`EXPORT`, `INTERNAL`).

### 8.2 Events and `EventsBridge`

`app/EventsBridge.tsx` is the **only** subscriber (via `listenBackendEvents`). Mapping:

|Event|Reaction|
|---|---|
|`file:saved`|`editorStore.onFileSaved(path)`|
|`file:save-failed`|`editorStore.onSaveFailed(path, kind, message)`; an error toast when the failure has no path (and is not a drift)|
|`file:external-change`|`editorStore.onExternalChange(path, kind)`; on `Removed`, `structureStore.removePaths` and `bookStore.removePaths` (except for the book file and the open canvas file); then `projectStore.refreshTree()` and, when the change concerns the open canvas (its file `canvasFilePath(folder)` or a created/removed entry inside the folder — the root counts) and it has no unsaved edits, the canvas is reloaded; the same test on the Book source refreshes the reading order; a change to `BOOK_FILE` reloads the book settings|
|`file:conflict`|`conflictsStore.push(event)` + warning toast|
|`project:dirty-changed`|`projectStore.onDirtyChanged(count)`|
|`project:uncommitted-changed`|`projectStore.onUncommittedChanged(count)` (refreshes git status) **and** `versionsStore.onUncommittedChanged()` (keeps the commit tree fresh without a manual refresh)|
|`project:tree-changed`|`projectStore.onTreeChanged()`|
|`project:resync`|Reloads tree, dirty counter and git status, re-reads clean open tabs (discarding those whose file is gone), reloads the selected canvas if it has no unsaved edits, and reloads the book settings|

The effect handles React StrictMode double-mounting with a `cancelled` flag so listeners never leak.

### 8.3 Data model notes

- `CanvasMeta.pieces` is a map `ProjectPath → PieceLayout { x, y, w, h, collapsed }`; connections are `{ id, from, to, label }`; `view_state` is `{ pan_x, pan_y, zoom }`.
- `FileDiff.textual` is parsed as a **unified diff** by `lib/diff.ts`; `FileDiff.canvas` (`CanvasDiff`) feeds the Canvas tab of the commit detail.
- `CommitInfo.timestamp` is in **seconds**; `DirEntryDto.modified_ms` is in milliseconds.

---

## 9. Hooks reference

All hooks live in `src/hooks/` and are re-exported from `hooks/index.ts`.

|Hook|Returns|Responsibility|
|---|---|---|
|`useOpenFile()`|`(path, opts?) => Promise<tabId \| null>`|**Rule 1.** Opens/activates a tab, shows the editor, dispatches `mosaic:focus-editor` so CodeMirror takes focus|
|`useSelectFolder()`|`(folder) => Promise<void>`|Computes the folder's pieces from the tree (`canvasEntriesForFolder`: Markdown files and directories containing Markdown; hidden entries excluded; `""` is the project root) and calls `structureStore.selectFolder` (which flushes first)|
|`useCommitFlow()`|`{ author, changedFiles, busy, submit(message) }`|Flushes editor, canvas and backend, then `createCommit`; refreshes git status. The **only** path to a commit|
|`useSync()`|`{ state, label, ahead, behind, upstream, busy, send, receive, reload }`|`state` is `"synced" \| "ahead" \| "behind" \| "diverged" \| "conflict" \| "no-remote"`, derived from `gitStatus.ahead/behind/upstream`; `label` is the text for the sync chip. `receive` routes pull conflicts to `conflictsStore` and refreshes tree/status; `reload` re-syncs stores after a pull|
|`useExportBook()`|`{ exportBook(format), exporting }`|Shows the native "save as" dialog, then `bookStore.export`|
|`useConflictResolution()`|`{ conflicts, active, setActive, keepMine, keepDisk, later }`|Wraps `conflictsStore` with toasts|
|`useProjectPicker()`|`{ loading, openExisting, openPath, createNew, cloneRepo, closeProject }`|Folder dialogs + project lifecycle|
|`useFileOps()`|`{ newFile, newFolder, rename, move, remove, revealOnCanvas, openInExternalEditor, revealOnDisk, viewHistory }`|File-system operations with tab/canvas bookkeeping|
|`useCanvasActions()`|`{ createPieceAt, addExistingPiece }`|Create `untitled.md` at a canvas point, or add an existing file (drag from the tree)|
|`useParallelVersion()`|`{ openFolder(commitId), openFileAtVersion(commitId, path) }`|`openFolder` exports the version to a sibling folder and reveals it; `openFileAtVersion` opens a read-only tab of a Markdown file at that commit (`gitApi.fileAt`, no checkout)|
|`useUnversioned()`|`Set<string>`|Paths with changes not yet in a version (amber dot)|
|`usePanelSizes(key, fallback)`|`{ initial, onLayout }`|Persisted percentage layout for a `PanelGroup`|

---

## 10. UI layers and shared components

The window is composed of five layers; only **Layer 3** changes when the domain changes.

```
┌────┬──────────────────────────────────────────────┐
│ L0 │ L1  TopBar (project menu · search · tools)   │
│ S  ├──────────────────────────────────────────────┤
│ i  │ L2  TabsBar                                  │
│ d  ├───────────────────────────────┬──────────────┤
│ e  │ L3  Domain area               │ L4  Editor   │
│ b  │ (Structure / Versions / Book) │ (optional)   │
│ a  │                               │              │
│ r  │                               │              │
└────┴───────────────────────────────┴──────────────┘
```

### 10.1 Layer 0 — `DomainSidebar`

76 px rail with the mosaic logo and three entries (Versions, Structure, Book). The active entry has a tinted background and a left accent bar. No status indicators.

### 10.2 Layer 1 — `TopBar`

- **Project menu:** Open, Create, Clone (dialog), Reveal in file manager, Close.
- **`SearchPalette`:** flex-1 field; `Cmd/Ctrl+K` focuses it. Results: files (up to 6), already-loaded commits (up to 4), settings entries. Arrow keys / Enter / Escape supported.
- **Right cluster:** keyboard-shortcuts cheat sheet; **sync menu** (Send, Receive, Reload project) with a state dot (green = synced, amber = ahead, red = conflict); avatar menu (author, Settings); overflow menu (Settings, toggle theme, Close project).

### 10.3 Layer 2 — `TabsBar`

- Never collapses: shows `No file open` plus the trailing `+` (opens `FilePicker`) when empty.
- Each tab: file icon, name, amber dot (unversioned), blue dot (autosave pending/saving), pin icon, hover `…` menu, close `×`. Middle-click closes.
- Menu / context menu actions: Close, Close others, Close all, Pin/Unpin, Reveal in folder tree, Reveal on canvas.
- Tabs are reorderable with dnd-kit (horizontal sortable).
- The active tab has a lighter background and an accent underline. Parallel tabs show a branch icon.

### 10.4 Layer 3 — domain area

Rendered by `AppLayout` inside a horizontal `PanelGroup`. Each domain has its own sub-splits whose sizes are persisted per domain key (`structure`, `versions`, `book`).

### 10.5 Layer 4 — Editor (`EditorPanel`)

Shown only when `editorVisible && activeTabId !== null`.

- **Resizable**, min 300 px, width persisted (px) in `uiConfigStore`.
- **Header:** file icon + name; actions: view toggle (cycles Write → Split → Preview), focus mode (maximize), close panel.
- **Breadcrumb** (e.g. `MANUSCRIPT / ACT-1 / CHAPTER-1.MD`, uppercase, muted) above the body.
- **Body:** `EditorBody` (CodeMirror 6) and/or `MarkdownPreview`.
- **Footer:** `N words` + `Saved | Unsaved | Saving… | Could not save`; `External editor` link.
- **Parallel version:** a banner `⚠ Parallel version · <hash> · read-only` with a **Return to present** button; the body is read-only.
- Closing the panel does **not** close tabs; clicking a tab reopens it; closing the last tab closes the panel.

**`EditorBody` details**

- One `EditorView` for the whole panel; per-tab `EditorState` (undo history, selection) is cached in a `Map` and swapped on tab change.
- The store buffer is the source of truth: typing flows to `setBuffer`; external reloads are dispatched into the view (guarded by a `silent` flag to avoid feedback loops).
- Read-only is a `Compartment` (`EditorState.readOnly` + `EditorView.editable`).
- Listens for `mosaic:focus-editor` to take focus.
- Styling uses the CSS design tokens, so it follows the light/dark theme automatically; Markdown headings, quotes, emphasis and code have a `HighlightStyle`.

### 10.6 Other shared components

|Component|Purpose|
|---|---|
|`FilePicker`|Dialog with search + file list. Used by the tabs `+` and by Book "add file" (`markdownOnly`, `exclude`)|
|`ProjectPicker`|Full-screen Open / Create / Clone|
|`CloneDialog`|URL input, then folder chooser|
|`SettingsModal`|Author name/email, theme, advanced mode|
|`ErrorBanner`|Top-of-domain danger banner + pending-conflicts banner with **Review**|
|`ConflictModal`|"Keep my version / Keep version on disk / Decide later" (accept deletion for `DeletedExternally`)|

### 10.7 L4 primitives (`shared/ui`)

`Button` (primary / secondary / ghost / danger; sm / md / icon), `Menu*` (dropdown) and `Context*` (context menu), `Dialog`, `Switch`, and `misc`: `StatusDot`, `Avatar`, `Kbd`, `Input`, `Eyebrow`, `Spinner`, `EmptyState`, `MosaicLogo`.

---

## 11. Domains

### 11.1 Structure

Layout: **Folder tree** (default 24 %) | **Canvas** (76 %), with the editor beside them when open.

#### Folder tree (`FolderTree`)

- Header `Folders & files` with a `+` menu (New folder / New file in the selected folder or the project root) and a **filter** field.
- The first row is **Project root**: selecting it opens the root's canvas (`selectedFolder === ""`), like any folder. The list under it is built from the flat listing (`buildTree`): hidden entries are omitted (the backend already hides `.mosaicplus/`); folders first, then files, alphabetical; folders are implied by file paths.
- Rows: chevron + icon + name; amber dot for unversioned files; a small grid icon on folders that contain Markdown documents (they can be shown as a canvas); the selected folder and the file open in the editor are highlighted.
- Interactions: click folder → select + load canvas (`useSelectFolder`); click file → `useOpenFile`; drag a file or a non-empty folder onto the canvas (native HTML5 drag, MIME `application/x-mosaic-path`) → add as a piece.
- Context menu: Reveal in editor, Reveal on canvas, New file here, Rename…, Move…, Delete (confirmation shows the full path; the OS trash is used). Renaming or deleting a folder also moves or removes its canvases — that is done by the backend.
- Footer legend explains the grid icon.

#### Canvas (`Canvas`)

- **Ribbon:** breadcrumb (`project` › folder › …; the current level is not clickable and every parent navigates); Select / Pan tools; **Connect** (enabled when exactly 2 pieces are selected); `…` menu (Add piece, Fit to screen, Reload canvas).
- **The project root is a canvas too**: its pieces are the root's Markdown files and folders. A folder without a saved canvas starts from the virtual grid ([§7.3](#73-structurestore-statestructurets--persists-selectedfolder-only)).
- **Surface:** 24 px dotted grid that follows pan/zoom; the world is a CSS-transformed layer (`translate` + `scale`).
- **Pan/zoom:** Pan tool, middle mouse button, or `Space` + drag pans; mouse wheel pans; `Ctrl/Cmd` + wheel zooms around the cursor (0.25×–2×). Pan/zoom are saved to `view_state` (debounced).
- **Pieces (`Piece`):** card with file name, optional amber dot, `…` menu, title (serif) and excerpt. Collapsed cards show only the header with an expand chevron. Selected cards get an accent border and four corner resize handles. Folder pieces are cards for non-empty directories.
    - Drag: `@dnd-kit` (`distance: 4` activation so clicks still work); deltas are divided by zoom; dragging a selected piece moves the whole selection; connections follow live.
    - Menu: Open in editor, Open in external editor, Collapse/Expand, View history, color (Default / Sage / Sand / Sky / Rose), Remove from canvas (**does not delete the file**).
    - **Semantic zoom:** below 60 % zoom, cards show titles only.
- **Selection rules:** click selects and opens the file (`useOpenFile`); `Ctrl/Cmd+click` toggles multi-select without opening; clicking empty space clears the selection. A card **never** becomes a text input.
- **Create piece:** double-click empty space → creates `untitled.md` (unique name) at that point and opens it in the editor.
- **Connections:** Bezier (or straight) arrows between the facing sides of two cards. The label chip sits at the curve midpoint; double-click to edit inline (Enter commits, Escape cancels). Right-click → edit label, straight/curved, solid/dashed, remove. `Delete`/`Backspace` removes the selected connection. **Overridden arrows** — those whose precedence the generated reading order could not keep (`edgeResolutions`) — are drawn in red and thicker, with a tooltip saying whether a cycle or a heavier chain caused it.
- **Navigator (`CanvasNavigator`):** bottom right, only when the content does not fit the viewport — a clickable, draggable mini-map with zoom controls under it.
- **Bottom toolbar (`CanvasToolbar`):** `Canvas view · Write in the editor` hint; zoom `− 100 % +` (disabled at the limits), a 100 % reset and a _fit_ button.
- **Empty states:** `Select a folder to view its canvas`; `Nothing on this canvas yet` + `+ New file`; load failure with a **Retry** button.

### 11.2 Versions

Layout: **Commit tree** (34 %) | **Commit detail** (66 %), with a full-width **action bar** (48 px) at the bottom.

#### Commit tree (`CommitTree`, `CommitNode`)

- Header: `Version history` + current branch name.
- **Ghost node** at the top: dashed amber circle, `Unversioned changes`, and `N files · working folder`. Clicking opens the _Create version_ modal.
- **Commit nodes** (newest first): relative time, bold message, summary line (`3 files · +94 −32 words` once stats are loaded, or `Project created` for the root). HEAD has an accent ring and a `HEAD` chip; nodes touching the open file show a small accent dot on the left.
- **Virtualized windowing:** fixed 84 px rows with overscan; more commits load near the bottom (`loadMore`).
- **Interactions:** click selects; `Ctrl/Cmd+click` toggles comparison with another commit. Context menu: Open as parallel folder, Restore this version (with confirmation), Copy message, View changed files.
- A path filter (set by _View history_) shows a chip with **Clear**.

#### Commit detail (`CommitDetail`, `DiffView`)

- `SELECTED VERSION` (or `Comparing two versions`) + `branch · shortHash`; large serif heading; author avatar, full date; `N files changed`, `+X words`, `−Y words`.
- Actions: **Open as parallel folder**, **Restore this version**.
- Tabs: **Text**, **Canvas**, **Files N**, plus a `Read-only comparison` label.
- **Comparison base:** `This version's changes` vs `Selected version → Current file`.
- **Text:** one `DiffView` per file — header (`path`, `+N −M`, click opens the _current_ file), dual line numbers, add/delete tinting (deletions struck through), and `··· N unchanged lines` dividers between hunks. Read-only.
- **Canvas:** SVG ghost overlay for moved pieces (dashed = before, solid = after) plus a list of added/removed pieces and connections.
- **Files:** list of changed files; clicking one filters the Text tab to it.
- Clicking a file in a diff opens the **current** version in the editor. To read an old version use _Open as parallel folder_.

#### Action bar (`VersionsActionBar`)

`+ Create version` (primary) · sync chip (`Synchronized`, `N ahead`, `Conflicts`) · `Send` · `Receive` · `Filters` menu · `Search commits...` field.

#### Create version modal (`CreateVersionModal`)

- Autofocused message textarea (`Cmd/Ctrl+Enter` submits).
- Author line `Author: Name <email>`, or a warning when no author is configured.
- Changed-files list (all checked and disabled — see [limitations](#16-known-limitations-and-backend-gaps)).
- `Cancel` / `Create version`; shows a spinner while committing.

### 11.3 Book

Layout: **Action bar** on top, then **Reading order** (24 %) | **Manuscript** (76 %). The manuscript is generated from the
graph of a canvas ([§7.5](#75-bookstore-statebookts)); nothing is reordered by hand here — to change the order, change the
arrows on the canvas.

#### Action bar (`BookActionBar`)

Title `Book`; a **canvas selector** (`Select a canvas`, `Project root`, then every folder that contains Markdown —
`canvasFolders(tree)`); **Export** (Markdown / DOCX → `ExportModal`); **Preview** (toggles _reading view_). Export and
Preview are disabled while there is no source or no document.

The selector's `<option>` values carry a prefix (`dir:`) because the project root is the empty folder name and
therefore cannot be an option value on its own.

#### Reading order (`ReadingOrder`)

- Header `Reading order` + `From canvas graph`.
- **Graph warnings** above the list, one line each: a piece that branches, pieces that converge, separate connected sections, a broken cycle, a missing or skipped document, an empty canvas.
- Each row: file icon, zero-padded index, bold file name, title, and `section · N words`; amber dot if unversioned; the row matching the active editor tab gets a tinted background and a left accent bar. Click opens the file (**Rule 1**).
- The list is read-only. A piece can appear more than once (a junction repeated as context for a branch).
- Footer: `N document occurrences in manuscript`. Empty state: `Generating reading order…` or `No Markdown pieces in this graph.`

#### Manuscript (`Manuscript`)

- Strip: `MANUSCRIPT` and a toggle (`Annotated view` / `Reading view · Origins visible/hidden`).
- A centered "page" with:
    - **Title block:** title from `front-matter/title.md` (or the project name), author, and a dedication line from `front-matter/dedication.md`. These two files are consumed by the title block and not rendered as sections.
    - **Contents** (if `includeToc`): two columns, numbered, clickable (smooth-scroll to the section). Unnumbered entries (e.g. files starting with `interlude`) show `—`.
    - **Sections:** each file shows an origin chip (`03 path · N words`), a heading (`1. Title` when `numberChapters`), the rendered body, and a centered divider `end of path ↗`.
- **Read-only.** Clicking a block calls `useOpenFile(sourcePath)`; the block matching the active tab gets a left accent bar and tint.
- **Reading view** hides origin chips and dividers.
- Empty state: `Select a canvas graph with Markdown pieces`.

#### Export (`ExportModal`)

Toggles for table of contents and chapter numbering, then the native "save as" dialog; the export uses the source canvas
and `ordering: "reading_flow"`. On success a toast reports the number of exported documents and warnings.

---

## 12. Cross-cutting behaviors

### Rule 1 — Universal file-click contract

Every click on a file — canvas piece, folder-tree row, tab, manuscript block, reading-order row, diff header — goes through `useOpenFile(path)`: activate/open the tab, show the editor, focus CodeMirror.

### Rule 2 — Viewers are read-only

Canvas, commit tree, diff and manuscript do not edit text. Allowed inline edits are canvas data only: arrow labels, piece positions/sizes/colors.

### Rule 3 — Debounced autosave, manual commit

Files: 300 ms. Canvas: 500 ms. `.mosaicplus/book.json`: 400 ms. `git.commit` is invoked **only** from `useCommitFlow` (Create version modal).

### Rule 4 — Loading states

Every async action shows a subtle inline indicator (`Spinner`, disabled buttons). There are no full-page spinners except the brief boot logo. Toasts confirm: version created, push, pull, export, conflict detected, restore.

### Rule 5 — Error handling

See [15. Error handling](#15-error-handling).

### Keyboard and mouse shortcuts

|Action|Shortcut|
|---|---|
|Focus search|`Cmd/Ctrl + K`|
|Close a tab|Middle-click|
|Create a piece|Double-click empty canvas|
|Multi-select pieces|`Cmd/Ctrl + click`|
|Compare two versions|`Cmd/Ctrl + click` on a second commit|
|Pan canvas|`Space` + drag, middle mouse, Pan tool, or wheel|
|Zoom canvas|`Ctrl/Cmd + wheel`, toolbar buttons|
|Delete selected connection|`Delete` / `Backspace`|
|Submit commit message|`Cmd/Ctrl + Enter`|

### Empty and edge states

|Situation|UI|
|---|---|
|No project|`ProjectPicker` full-screen|
|No tabs|Tabs bar shows `No file open` + `+`|
|No folder selected|`Select a folder to view its canvas`|
|Folder without files|`This folder has no files yet` + `+ New file`|
|No commits|`Project created · just now`|
|No selected version|`Select a version to see what changed`|
|Empty reading order|`Select files to compose the manuscript` + `+ Add files`|
|Conflict detected|Top banner + modal|
|Parallel version open|Editor banner with `Return to present`|

---

## 13. Design system

### 13.1 Tokens (`src/index.css`)

Colors are CSS variables on `:root` (light) and `.dark`, surfaced to Tailwind as semantic names (`bg-bg`, `text-muted`, `border-border`, …).

|Token|Light|Dark|Use|
|---|---|---|---|
|`--bg`|`#faf9f5`|`#181b19`|App background|
|`--rail`|`#eae9e2`|`#121412`|Sidebar, tab strip|
|`--field`|`#f0efe8`|`#212522`|Inputs, diff headers|
|`--soft`|`#e6ebe1`|`#26332b`|Selected rows|
|`--hover`|`#f1f0ea`|`#1e221f`|Hover|
|`--border`|`#dedfd6`|`#2c322d`|1 px borders|
|`--fg` / `--muted` / `--faint`|`#2a312c` / `#6c736b` / `#9aa096`|`#e4e7e1` / `#97a098` / `#6c746d`|Text|
|`--accent`|`#536f5a`|`#86a78f`|Sage accent|
|`--amber`|`#cf9f5e`|`#d4a560`|Unversioned dot|
|`--blue`|`#6e92c7`|`#7fa0d4`|Autosave dot|
|`--card`, `--canvas`|`#fcfbf8`, `#f4f3ec`|`#1d211e`, `#161917`|Cards, canvas|
|`--del-*` / `--add-*`|salmon / green tints|dark equivalents|Diff|

> The colors were taken from the reference screenshots (sage-green palette).

### 13.2 Typography

- **Inter** — UI.
- **Lora** — editorial serif for canvas cards, editor, diffs, commit titles and the manuscript.
- **JetBrains Mono** — commit hashes and paths in code-like contexts.

### 13.3 Shape, spacing and motion

- Radii: 6 px cards, 4 px inputs, full for dots.
- 1 px muted borders; spacing follows the 4/8/12/16/24/32 scale.
- Motion: 120–160 ms ease-out; menus use a small pop, dialogs fade in; status dots are never animated.
- Canvas background: 24 px dot grid via `radial-gradient`, scaled with zoom.

### 13.4 Theming

`Providers` toggles the `dark` class on `<html>` from `uiConfigStore.theme`; `"system"` follows `prefers-color-scheme` live. Changing the theme from the Settings modal, the avatar/overflow menu, or the search palette updates it everywhere (CodeMirror included, since it uses the CSS variables).

---

## 14. Persistence reference

|What|Where|Mechanism|
|---|---|---|
|UI preferences (domain, theme, editor width, panel sizes, settings, last project, piece colors, connection styles)|`localStorage["mosaicplus.ui"]`|Zustand `persist` + zod validation on hydrate|
|Selected folder|`localStorage["mosaicplus.structure"]`|Zustand `persist` (`selectedFolder` only)|
|File content|Project files via `fileApi.write`|Autosave (300 ms)|
|Canvas layout, connections, view state|`<project>/.mosaicplus/canvases/<folder>/.canvas.json` (root: `.mosaicplus/canvases/.canvas.json`) via `canvasApi.save`|Autosave (500 ms), single-flight|
|Book source canvas & export options|`<project>/.mosaicplus/book.json` via `fileApi.write`|Debounced (400 ms), serialized|
|Versions|Git (backend)|Manual, via Create version|

Not persisted across restarts: open tabs, editor visibility, selection, compare state, filters.

---

## 15. Error handling

All errors are funneled through `noticesStore.report(error, context?)`:

|Error|Presentation|
|---|---|
|`IO`, `INVALID_PATH`, `INVALID_METADATA`, `NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `GIT`, `EXPORT`, `AUTH_REQUIRED`, `NOT_A_PROJECT`, `NO_PROJECT_OPEN`|Inline **danger banner** at the top of the domain (`ErrorBanner`), dismissible|
|`CONFLICT`|Routed to `conflictsStore` (via the registered sink) → banner + `ConflictModal`; falls back to a warning toast if no path is provided|
|Anything else (`INTERNAL`, plain `Error`s)|**Toast**|
|Conflict events from the backend (`file:conflict`)|`conflictsStore.push` + warning toast|

Stores catch backend errors themselves (e.g. a failed canvas save restores `canvasDirty`; a failed file write sets that tab to `error`), so components rarely need `try/catch`.

---

## 16. Known limitations and backend gaps

These are places where the bridge does not expose what the specification assumed. Each is handled with a documented fallback:

|Area|Limitation|Current behavior|
|---|---|---|
|Partial commits|`git_commit` takes no file list|Create-version checklist is read-only; **all** changes are committed|
|Branch graph|The commit tree is drawn as a single list|A commit's diff is taken against `parents[0]`; merge commits show their first parent|
|Sync status|`behind` only changes on pull (there is no fetch-only command)|`useSync` derives `synced / ahead / behind / diverged / conflict / no-remote` from `gitStatus`|
|Author|`ProjectInfo` has no author|Settings → latest commit author → none|
|Piece color / arrow style|`PieceLayout` / `Connection` have no such fields|Stored locally in `uiConfigStore` (per machine, not in the project)|
|Canvas-bearing folders|There is no per-folder flag: any visible folder (and the project root) can be a canvas|The tree marks folders that contain Markdown (`canvasFolders`); the canvas file is created on the first edit|
|Unplaced files|Backend does not auto-populate canvases|Markdown files missing from the canvas are laid out in a virtual grid until the first edit|
|Unchanged-lines dividers|Only diff hunks are available|The `··· N unchanged lines` divider is informational (not expandable)|
|Multi-line preview|Preview renders headings, paragraphs, quotes, `**bold**`, `*italic*`, `` `code` `` only|Lists, tables, images and links are shown as plain text|

### Deferred to v2 (intentionally not implemented)

Blame UI, visual canvas diff, merge conflict resolver beyond _keep mine / keep disk_, global manuscript text search, multi-select operations on the commit tree beyond Ctrl+click compare, branch create/merge/rebase UI, multi-window parallel projects.

---

## 17. Extending the app

### Add a new store

1. Create `src/state/<name>.ts` with `create<State>()(devtools(..., { name }))`.
2. If it holds project-bound data, register `onProjectClosed(() => reset)` and (if it has pending writes) `onBeforeProjectClose(flush)` from `state/lifecycle.ts`.
3. Export it from `state/index.ts`.
4. Do **not** import another store that (transitively) imports this one — use `getState()` from the lower store only.

### Add a domain hook

Create `src/hooks/useX.ts`, combine store actions (and the backend through stores or `@/backend`), export from `hooks/index.ts`. Components should only call the hook.

### React to a new backend event

1. Add the handler in `app/EventsBridge.tsx` (and extend `listenBackendEvents` in the bridge if the event is new — that is a bridge change).
2. Implement a store action that handles it; keep the bridge free of logic.

### Add a new domain

1. Add the id to `Domain` in `uiConfig.ts` and an entry to `DomainSidebar`.
2. Create `src/domains/<name>/<Name>Domain.tsx` using `usePanelSizes("<name>", [...])`.
3. Register it in the `DomainView` map in `app/AppLayout.tsx`.

### Add a canvas piece action

Extend the `actions` array in `domains/structure/Piece.tsx`; it feeds both the `…` dropdown and the context menu.

---

## 18. Testing and verification checklist

Automated checks (all must pass):

```bash
npm run typecheck
npm run build
```

Manual acceptance checklist (inside Tauri, ~1440×900, light and dark):

1. The four persistent layers are always visible; switching domains only replaces Layer 3.
2. Tabs persist across domain switches.
3. Clicking a file anywhere opens the editor beside the current domain.
4. The canvas never allows inline text editing; only arrow labels and layout edits are inline.
5. Typing shows `Unsaved` → `Saving…` → `Saved`, and `Saved` appears only after `file:saved`.
6. Creating a version updates the commit tree without a manual refresh.
7. The Book source canvas and export options survive an app restart (`.mosaicplus/book.json`).
8. The layout visually matches the reference screenshots in both themes.
9. All async operations show a loading state and toast feedback.
10. `grep -rn "@/backend\|@tauri-apps" src/domains src/shared` returns nothing (layer rule 1).
11. The project root opens a working canvas: pieces can be moved and connected, and the layout is still there after reopening the project.
12. The author's folders contain no JSON; canvases and book settings are only under `.mosaicplus/`, which never appears in the tree.
13. Renaming a folder that has canvases keeps them (including nested ones); deleting it removes them.

Additional scenarios worth testing: switching canvas folders right after a drag (no lost edits), external edit of an open clean file (buffer follows disk), external edit of a dirty file (conflict modal), closing the app with unsaved typing (flush on close), invalid `.mosaicplus/book.json` (warning toast, defaults), and opening a parallel version then _Return to present_.

---

## 19. Glossary

| Term                          | Meaning                                                                                   |
| ----------------------------- | ----------------------------------------------------------------------------------------- |
| **Piece**                     | A file represented as a card on a folder's canvas                                         |
| **Canvas**                    | The per-folder arrangement of pieces, connections and view state; the project root has one too |
| **App folder (`.mosaicplus/`)** | Hidden folder at the project root with everything the app writes: canvases and book settings |
| **Version**                   | A Git commit, created manually                                                            |
| **Unversioned**               | A file with changes not yet in any version (amber dot)                                    |
| **Parallel version / folder** | A read-only checkout of a past version opened beside the present project                  |
| **HEAD**                      | The latest version of the current branch                                                  |
| **Reading order**             | The list of documents generated from a canvas graph that makes up the manuscript          |
| **Manuscript**                | The rendered concatenation of the reading order                                           |
| **Origin label / chip**       | Small marker in the manuscript showing which file a block comes from                      |
| **Ghost node**                | The dashed "Unversioned changes" node at the top of the commit tree                       |
| **Single-flight**             | A guard that lets only one save run at a time, re-running once if edits arrived meanwhile |
# MosaicPlus backend

Rust crate of the MosaicPlus desktop application (Tauri 2). The React/TypeScript frontend lives in the same
repository and talks to it only through the typed bridge in `src/backend/`. The complete reference — architecture,
invariants, every module, the IPC contract, flows and on-disk formats — is in
[`Docs/Backend-Doc.md`](Docs/Backend-Doc.md); this page is the short version.

## Layout

| Module | Responsibility |
|---|---|
| `src/modules/error` | Shared error model and stable IPC serialization |
| `src/modules/paths` | Validated root-relative paths, directory entries and the `.mosaicplus/` layout |
| `src/modules/fs` | The only module that touches the disk |
| `src/modules/canvas` | Canvas schema, validation and semantic diff (pure) |
| `src/modules/persist` | Asynchronous write-behind worker |
| `src/modules/store` | In-memory project state and external-change reconciliation |
| `src/modules/git` | Git2 backend, canvas-aware diff and status cache |
| `src/modules/export` | Document ordering (reading flow), Markdown and DOCX export |
| `src/modules/project` | Project lifecycle and orchestration |
| `src/modules/ipc` | Tauri commands, DTOs, application state and event bridge |

## Where a project keeps its data

Everything the app writes lives in the hidden `.mosaicplus/` folder at the project root, and nothing else is added
to the author's folders:

```text
<project>/.mosaicplus/book.json                        Book settings
<project>/.mosaicplus/canvases/.canvas.json            canvas of the project root
<project>/.mosaicplus/canvases/<folder>/.canvas.json   canvas of <folder>
```

Commit `.mosaicplus/` together with the text so canvases are versioned. The folder is hidden from the author's tree
and cannot be changed through the file commands.

## Frontend integration

Enable the default `tauri-app` feature and point `tauri.conf.json` `build.frontendDist` at the compiled React
application. The 36 registered commands, their arguments and the events are listed in `Backend-Doc.md` §6 and
mirrored by `src/backend/commands.ts`. `ExportOptionsDto.source` is a tagged object:

```json
{ "type": "folder", "folder": "chapters" }
```

or

```json
{ "type": "explicit_order", "paths": ["chapters/one.md", "chapters/two.md"] }
```

`folder` may be `""` (the project root). The application state is created once in `src/lib.rs`;
`register_commands` only installs the invoke handler.

## Build and test

```sh
cargo test --no-default-features --lib      # domain code only, no WebKit needed
cargo test                                  # everything, including IPC and the contract tests
cargo clippy --all-targets -- -D warnings
```

The full desktop build needs the Tauri/Wry system packages and libgit2 on Linux (see `Backend-Doc.md` §2.1).
# MosaicPlus Backend — Technical Documentation

Rust backend of the MosaicPlus desktop application (Tauri 2). It owns the project's files, keeps them
consistent between memory and disk, versions them with Git, and exports them to Markdown and Word. The
React/TypeScript frontend talks to it only through the typed bridge in `src/backend/`
(`commands.ts`, `events.ts`, `types.ts`, `errors.ts`, `invoke.ts`).

> **Source of truth for the wire format:** the TypeScript bridge. The Rust types are written to match it,
> and `tests/contract.rs` fails if they drift. Field names on the wire are **snake_case**.

> **About this document.** It is the single reference for the backend: product invariants, engineering
> conventions, module scopes and internals, reference, flows and quality gates. See
> [§3](#3-architecture), [§4](#4-design-principles-and-invariants), [§11](#11-testing-and-quality-gates) and
> [§12](#12-extending-the-backend).

## Table of contents

1. [Overview](#1-overview)
2. [Getting started](#2-getting-started)
3. [Architecture](#3-architecture)
4. [Design principles and invariants](#4-design-principles-and-invariants)
5. [Module reference](#5-module-reference)
   - [error](#51-error) · [paths](#52-paths) · [fs](#53-fs) · [canvas](#54-canvas) · [persist](#55-persist)
   - [store](#56-store) · [git](#57-git) · [export](#58-export) · [project](#59-project) · [ipc](#510-ipc) · [lib.rs](#511-librs)
6. [IPC reference](#6-ipc-reference)
7. [Key flows](#7-key-flows)
8. [On-disk formats](#8-on-disk-formats)
9. [Configuration and tunables](#9-configuration-and-tunables)
10. [Concurrency model](#10-concurrency-model)
11. [Testing and quality gates](#11-testing-and-quality-gates)
12. [Extending the backend](#12-extending-the-backend)
13. [Frontend usage examples](#13-frontend-usage-examples)
14. [Limitations and known gaps](#14-limitations-and-known-gaps)

---

## 1. Overview

MosaicPlus is a writing tool. A **project** is a normal folder on disk containing Markdown documents
(*pieces*), optional **canvases** (a folder whose pieces are laid out spatially and connected by labeled
arrows), and a Git repository. The backend provides:

| Capability | Summary |
|---|---|
| **In-memory source of truth** | Every `.md` file and the app's own files in `.mosaicplus/` are loaded at open. Reads never touch the disk. |
| **Safe persistence** | Edits are written behind the scenes: debounced, coalesced, ordered, atomic, and checked for external drift so nothing is ever silently overwritten. |
| **External change handling** | A file watcher plus periodic reconciliation merge outside edits; real collisions become explicit *conflicts* the author resolves. |
| **Canvas model** | Validated, versioned schema, deterministic JSON on disk, semantic diffs. Every folder — **including the project root** — can have a canvas. |
| **App data in one place** | Everything the app writes (canvases, book settings) lives in the hidden `.mosaicplus/` folder at the project root; the author's folders contain only the author's files. |
| **Git** | Init, status, commit, log, diff (with canvas-aware diffs), file history, blame, parallel checkout, restore with safety snapshot, clone, push, pull. |
| **Export and reading order** | Markdown or DOCX, ordered by connections, spatial position, name or the generated *reading flow* (complete source-to-sink routes covering every arrow; merges and splits repeat documents, cycles are cut and reported); table of contents and chapter numbering. |
| **Typed IPC** | 36 Tauri commands and 8 event channels with stable, machine-readable error codes. |

Scale and quality: ~13.5k lines of Rust (12.5k in `src/`, 1k in `tests/`), `#![forbid(unsafe_code)]`, no
`unwrap`/`expect`/`panic` in production code, 180 automated tests (166 unit, 4 architecture, 9 contract, 1 end-to-end).

---

## 2. Getting started

### 2.1 Requirements

* Rust ≥ 1.85 (edition 2021), tested with 1.89.
* Tauri 2 prerequisites for your OS (on Linux: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
  `libayatana-appindicator3-dev`, `librsvg2-dev`, `libsoup-3.0-dev`, `libssl-dev`, `pkg-config`).
* The domain code does **not** need Tauri/WebKit: build with `--no-default-features` to compile and test it
  on a headless machine.

### 2.2 Layout of the crate

```text
src-tauri/
├── Cargo.toml              # features: default = ["tauri-app"]
├── .cargo/config.toml      # resolver: prefer versions compatible with rust-version
├── build.rs                # runs tauri_build only when the tauri-app feature is on
├── tauri.conf.json         # reference config (strict CSP)
├── capabilities/default.json
├── src/
│   ├── main.rs             # calls mosaicplus_lib::run()
│   ├── lib.rs              # composition root: Tauri builder + graceful shutdown
│   └── modules/
│       ├── error/    paths/    fs/    canvas/    persist/
│       ├── store/    git/      export/    project/    ipc/
└── tests/
    ├── architecture.rs     # dependency graph and "no surprises" rules
    ├── contract.rs         # Rust ⇄ TypeScript bridge contract; reads src/backend/*.ts and src/lib/paths.ts directly
    └── e2e.rs              # complete author journey
```

### 2.3 Build, run, test

```bash
# Full application (needs Tauri system libraries)
cargo tauri dev            # or: cargo build

# Domain code only (no WebKit needed): all unit tests
cargo test --no-default-features --lib

# Everything, including the IPC layer and the contract tests
cargo test --lib --test architecture --test contract --test e2e

# Quality gates
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

### 2.4 Cargo features

| Feature | Default | Effect |
|---|---|---|
| `tauri-app` | yes | Enables `tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener`, the `ipc` module, `run()` and the binary. Without it only the domain modules compile. |

The crate keeps Tauri's `staticlib`/`cdylib`/`rlib` crate types (mobile template). A debug build of the static
library is large; trim `crate-type` if you only target desktop.

### 2.5 Main dependencies

| Crate | Used for |
|---|---|
| `tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener` | Desktop shell, folder picker, open/reveal files in the OS |
| `tokio`, `tokio-util` | Async runtime, channels, cancellation |
| `git2` | Git (libgit2) |
| `notify`, `notify-debouncer-full` | File watching |
| `ignore` | Directory scan honoring `.gitignore` |
| `dashmap`, `parking_lot` | Concurrent maps, locks |
| `blake3` | Content hashing |
| `tempfile` | Atomic writes |
| `trash` | Deleting to the OS trash |
| `pulldown-cmark`, `docx-rs` | Markdown parsing, DOCX generation |
| `serde`, `serde_json`, `thiserror`, `tracing` | Serialization, errors, logging |

---

## 3. Architecture

### 3.1 Layers and allowed dependencies

Modules form a strict, acyclic graph (enforced by `tests/architecture.rs`). Arrows mean "may import".

```mermaid
graph TD
    ipc --> project
    project --> store
    project --> git
    project --> export
    project --> persist
    export --> store
    store --> persist
    store --> canvas
    store --> fs
    persist --> fs
    git --> canvas
    canvas --> paths
    fs --> paths
    paths --> error
    fs --> error
    persist --> error
    store --> error
    git --> error
    export --> error
```

| Module | May import | Responsibility |
|---|---|---|
| `error` | — | `MosaicError`, error codes, serialization |
| `paths` | error | `ProjectPath` (validated relative path), `DirEntry`, `layout` (where the app keeps its files in `.mosaicplus/`) |
| `fs` | error, paths | The only module that touches the disk |
| `canvas` | error, paths | Pure canvas model: schema, validation, diff |
| `persist` | error, fs, paths | Write-behind worker |
| `store` | error, paths, fs, canvas, persist | In-memory project state and its state machine |
| `git` | error, paths, canvas | Git behind a trait |
| `export` | error, paths, fs, canvas, store | Markdown/DOCX export |
| `project` | all domain modules | Orchestration, background tasks, app state |
| `ipc` | all | Tauri commands, DTOs, event bridge |

Modules can be built and tested in dependency order: `error → paths → fs → canvas → persist → store → git →
export → project → ipc → lib.rs`. Each module's public API is intentionally narrow and re-exported from its
`mod.rs`.

Additional enforced rules:

* `tauri` appears only in `ipc` (and `lib.rs`).
* `std::fs` appears only in `fs`, with two documented exceptions: `git/git2_impl.rs` (the exclude file,
  empty-destination check, removing stale tracked files on restore) and `project/recent.rs` (reading its JSON).
* No `.unwrap()`, `.expect(`, `panic!(`, `todo!(`, `unimplemented!(` or `unsafe` in production code.

### 3.2 Runtime picture

```text
 React frontend ──invoke──▶ ipc::commands ──▶ App ──▶ Project ──▶ ProjectState (memory)
        ▲                                                │   │          │
        │ events                                         │   │          ├─▶ persist channel ─▶ PersistWorker ─▶ fs (atomic writes)
        └──────── ipc::events (bridge) ◀── broadcast ◀───┘   │          │
                                                             │          └◀─ callbacks (saved / error)
                                  fs watcher ─▶ fs_loop ─────┘
                                  reconcile / resync / status loops
                                  Git2Backend (blocking, via spawn_blocking)
```

* **`App`** holds at most one open **`Project`**.
* **`Project`** owns the `ProjectState`, the persistence worker, the watcher, the git backend and four
  background tasks.
* **`ProjectState`** is the single in-memory source of truth. Commands mutate it synchronously and enqueue
  persistence; they never wait for the disk.

### 3.3 Module scopes

What each module owns, and what it deliberately refuses to know. Keeping the refusals is what keeps the graph acyclic.

| Module | Owns | Deliberately does not |
|---|---|---|
| `error` | The closed `MosaicError` set, stable codes, `{ code, message, details }` serialization | Perform I/O, know any other module, write UI prose beyond a short canonical message |
| `paths` | Validated root-relative paths (`ProjectPath`), `DirEntry`, the `.mosaicplus/` layout | Touch the disk, know Git, the store or persistence |
| `fs` | **All** disk access: atomic writes, bounded reads with encoding detection, hashing, tree scan, trash, watcher | Know what a project, canvas, dirty file or Git is; decide whether an event is the app's own echo; keep content in memory; decide conflicts (it only computes hashes) |
| `canvas` | Canvas model, validation, deterministic JSON, semantic diff | Any I/O; know the store, Git or the disk |
| `persist` | Write-behind worker: debounce, coalescing, ordering, drift check, retries, flush | Know what a canvas is or what Git is; decide *what* to write (the store does) |
| `store` | In-memory source of truth, file state machine, counters, events, reconcile, canvases | Write to the disk itself (it enqueues commands), run Git, scan more than the reconcile asks |
| `git` | Git behind the `GitBackend` trait, status cache, canvas-aware diff | See the store, the watcher or the persistence queue |
| `export` | Choosing and ordering documents, Markdown/DOCX rendering | Modify the project (it only writes the requested output file) |
| `project` | Lifecycle, composite operations, background tasks, recent projects | Know Tauri; hold domain rules of its own |
| `ipc` | Tauri commands, DTOs, event bridge, application state | Contain business logic |
| `lib.rs` | Composition root: builder, state, handler registration, graceful shutdown | Contain any behavior |

### 3.4 Module internals

| Module | Files | Main crates |
|---|---|---|
| `error` | `types.rs` (`MosaicError`, `ConflictKind`), `serialize.rs` | `thiserror`, `serde`, `serde_json` |
| `paths` | `project_path.rs` (`ProjectPath`), `dir_entry.rs`, `layout.rs` (`.mosaicplus/` mapping) | `serde` |
| `fs` | `atomic.rs` (atomic write, rename, trash, symlink guard), `read.rs` (bounded read, encoding, hash), `tree.rs` (scan), `watch.rs` (debounced watcher) | `notify`, `notify-debouncer-full`, `blake3`, `tempfile`, `ignore`, `trash` |
| `canvas` | `schema.rs` (model + deterministic JSON + schema version), `validate.rs`, `diff.rs` | `serde`, `serde_json` |
| `persist` | `command.rs` (`PersistCommand`, errors, callback), `io.rs` (`FileIo` trait), `worker.rs` | `tokio`, `tokio-util` |
| `store` | `state.rs` (state and queries), `files.rs` (mutations and canvases), `sync.rs` (watcher events, reconcile, persist callbacks), `conflict.rs` (`decide`), `events.rs` (`DomainEvent`) | `dashmap`, `parking_lot`, `tokio` |
| `git` | `backend.rs` (trait and DTOs), `git2_impl.rs`, `diff.rs` (text and canvas diff), `status_cache.rs` | `git2` |
| `export` | `order.rs` (document selection and ordering), `markdown.rs`, `docx.rs` | `pulldown-cmark`, `docx-rs` |
| `project` | `mod.rs` (`Project`), `tasks.rs` (background loops), `app.rs` (`App`), `recent.rs` | `tokio` |
| `ipc` | `mod.rs` (state, registration), `dto.rs`, `events.rs`, `commands/{project,files,canvas,git,export}.rs` | `tauri` |

Orchestration modules (`project`, `export`) add no external crates beyond those above.

---

## 4. Design principles and invariants

1. **Memory is the source of truth while the project is open.** Reads (`file_read`, `file_list`,
   `project_tree`, `canvas_load`) never touch the disk.
2. **No lost writes.** Every accepted edit is eventually written, or reported through `SaveFailed`/`Conflict`.
   `commit`, `restore`, `pull`, `checkout_parallel`, project switch and shutdown flush first.
3. **No silent overwrites.** Before replacing a file the worker compares the disk hash with the last hash
   it knows. A mismatch becomes a conflict; the external version stays on disk until the author decides.
4. **Atomic writes.** Temp file in the destination folder → `fsync` → permissions copied → rename → parent
   `fsync` (Unix). Readers never see a half-written file.
5. **Deletes are recoverable.** Deleting sends the path to the OS trash; there is no permanent-delete
   fallback. If the trash fails, the file stays and an `operation_failed` error is reported.
6. **Order is preserved.** Writes, renames, deletes and directory creations for a project are applied in the
   order issued; structural operations act as barriers for pending writes.
7. **Deterministic files.** Canvas JSON is serialized with sorted keys, pretty-printed, LF line endings and a
   trailing newline, so Git diffs are minimal and stable.
8. **Never touch what the author did not ask for.** The backend never edits canvas metadata on its own, never
   creates or modifies `.gitignore`, and never moves HEAD during `restore`.
9. **Containment.** Paths are validated lexically (`ProjectPath`) and the worker additionally resolves
   symlinks before writing, so nothing can escape the project root.
10. **Closed error set with stable codes.** The frontend branches on `code`, never on message text.
11. **No panics in production code.** Failures are values.
12. **The author's folders stay clean.** Everything the app writes (canvases, book settings) lives under
    `.mosaicplus/`. The folder is invisible in the author's tree (`project_tree`, `file_list`) and cannot be
    created into, renamed or deleted through the file commands.

### 4.1 Product invariants

These come from the product definition and constrain every module.

| | Invariant | How the backend honors it |
|---|---|---|
| P1 | **Files are the source of truth.** No database. | The only data outside the project is the recent-projects list in the OS config dir. |
| P2 | **The app never creates structure on its own.** | It writes canvas data only when the author creates or edits a canvas; it never renames, never infers chapters, never adds pieces by itself. |
| P3 | **Never auto-commit.** | Canvas drags are autosaved to disk but touch Git only when the author commits. |
| P4 | **Never lose the author's work.** | Atomic writes; drift check before overwriting; deletes go to the OS trash; `restore` snapshots first; files that are not valid UTF-8 are never written back. |
| P5 | **Real Git, standard format.** | No custom sync, no custom history. |
| P6 | **Human-readable, diff-friendly files.** | Pretty-printed JSON, sorted keys, trailing newline, LF endings. |
| P7 | **Portable projects.** | Persisted paths always use `/`; names invalid on Windows are rejected on every OS, so a repository cloned elsewhere opens. |
| P8 | **Offline-first.** | The network is touched only by explicit clone / push / pull. |

### 4.2 Engineering conventions

* **No panics** (`unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, unchecked indexing) and no `unsafe` in
  production code; enforced by `tests/architecture.rs` and `#![forbid(unsafe_code)]`.
* **Documentation and tests:** every public item has a `///` comment; every module has unit tests; behavior that
  crosses modules is tested in `tests/` or in the `project` integration tests.
* **Derives:** public data types derive `Debug` and `Clone` (and `PartialEq` when their fields allow), plus
  `Serialize` (and `Deserialize` when they are inputs).
* **Wire naming:** snake_case on IPC; camelCase inside the canvas file (see [§8](#8-on-disk-formats)). Timestamps
  cross IPC as `u64` milliseconds (`modified_ms`); Git commit times are Unix seconds; hashes are hex strings;
  `ProjectPath` is a `/`-joined string. The TypeScript bridge is hand-written and checked against Rust by the
  contract tests (no generated bindings).
* **Blocking policy:** all `fs`, `git2` and hashing work is blocking. Sync modules stay sync; async callers
  (`persist`, `project`, `ipc`) run it through `tokio::task::spawn_blocking`.
* **Locking policy:** never hold a `DashMap` guard or lock while sending on a channel, emitting an event or calling
  another module — copy what you need, drop the guard, then act. `parking_lot` locks (no poisoning). `broadcast`
  send errors (no receivers) are ignored.
* **Logging:** `tracing` macros are allowed everywhere; only the binary installs a subscriber.
* **Quality gate** before a change is considered done: see [§11](#11-testing-and-quality-gates).

---

## 5. Module reference

### 5.1 `error`

`MosaicError` is the only error type crossing module boundaries (`MosaicResult<T>` alias). It is `Clone`,
`Send + Sync + 'static`.

| Variant | Code | `details` payload |
|---|---|---|
| `Io { path, message, kind }` | `IO` | `{ path, kind }` (`kind` = `std::io::ErrorKind` name) |
| `InvalidPath { reason }` | `INVALID_PATH` | `null` |
| `InvalidMetadata { folder, reason }` | `INVALID_METADATA` | `{ folder }` |
| `NotFound { path }` | `NOT_FOUND` | `{ path }` |
| `AlreadyExists { path }` | `ALREADY_EXISTS` | `{ path }` |
| `Unsupported { reason }` | `UNSUPPORTED` | `null` |
| `Git { operation, message }` | `GIT` | `{ operation }` |
| `Conflict { path, kind }` | `CONFLICT` | `{ path, kind }` |
| `NotAProject { path }` | `NOT_A_PROJECT` | `{ path }` |
| `NoProjectOpen` | `NO_PROJECT_OPEN` | `null` |
| `AuthRequired { remote }` | `AUTH_REQUIRED` | `{ remote }` |
| `Export { reason }` | `EXPORT` | `null` |
| `Internal { message }` | `INTERNAL` | `null` |

Serialized form (what the frontend receives as the rejected value of `invoke`):

```json
{ "code": "CONFLICT", "message": "conflict at \"a.md\": DirtyVsExternal",
  "details": { "path": "a.md", "kind": "DirtyVsExternal" } }
```

* Paths inside `details` always use `/` as separator.
* `ConflictKind` is `"DirtyVsExternal"` (buffer has unsaved edits and the file changed on disk) or
  `"DeletedExternally"` (buffer has unsaved edits and the file was deleted).
* Helpers: `code()`, `io_from(path, err)`, `git(op, msg)`, `internal(msg)`, `not_found(path)`.
* On the frontend `normalizeBackendError` turns this payload into `MosaicBackendError` (`code`, `details`).

### 5.2 `paths`

**`ProjectPath`** is a normalized, validated path relative to the project root. Its internal form is always
`/`-joined, so behavior is identical on Windows, macOS and Linux. It serializes as a plain string and works as
a JSON map key.

Construction (`ProjectPath::new`) normalizes `\` to `/`, drops empty and `.` components, and **rejects**:

| Rule | Examples |
|---|---|
| Empty path | `""`, `"."` |
| Absolute paths / drive letters | `/etc/x`, `C:\x` |
| `..` anywhere | `a/../b` |
| `.git` component (case-insensitive) | `a/.GIT/config` |
| Windows reserved names (stem before the first dot) | `CON`, `nul.txt`, `COM1` |
| Characters `< > : " \| ? *` and control characters | `a:b`, `a\nb` |
| Component ending in `.` or space | `dir./x`, `x ` |
| Component > 255 bytes, total > 1024 bytes | — |
| Non-UTF-8 | — |

The project root is a separate value (`ProjectPath::root()`, the empty path; its wire form is `""`). It is
accepted where a *folder* is expected — `file_list`, every `canvas_*` command and the `folder` of an export source —
and rejected by every other command.

Useful operations: `resolve(root)` (absolute path), `join`, `strip_prefix`, `parent_folder`, `file_name`,
`extension`, `starts_with` (component-wise: `ab/c` does **not** start with `a`).

**`paths::layout`** is the single place that knows where the app keeps its own files (the frontend mirrors it in
`src/lib/paths.ts`, and a contract test fails if the two drift):

| Function | Result |
|---|---|
| `book_file()` | `.mosaicplus/book.json` |
| `canvas_dir(folder)` | `.mosaicplus/canvases/<folder>` (the root maps to `.mosaicplus/canvases`) |
| `canvas_file(folder)` | `.mosaicplus/canvases/<folder>/.canvas.json` (the root: `.mosaicplus/canvases/.canvas.json`) |
| `canvas_folder(path)` | Inverse of `canvas_file`; `None` for any other path |
| `is_app_path(path)` / `is_app_data(path)` | Inside `.mosaicplus/` / a file the app reads and writes itself (book settings or a canvas) |

**Hidden folders** (any component starting with `.`) have no canvas (`canvas_file` fails with `INVALID_PATH`). That
rule is also what makes the layout collision-free: a mirror folder is always named like a visible project folder,
while the canvas file next to it starts with a dot. `.mosaicplus` itself is a valid path; it is *reserved* by the
store (see [§5.6](#56-store)).

**`DirEntry`** `{ path, kind: File | Dir, size, modified }`; on the wire `DirEntryDto`
`{ path, kind: "File" | "Dir", size, modified_ms }`.

### 5.3 `fs`

Blocking API and the only module that talks to the disk. Async callers use `spawn_blocking`.

| Function | Behavior |
|---|---|
| `write_atomic(path, bytes)` | Creates missing parents; temp file named `.mosaic-tmp-*` in the destination folder; write, flush, `fsync`; copies the existing file's permissions; renames over the target; `fsync`s the parent (Unix). |
| `hash_bytes`, `hash_file` | BLAKE3. `hash_file` streams with a 64 KiB buffer. `Blake3Hash` is displayed/serialized as 64 lowercase hex chars. |
| `read_with_limit(path, max)` | Reads and classifies: `Utf8`, `LossyUtf8` (invalid UTF-8, decoded lossily), `Binary` (NUL in the first 8 KiB or > 5 % control bytes; `content` empty). The hash is always over the **raw bytes**; BOM and CRLF are preserved. Over the limit → `UNSUPPORTED`. |
| `scan_tree(root, opts)` | Recursive listing, root excluded, sorted by path. Skips `.git/`, temp files and names that are not valid `ProjectPath`s; **never follows symlinks** (they are not listed). With `respect_gitignore` it honors `.gitignore` even without a repository. Empty folders are included. |
| `rename_path(from, to)` | Refuses to overwrite (`ALREADY_EXISTS`); creates the parent of `to`. |
| `remove_path(path)` | Sends to the OS trash; missing path is success; never permanent deletion. |
| `ensure_within_root(root, target)` | Canonicalizes the root and the deepest existing ancestor of `target`; fails with `INVALID_PATH` if it escapes (symlink defense). |
| `probe`, `file_meta`, `canonicalize`, `dir_is_empty`, `create_dir` | Small typed wrappers used by the other modules. |
| `WatcherHandle::start(root, tx)` | Debounced recursive watcher (400 ms). See below. |

`scan_tree` **does** list `.mosaicplus/` (the store needs those files); hiding it from the author is the store's job.

**Watcher.** Emits `FsEvent` with absolute paths: `Modified`, `Created`, `Removed`, `Renamed { from, to }`,
`Bulk`. Events for `.git`, `.mosaic-tmp-*` files and paths outside the root are dropped. More than 64 events in
one batch, a watcher error, or a full channel collapse into a single `Bulk` ("please reconcile"). Dropping the
handle stops the watcher. The callback runs on a foreign thread and uses `try_send`, so it can never block.

### 5.4 `canvas`

Pure model — no I/O.

```rust
CanvasMeta { folder, schema_version, pieces: BTreeMap<ProjectPath, PieceLayout>,
             connections: Vec<Connection>, view_state: ViewState }
PieceLayout { x, y, w, h, collapsed }
Connection  { id, from, to, label }
ViewState   { pan_x, pan_y, zoom }
```

All paths in memory and on the wire are **root-relative**; on disk they are **relative to the canvas folder**
(so renaming the folder never invalidates the file). `folder` is the empty string for the project root, whose
canvas works exactly like any other folder's (pieces are the root's direct children).

**Validation** (`CanvasMeta::validate`, also run on load and before every save):

* all numbers finite; piece `w`, `h` > 0; `zoom` > 0;
* connection ids unique and < 2^53 (JavaScript-safe);
* every connection endpoint is a key of `pieces`;
* labels ≤ 500 characters (empty labels are allowed).

Failure → `INVALID_METADATA { folder }`.

**Serialization.** `to_json` produces sorted keys at every level, pretty printing, LF endings, a trailing
newline; connections are ordered by `id`. Deterministic: the same canvas always yields the same bytes.
`from_json(bytes, folder)` parses and validates. Piece paths outside the canvas folder make `to_json` fail.

**Schema version.** Only `schemaVersion` 1 is read. A missing or different version is rejected with
`INVALID_METADATA`; there is no migration code while the application is in its test phase (see
[§12](#12-extending-the-backend) for how to add one).

**Dangling pieces** (`dangling(exists)`): pieces whose file no longer exists. Loading tolerates them;
**saving** rejects them (see `canvas_save`).

**Semantic diff** (`diff_canvases(a, b)` → `CanvasDiff`): `added_pieces`, `removed_pieces`, `moved`
(`{ path, from: [x, y], to: [x, y] }`), `connections_added`, `connections_removed`. Connections are compared by
`(from, to, label)` — changing only the id is not a difference. Size, collapsed state and viewport are ignored.

### 5.5 `persist`

The write-behind worker: one Tokio task per open project that owns the receiving end of the persistence
channel.

**Commands** (`PersistCommand`)

| Command | Semantics |
|---|---|
| `Write { path, snapshot, content_hash, expected_disk_hash }` | Coalesced per path: a newer write replaces the payload but keeps the **oldest** `expected_disk_hash`. Flushed after a quiet period (`debounce`) or `max_wait`, whichever comes first. |
| `CreateDir { path }` | Barrier: pending writes are flushed first. |
| `Rename { from, to }` | Barrier. Refuses to overwrite. Re-keys the worker's own "last written" hashes. |
| `Delete { path }` | Drops pending writes under that path **before** the barrier, then moves to trash. |
| `Flush { ack }` | Drains everything queued before it, then answers with the first error since the previous flush (or `Ok`). |

**Executing a write** (in order):

1. `ensure_within_root` (symlink defense).
2. If `verify_on_write` and the file exists, hash the disk. The expected hash is the worker's own last write
   for that path, else the command's `expected_disk_hash`.
   * disk hash == content being written → nothing to do, reported as saved;
   * disk hash == expected → proceed;
   * otherwise → **drift**: the file is left untouched, `DriftDetected` is reported, `flush` returns
     `CONFLICT`. A file that exists when `None` was expected is also drift.
3. `write_atomic`, retried up to `max_retries` times with a 50 ms backoff → `WriteFailed` on exhaustion.
4. On success the hash is remembered (so consecutive writes never produce a false drift) and
   `PersistCallback::on_saved(path, hash)` fires.

**Errors** (`PersistErrorKind`, serialized `snake_case`): `write_failed`, `drift_detected`, `operation_failed`
(rename/delete/create-dir), `cancelled` (worker dropped with writes pending).

**Lifecycle.** `PersistWorker::flush()` is async; `shutdown()` performs a final flush and waits for the task.
Dropping the worker without `shutdown` aborts without writing and reports `cancelled` for every pending path.
If every command sender is dropped the worker flushes what it has and keeps serving control requests.

**Options** (`PersistOptions`): `verify_on_write = true`, `max_retries = 2`, `debounce = 500 ms`,
`max_wait = 3 s`.

Disk access goes through an internal `FileIo` trait, so tests inject failures without touching the real disk.

### 5.6 `store`

`ProjectState` is the in-memory source of truth for one open project. Its methods are synchronous and never
wait on the disk (the three that do disk I/O — `on_fs_event`, `reconcile`, `resolve_conflict` — are called
through `spawn_blocking`).

#### What it holds

| Data | Type | Notes |
|---|---|---|
| Files | `DashMap<ProjectPath, FileEntry>` | Loaded `*.md` files and the app's files under `.mosaicplus/` |
| Canvases | `DashMap<folder, CanvasMeta>` | Parsed cache, kept in sync with the canvas file; the root is key `""` |
| Tree | `RwLock<BTreeMap<ProjectPath, DirEntry>>` | **Every** file and folder, loaded or not. The public `tree()` / `list_dir()` hide `.mosaicplus/` |
| Queues | persistence `mpsc::Sender`, `broadcast::Sender<DomainEvent>`, ordered `deferred` queue | |
| Counters | `dirty`, `in_flight`, `uncommitted` (atomics) | |

What is loaded: the author's `*.md` files and the **app files** (`is_loadable_path`: `.mosaicplus/book.json` and the
canvas files under `.mosaicplus/canvases/`), up to **5 MiB** (`MAX_LOAD_BYTES`). Any other file under
`.mosaicplus/` is ignored. Larger files, binary files and non-UTF-8 files are listed in the tree and loaded
**read-only** (empty content for binary/too large, lossy content for invalid UTF-8). Other files (images,
`.txt`, …) appear only in the tree.

Each `FileEntry` stores: content (`Arc<String>`), content hash, `on_disk_hash` (`None` = never saved), size,
mtime, `state`, `in_flight`, `needs_enqueue`, `retry_at`, and a mode (`Editable` / `ReadOnly(reason)`).

#### State machine

```mermaid
stateDiagram-v2
    [*] --> Clean: populate / loaded from disk
    Clean --> Dirty: write_file / create_file
    Dirty --> Dirty: write_file (coalesced)
    Dirty --> Clean: write completed with latest hash\nor disk equals memory
    Dirty --> Conflicted: disk changed or deleted\n(fs event, reconcile, drift on write)
    Conflicted --> Dirty: resolve KeepMine
    Conflicted --> Clean: resolve TakeTheirs\nor disk equals memory
    Clean --> Clean: external change → reload
    Clean --> [*]: external delete → entry dropped
```

* A **Conflicted** entry still accepts edits in memory but nothing is enqueued until the author resolves it.
* `DirtySummary.pending_writes` counts entries whose state is not `Clean` (Dirty **and** Conflicted).
  `in_flight` counts entries with a write currently queued in the worker.
* Counters are updated by one function (`account(before, after)`) on every state transition, so they cannot
  drift. `DirtyChanged` is emitted only when the dirty count actually changes.

#### Decision table (`decide`)

Pure function over `(state, memory_hash, old_disk_hash, new_disk)`; used by watcher events and by `reconcile`.

| New disk state | Condition | Decision |
|---|---|---|
| Hash == `old_disk_hash` | — | `NoOp` (our own write, or a touch) |
| Hash == memory hash | any state | `AdoptClean` (record the hash, mark Clean) |
| Other hash | Clean | `Reload` (replace content, emit `external_change: Modified`) |
| Other hash | Dirty | `ConflictModified` (keep memory, emit `conflict: DirtyVsExternal`) |
| Other hash | Conflicted | `NoOp` (already reported once) |
| Missing | never saved (`old_disk_hash == None`) | `NoOp` (the write simply has not happened yet) |
| Missing | Clean | `Remove` (drop entry, `external_change: Removed`, `tree_changed`) |
| Missing | Dirty | `ConflictDeleted` (`conflict: DeletedExternally`) |
| Missing | Conflicted | `NoOp` |

Entries with `in_flight == true` are ignored by external-change handling (the worker's drift check covers
them).

#### Public API

**Reads (memory only):** `read_file`, `file_snapshot` (content plus `dirty`, `conflicted`, `read_only`,
`on_disk_hash`), `list_dir`, `tree`, `is_dir` (the root counts), `get_canvas`, `load_canvas`, `contains`,
`conflicted_paths`, `dirty_summary`.

**The app folder.** `.mosaicplus/` is managed by the app: `create_dir`, `delete` and `rename` (as source or
destination) reject any path inside it with `INVALID_PATH`. Its files are still readable and writable by path — the
frontend keeps the book settings in `.mosaicplus/book.json` that way. An app file that does not exist yet follows the
normal rule (`write_file` → `NOT_FOUND`, then `create_file` and `write_file`), except that `create_file` does not
need the parent folders to exist: they are recorded in memory and the persistence worker creates them on disk
together with the file.

**Mutations**

| Method | Behavior and errors |
|---|---|
| `write_file(path, content)` | Replaces content, marks Dirty, enqueues a write. Identical content is a no-op. `NOT_FOUND` if unknown; `UNSUPPORTED` if read-only or in the tree but not loaded. Writing a canvas file refreshes the canvas cache. |
| `create_file(path)` | Entry starts Dirty with `on_disk_hash = None`; an empty file is queued. `ALREADY_EXISTS`; `NOT_FOUND` if the parent folder is missing (app files excepted, see above). |
| `create_dir(path)` | Adds the folder to the tree and queues `CreateDir`. Same errors; `INVALID_PATH` inside `.mosaicplus/`. |
| `delete(path)` | Removes files, canvases and tree nodes of the whole subtree from memory immediately, fixes counters, queues `Delete` (trash). **When the path is a folder, its mirror under `.mosaicplus/canvases/` (the folder's canvas and those of its sub-folders) is deleted too.** `NOT_FOUND` if unknown. |
| `rename(from, to)` | Moves files, tree nodes and cached canvases (rewriting root-relative piece paths). **When a folder is renamed, its canvas mirror is renamed in the same operation** (`Rename(from→to)` then `Rename(.mosaicplus/canvases/from → …/to)`), so nested canvases follow. Stale canvas data already sitting at the destination is dropped first; if the new name is hidden the canvases are dropped. Dirty entries are re-queued under their new names. Errors: `NOT_FOUND`, `ALREADY_EXISTS`, `INVALID_PATH` (moving a folder into itself, root, app folder). Renaming a *piece* does **not** edit the canvas that references it. |
| `save_canvas(folder, meta)` | `folder` may be the root. Forces `meta.folder`, validates, rejects dangling pieces (`INVALID_METADATA` listing the missing paths), serializes deterministically, updates the cache and writes the canvas file (created if missing). Unchanged JSON queues nothing. `NOT_FOUND` if the folder is not a known directory; `INVALID_PATH` for hidden folders. **Never touches Git.** |
| `create_canvas(folder)` | `folder` may be the root. Creates the folder if needed and an empty canvas. `ALREADY_EXISTS` if the canvas file exists. |
| `resolve_conflict(path, KeepMine \| TakeTheirs)` | `KeepMine`: re-reads the disk hash, goes back to Dirty and queues the write. `TakeTheirs`: reloads from disk (or drops the entry if the file is gone). Resolving a non-conflicted file is a no-op. |

**Synchronization:** `on_fs_event(FsEvent)`, `reconcile()`, `invalidate_disk_stamps()`.

* `on_fs_event` handles single-file events through `decide`. Directory events, renames and unknown
  directories are routed to a full `reconcile`. Paths in `.git`, temp files and paths outside the root are
  ignored. New files are loaded if loadable and announced with `external_change: Created` + `tree_changed`.
* `reconcile()` scans the disk and applies `decide` to every loaded file, hashing only those whose size or
  mtime differ from what was recorded; adds files that appeared; rebuilds the tree from the scan **keeping**
  files and folders that exist only in memory and have not been written yet. Returns
  `ReconcileReport { scanned, drift_resolved, conflicts }` where `conflicts` is the number of files currently
  in conflict.
* `invalidate_disk_stamps()` forgets recorded mtimes so the next `reconcile` re-hashes everything (used after
  bulk disk changes such as restore and pull).

**Persistence callbacks:** `on_persist_completed(path, hash)`, `on_persist_error(error)`,
`resync_persist_queue()`.

| Persist outcome | Effect on the entry |
|---|---|
| Completed with the latest hash | Clean, `in_flight` cleared, `file_saved` + `dirty_changed` |
| Completed with an older hash (newer edits exist) | Stays Dirty, `on_disk_hash` updated, `file_saved` still emitted |
| `drift_detected` | Dirty → Conflicted, `save_failed` + `conflict: DirtyVsExternal` |
| `write_failed` | `in_flight` cleared, retried by `resync_persist_queue` after 5 s |
| `cancelled` | `in_flight` cleared, re-queued by the next resync |
| `operation_failed` | `save_failed` event only |

**Back-pressure.** Enqueueing uses `try_send` and never blocks. If the channel is full:

* a write marks the entry `needs_enqueue`;
* a rename/delete/create-dir goes to an **ordered `deferred` queue**; while it is non-empty, later writes are
  also held back (`needs_enqueue`) so they cannot overtake a pending rename.

A one-second background loop calls `resync_persist_queue()`, which first drains `deferred` in order and then
re-sends entries that need it.

#### Events (`DomainEvent`)

| Variant | Wire `type` | Fields |
|---|---|---|
| `FileSaved` | `file_saved` | `path` |
| `SaveFailed` | `save_failed` | `path` (nullable), `kind`, `message` |
| `ExternalChange` | `external_change` | `path`, `kind: "Modified" \| "Created" \| "Removed"` |
| `Conflict` | `conflict` | `path`, `kind: "DirtyVsExternal" \| "DeletedExternally"` |
| `DirtyChanged` | `dirty_changed` | `count` |
| `UncommittedChanged` | `uncommitted_changed` | `count` |
| `TreeChanged` | `tree_changed` | — |

Events are collected while holding map guards and emitted **after** the guards are dropped.

### 5.7 `git`

Git sits behind the `GitBackend` trait (blocking). The default implementation, `Git2Backend`, stores only the
repository root and opens the repository per operation (`git2::Repository` is not `Sync`). Git operates on the
working tree **on disk** and never sees the store — that is why the project layer flushes before calling it.

#### `GitBackend`

| Method | Behavior |
|---|---|
| `open_or_init(root)` | Opens the repository at `root` (never searches parent folders) or initializes it with branch `main`. Ensures `.git/info/exclude` contains `.mosaic-tmp-*` (once). Does **not** create `.gitignore`. |
| `status()` | `GitStatus { branch, upstream, ahead, behind, modified, added, deleted, untracked }`; each path appears in exactly one list (priority: deleted > added > untracked > modified); `total()` feeds the "not yet versioned" counter. Works on an unborn branch. **`ahead`/`behind`/`upstream`** are computed locally from the remote-tracking ref (configured upstream, else `origin`, else the first remote): no remote → `0`/`0`/`null`; remote configured but branch never pushed → `ahead` = all local commits, `upstream = null`; otherwise real counts with `upstream` like `"origin/main"`. `behind` is as of the last fetch/pull. |
| `commit(message, author)` | Rejects an empty message. Stages everything (respecting `.gitignore`, including deletions). Idempotent: if the resulting tree equals the parent's, returns the existing commit instead of creating an empty one. Errors with "nothing to commit" on an empty first commit. |
| `log(limit, offset)` | Newest first (time-sorted). Empty on an unborn branch. `CommitInfo { id, short_id (7 chars), message, author, timestamp (seconds), parents }` — `parents` is empty for the root commit and has two entries for a merge. |
| `diff(from, to)` | Tree-to-tree with rename detection. Binary files report `"Binary files differ"`. For canvas metadata files, `FileDiff.canvas` carries the **semantic** diff; if either side fails to parse it is `None` and the textual diff is still returned — diffing never fails because of a broken canvas. |
| `file_at(commit, path)` | Content of `path` as stored in `commit`, read from the object database (no checkout, nothing touched on disk). `NOT_FOUND` if the file did not exist in that commit, `UNSUPPORTED` if it is binary (contains NUL), invalid commit id → `GIT`. |
| `file_history(path)` | Commits where the file's content id differs from the first parent's (including the commit that created it). Does not follow renames. |
| `blame(path, range?)` | Line authorship at HEAD; 1-based inclusive range, clamped to the file. `NOT_FOUND` if the file is not in HEAD. |
| `checkout_parallel(commit, dest)` | Exports the commit's tree into `dest` without touching the main repository's HEAD, index or working tree and without creating a worktree. `dest` must be missing or empty (`ALREADY_EXISTS`). The exported folder has no `.git`. |
| `restore(commit)` | See below. |
| `clone_repo(url, dest, auth)` | Clones and ensures the exclude rule. Works without an open project. |
| `push(remote, auth)` | Pushes the current branch. Reports `PushReport { updated, commits_pushed }` (commits ahead of the remote-tracking ref). Server-side rejections are detected and returned as `GIT` errors. |
| `pull(remote, auth)` | See below. |

**`restore(commit)`**

1. Takes a **safety snapshot**: stages the whole working tree (tracked and untracked) into a temporary tree,
   creates a commit object **without moving any ref**, and stores it as
   `refs/mosaic/pre-restore/<unix-ts>` (a numeric suffix avoids overwriting earlier snapshots). The on-disk
   index is not modified.
2. Forces the working tree and index to the target commit's tree. Tracked files that do not exist in the
   target are removed; untracked files are left alone.
3. **HEAD and the branch do not move** and no commit is created; the author reviews and commits (or not).

To recover from a restore: `git checkout refs/mosaic/pre-restore/<ts> -- .` (or inspect the snapshot).

**`pull(remote, auth)`**

1. Refuses with a `GIT` error if the working tree has any change (`status().total() > 0`).
2. Fetches `+refs/heads/<branch>:refs/remotes/<remote>/<branch>`. A remote without that branch → "not updated".
3. Up to date → `updated: false`. Fast-forward (and unborn local branch) → moves the branch and checks out.
4. Diverged → merge. **If the merge has conflicts it is aborted**: the repository is returned to a clean state
   (no merge-in-progress, working tree reset to HEAD) and the conflicting paths are returned in
   `PullReport.conflicts`. Otherwise a merge commit is created (`Merge branch '<b>' of <remote>`).
5. The project layer then reconciles memory with the new disk state and merges any in-memory conflicts into the
   report.

#### Authentication

```rust
enum GitAuth { SshAgent, SshKey { key_path }, Token { token }, None }
trait CredentialsProvider { fn load(&self, remote: &str) -> MosaicResult<GitAuth>; }
```

* If the caller passes `GitAuth::None` and the backend was built with `Git2Backend::with_credentials(provider)`,
  the provider is called **once per remote operation** (an explicit auth never calls it).
* The credentials callback gives up after 2 attempts, so a wrong password cannot loop forever.
* Authentication-looking failures (`ErrorCode::Auth`, 401/403, "authentication"…) map to `AUTH_REQUIRED
  { remote }`.
* `GitAuth`'s `Debug` output redacts tokens. It is not `Serialize`.
* `new_app_state` currently builds `Git2Backend::new()` without a provider — see [§14](#14-limitations-and-known-gaps).

#### `StatusCache`

`Mutex<Option<GitStatus>>` with `get`, `invalidate`, `refresh(&dyn GitBackend)`. It has no timer of its own;
`project` decides when to refresh.

### 5.8 `export`

`export(state, options)` renders the selected pieces **from memory** (unsaved edits are included) and writes the
output file atomically.

```rust
ExportOptions { source, format: Markdown | Docx, ordering, include_toc, number_chapters, output }
ExportSource  = Folder(canvas folder, root allowed) | ExplicitOrder(Vec<ProjectPath>)
ExportOrdering = Connections (default) | Spatial | Alphabetical | ReadingFlow
```

**Validation.** `output` must be an absolute path with no `.git` component. If no document remains after
resolving the source, the export fails with `EXPORT` ("there are no documents to export").

**Choosing and ordering documents** (`resolve_order`, and `resolve_reading_flow` for the Book domain)

* `ExplicitOrder`: exactly the given order; missing ones are skipped with `MissingDocument`.
* `Folder`: the folder must exist (`NOT_FOUND` otherwise; the project root always does). A saved canvas is
  optional: without one, pieces get a default grid layout and no connections. `INVALID_METADATA` propagates.
  Hidden entries (so `.mosaicplus/`) are never pieces.
  * **Nodes.** Markdown files are nodes (weight 1). Sub-folders are nodes too: they are resolved recursively
    (nesting is limited to 128 levels, then `EXPORT`) and their weight is the number of documents they contain;
    folders without documents are skipped. Files that are not Markdown → `SkippedNonMarkdown` (only when a canvas
    lists them); `.md` pieces that are not loaded → `MissingDocument`; nothing left → `EmptyCanvas`.
  * `Alphabetical`: by path. `Spatial`: reading order by `(y, x, path)` (the only ordering that looks at positions).
  * `Connections` and `ReadingFlow` use the same resolver (an arrow means "next"); `ReadingFlow` exists so the Book
    domain can ask for the order together with the per-connection report.

**The connection resolver** (`export/linearize.rs`; specification: `Blueprint/Backend/Docs/Linearization-Spec.md`).
Positions are never used: the only tie-break is the id of nodes (paths) and arrows (connection ids). The result is a
function of the graph, the weights and the ids, never of storage or creation order.

1. **Prepare.** Self-loops, edges to pieces that are not nodes and ignored pieces are dropped; several arrows between
   the same pair are one adjacency (the smallest id names it and all of them share its status). Cycles are broken:
   in each strongly connected component a DFS starts at the smallest path, follows arrows in id order, and the back
   edges are removed → `CycleBroken` (path = the component's smallest piece) and the arrow is `overridden` with
   reason `cycle_resolution`. These are the only arrows that are not respected.
2. **Routes.** The document is a family of complete source-to-sink routes covering every arrow at minimum total length:
   a minimum-cost flow with lower bounds (exact integer arithmetic, canonical optimum = lexicographically smallest
   flow by arrow id). A node can appear several times: a merge repeats what follows it, a split repeats what precedes
   it, and a balanced graph repeats nothing beyond its degrees. There is no cap on repetition and no arrow is sacrificed;
   in an optimal family no two routes are equal, so there are at most `|E|` routes and `|E|·|V|` occurrences.
3. **Order.** At each node the arriving and leaving units are paired by weight (heavy arms meet heavy arms, ties by
   id). Routes are sorted by `(−weight, node ids)`. Each weakly connected component is a block, blocks are sorted by
   `(−heaviest route weight, smallest id)`; more than one block → `DisconnectedComponents`. Folder nodes are replaced
   by their own resolved sequence afterwards, so inner resolutions are never redone.

**Warnings** (`ExportWarning`, wire `{ "kind": "...", ... }`):

| `kind` | Fields |
|---|---|
| `missing_document`, `skipped_non_markdown`, `empty_canvas`, `cycle_broken` | `path` |
| `branch` | `path`, `targets[]` (declared, not emitted: a split is normal and is covered by repetition) |
| `merge` | `path`, `sources[]` (declared, not emitted, same reason) |
| `disconnected_components` | `roots[]` (one representative piece per component) |

**Reading-order report** (`canvas_reading_order`): `ReadingOrderReport { paths, warnings, edge_resolutions }`.
`paths` are the Markdown document occurrences in reading order (folders expanded, paths may repeat).
`edge_resolutions` has one `{ connection_id, status: "respected" | "overridden", reason }` per connection of the
requested canvas, sorted by id; `reason` is `"cycle_resolution"` when the arrow was cut to break a cycle (the only
case in which an arrow is not respected) and `null` otherwise. The frontend paints overridden
arrows differently.

**Report:** `ExportReport { documents, total_bytes, warnings }` (`total_bytes` = size of the output file).

#### Markdown output

* Line endings normalized to LF; documents joined with `\n\n---\n\n`; output ends with one newline.
* `number_chapters`: every top-level `# Title` heading becomes `# Chapter N: Title`, the counter continuing
  across documents. Fenced code blocks (``` and ~~~) are respected — `#` lines inside them are never touched.
  Only level-1 headings are numbered.
* `include_toc`: a `## Table of Contents` list at the top. Each entry is the document's first heading (after
  numbering) linking to a **GitHub-style anchor** (lower-case, punctuation removed, spaces → `-`, duplicates
  `-1`, `-2`…, computed over *every* heading of the output). A document without any heading is listed by its
  file name, without a link.

#### DOCX output

Built from a real Markdown parse (`pulldown-cmark`), not text substitution:

| Markdown | Word |
|---|---|
| `#`…`######` | Styles `Heading1`…`Heading6` (no literal `#`) |
| `*em*`, `**strong**`, `~~strike~~` | italic, bold, strikethrough runs |
| `` `code` `` and fenced code | monospace (Courier New); code block lines kept verbatim |
| Bullet / numbered lists | real Word numbering (up to 6 levels; each ordered list restarts at 1) |
| `> quote` | `Quote` style with indentation |
| `---` | centered `———` paragraph |
| Task list items | ☐ / ☑ prefix |
| Raw HTML | dropped |

Each document starts on a new page. With `include_toc` a **Contents** page lists the document titles (a plain
list; no page numbers).

### 5.9 `project`

#### `Project`

An open project. `Project::open(root, git, config)`:

1. Canonicalizes `root` (`NOT_A_PROJECT` if missing or not a directory).
2. `git.open_or_init(root)`.
3. Scans the tree (`.gitignore` respected), loads every loadable file, fills the store, sets the tree.
4. Computes the initial git status and the "uncommitted" counter.
5. Starts the persistence worker, the watcher and four background tasks.

| Method | Behavior |
|---|---|
| `state()`, `root()`, `subscribe()` | Access to the store, the root, and a `broadcast::Receiver<DomainEvent>` |
| `info()` | `ProjectInfo { path, name, branch, tree, dirty }` |
| `flush()` | Writes everything pending; returns the first error since the last flush |
| `close()` | Cancels tasks, stops the watcher, **final flush**, stops the worker. Closes even if the flush reports an error (which is returned). Idempotent. |
| `reconcile()` | Forces a full comparison with the disk |
| `status()` | Recomputes git status and updates the uncommitted counter |
| `commit(message, author)` | **Flushes first** (fails with the flush error, e.g. an unresolved conflict), commits, refreshes status |
| `log`, `diff`, `file_history`, `file_at`, `blame` | Git read operations (blocking work off the async runtime) |
| `checkout_parallel(commit)` | Flushes, exports into the sibling folder `"<project name> (version <short id>)"` and returns its path; an existing folder is returned as is. The folder is never inside the project, so the watcher and scans never see it. |
| `restore(commit)` | Flushes, runs git restore, re-syncs memory (`invalidate_disk_stamps` + `reconcile`, which emits per-file `external_change` events), refreshes status |
| `push(remote)` | Pushes, schedules a status refresh |
| `pull(remote)` | Flushes, pulls; if updated re-syncs memory; merges in-memory conflicts into `PullReport.conflicts` |
| `export(options, format)` | Runs the export from memory |

#### Background tasks

| Task | Behavior |
|---|---|
| `fs_loop` | Receives watcher events; `Bulk` → `reconcile`, others → `on_fs_event` (in `spawn_blocking`); requests a status refresh |
| `reconcile_loop` | Every 30 s, a full `reconcile` — skipped while any write is in flight |
| `resync_loop` | Every 1 s, `resync_persist_queue()` |
| `status_loop` | Waits for a "something changed" signal (persist completion, fs event, push/pull), then 2 s of quiet, then refreshes git status and updates `UncommittedChanged`. A 10 s safety tick refreshes only when the cache was invalidated. |

#### `App`

Application-wide state: at most one open project, a git-backend factory, the recent-projects store, a
`ProjectConfig`.

| Method | Behavior |
|---|---|
| `current()` | The open project or `NO_PROJECT_OPEN` |
| `open(path)` | If another project is open it is flushed first; **if that flush fails the old project stays open** and the error is returned. Then it is closed, the new one opened, and added to the recents. |
| `create(path)` | The folder must not exist or be empty (`ALREADY_EXISTS` otherwise); creates it and opens it (git init on open). |
| `close(force)` | Without `force`, a failing flush keeps the project open and returns the error. With `force` it closes regardless (used at app exit). Closing twice is fine. |
| `recent()`, `new_git()` | Recents store; a fresh git backend (used by `git_clone`, which needs no project) |

#### `RecentProjects`

JSON list at `<app config dir>/recent_projects.json`: `[{ "path", "name", "last_opened_ms" }]`, most recent first,
capped at 20, de-duplicated by path. Written atomically; a missing or corrupt file is treated as an empty list.
Over IPC each entry also reports `exists` (whether the folder is still there).

### 5.10 `ipc`

The only module that depends on Tauri (besides `lib.rs`). Commands are thin: parse arguments, call the
domain, return. Highlights:

* `dto.rs` — wire types that are not plain domain types: `DirEntryDto`, `ProjectInfoDto`, `FileDto`,
  `RecentProjectDto`, `ExportOptionsDto` (+ `ExportSourceDto`). `path_arg("")`/`"."` mean the root (only used
  by `file_list`); `file_arg` rejects it.
* `events.rs` — channel-name constants, `event_name(&DomainEvent)`, and `spawn_event_bridge(app, rx)`.
  The bridge emits every event; if its receiver lags it emits `project:resync` (instead of dying) and keeps
  running; emit failures are logged, never panic. `project_open`/`project_create` start one bridge per
  project; it ends when the project is dropped.
* `mod.rs` — `COMMAND_NAMES`, `register_commands(builder)` (the single `generate_handler!` list) and
  `new_app_state(config_dir)`.

Tauri converts JavaScript argument names from camelCase to Rust snake_case (`authorName` → `author_name`);
`tests/contract.rs` verifies every command's argument names against `commands.ts`.

### 5.11 `lib.rs`

The composition root. `run()` builds the Tauri app with the dialog plugin, registers all commands and manages
the `Arc<App>` state (config dir = the app's config directory). Registered plugins: **dialog** (folder picker /
"save as") and **opener** (open a file in the external editor, reveal in the file manager); the capability file
grants `core:default`, `dialog:default`, `opener:default`, `opener:allow-reveal-item-in-dir` and
`opener:allow-open-path` (scope `**`). **Graceful shutdown:** on `ExitRequested` the
exit is prevented once, the open project is closed with `close(true)` (final flush) under a **5 s timeout**,
errors/timeouts are logged to stderr, then `app.exit(0)` is called and allowed through (no exit loop).

---

## 6. IPC reference

The backend registers **36 commands** (`COMMAND_NAMES` in `ipc/mod.rs`). All are invoked through `invokeBackend(command, args)` (a thin wrapper over Tauri's `invoke`). Argument
names below are the JavaScript names; **rejections are `MosaicErrorPayload`** objects (`{ code, message, details }`)
which the bridge converts to `MosaicBackendError`. Every command except `project_open`, `project_create`, `project_close` (a no-op
without a project), `project_recent_*` and `git_clone` fails with `NO_PROJECT_OPEN` when no project is open.

### 6.1 Project

| Command | Arguments | Returns | Notes |
|---|---|---|---|
| `project_open` | `path` | `ProjectInfo` | Flushes and closes the current project first. `NOT_A_PROJECT` if the path is not a directory. Initializes Git if needed. Starts event forwarding. |
| `project_create` | `path` | `ProjectInfo` | Folder must be missing or empty, else `ALREADY_EXISTS`. |
| `project_close` | `force?` | `void` | Flushes; if the flush fails the project stays open and the error is returned. With `force: true` it closes regardless (unsaved/conflicted changes are lost). |
| `project_flush` | — | `void` | Writes everything pending; first error since the last flush (e.g. `CONFLICT`). |
| `project_dirty_summary` | — | `DirtySummary` | `{ pending_writes, in_flight }` |
| `project_tree` | — | `DirEntryDto[]` | Whole tree, from memory. |
| `project_reconcile` | — | `ReconcileReport` | Forces a full disk comparison (normally automatic). |
| `project_recent_list` | — | `RecentProject[]` | Works without a project. |
| `project_recent_remove` | `path` | `void` | Works without a project. |

`ProjectInfo` = `{ path, name, branch: string \| null, tree: DirEntryDto[], dirty: DirtySummary }`.

### 6.2 Files and directories

| Command | Arguments | Returns | Errors / notes |
|---|---|---|---|
| `file_read` | `path` | `string` | `NOT_FOUND` if not loaded. Binary/too-large files return `""`. |
| `file_snapshot` | `path` | `FileDto` | Content plus `{ on_disk_hash, dirty, conflicted, read_only }`. |
| `file_write` | `path`, `content` | `void` | Memory first; saved in the background. `NOT_FOUND`, `UNSUPPORTED` (read-only / not loaded). Call it on every edit — the backend coalesces. |
| `file_create` | `path` | `void` | `ALREADY_EXISTS`, `NOT_FOUND` (missing parent). |
| `file_rename` | `from`, `to` | `void` | Files or folders; a renamed folder takes its canvases with it. `NOT_FOUND`, `ALREADY_EXISTS`, `INVALID_PATH` (also for anything inside `.mosaicplus/`). |
| `file_delete` | `path` | `void` | Recursive; disk side goes to the OS trash; canvases of deleted folders are deleted too. `INVALID_PATH` inside `.mosaicplus/`. |
| `file_list` | `dir` | `DirEntryDto[]` | Direct children; `""` or `"."` is the root. `.mosaicplus/` is never listed. |
| `dir_create` | `path` | `void` | `ALREADY_EXISTS`, `NOT_FOUND`, `INVALID_PATH` inside `.mosaicplus/`. |
| `file_resolve_conflict` | `path`, `resolution` (`"keep_mine"` \| `"take_theirs"`) | `void` | No-op if the file is not conflicted. |

### 6.3 Canvas

`folder` is a project-relative folder; **`""` is the project root**, which has a canvas like any other folder.

| Command | Arguments | Returns | Errors / notes |
|---|---|---|---|
| `canvas_load` | `folder` | `CanvasMeta` | `NOT_FOUND` (no canvas saved yet), `INVALID_METADATA`. Tolerates dangling pieces. |
| `canvas_reading_order` | `folder` | `ReadingOrderReport` | Reading flow of the folder's graph, from memory; works without a saved canvas ([§5.8](#58-export)). `NOT_FOUND` if the folder does not exist. |
| `canvas_save` | `folder`, `meta` | `void` | Validates; rejects dangling pieces and invalid values with `INVALID_METADATA`; `INVALID_PATH` for hidden folders. Never touches Git. |
| `canvas_create` | `folder` | `CanvasMeta` | Creates the folder if needed; `ALREADY_EXISTS` if a canvas is already there. |

### 6.4 Git

| Command | Arguments | Returns | Notes |
|---|---|---|---|
| `git_status` | — | `GitStatus` | Also updates the uncommitted counter. Includes `upstream`, `ahead`, `behind`. |
| `git_commit` | `message`, `authorName`, `authorEmail` | `CommitInfo` | Flushes first. `GIT` error for empty message / nothing to commit; `CONFLICT` if a file is in conflict. |
| `git_log` | `limit`, `offset` | `CommitInfo[]` | Each commit carries `parents`. |
| `git_file_at` | `commit`, `path` | `string` | Content of a file at a commit, read-only, no checkout. `NOT_FOUND` / `UNSUPPORTED` (binary). |
| `git_diff` | `from`, `to` (commit ids) | `DiffResult` | Canvas files carry a semantic `canvas` diff. |
| `git_file_history` | `path` | `CommitInfo[]` | |
| `git_blame` | `path`, `start?`, `end?` | `BlameLine[]` | Both bounds or neither. |
| `git_checkout_parallel` | `commit` | `string` | Absolute path of the exported sibling folder. |
| `git_restore` | `commit` | `void` | Safety snapshot first; HEAD does not move. |
| `git_clone` | `url`, `dest` | `void` | No open project needed. |
| `git_push` | `remote` | `PushReport` | |
| `git_pull` | `remote` | `PullReport` | `conflicts` non-empty ⇒ the merge was aborted. |

### 6.5 Export

| Command | Arguments | Returns |
|---|---|---|
| `export_markdown` | `opts: ExportOptions` | `ExportReport` |
| `export_docx` | `opts: ExportOptions` | `ExportReport` |

```ts
ExportOptions = {
  source: { type: "folder"; folder: string } | { type: "explicit_order"; paths: string[] };
  ordering?: "connections" | "spatial" | "alphabetical" | "reading_flow";  // default "connections"
  include_toc?: boolean;       // default false
  number_chapters?: boolean;   // default false
  output: string;              // absolute path on the machine running the app
}
```

### 6.6 Events

Subscribe with `listenBackendEvents({...})` (one cleanup function). Payloads are the serialized `DomainEvent`
(including its `type` field).

| Channel | Payload | Meaning |
|---|---|---|
| `file:saved` | `{ type: "file_saved", path }` | A write reached the disk |
| `file:save-failed` | `{ type: "save_failed", path \| null, kind, message }` | `kind`: `write_failed`, `drift_detected`, `operation_failed`, `cancelled` |
| `file:external-change` | `{ type: "external_change", path, kind }` | `Modified`/`Created`/`Removed`; memory already updated, refresh the editor |
| `file:conflict` | `{ type: "conflict", path, kind }` | Unsaved edits collide with the disk — ask the author, then `file_resolve_conflict` |
| `project:dirty-changed` | `{ type: "dirty_changed", count }` | Files with unsaved changes |
| `project:uncommitted-changed` | `{ type: "uncommitted_changed", count }` | Changes not yet committed to Git |
| `project:tree-changed` | `{ type: "tree_changed" }` | Reload `project_tree` |
| `project:resync` | `null` | The event queue overflowed: reload tree, dirty summary and open files |

### 6.7 Error codes

`IO`, `INVALID_PATH`, `INVALID_METADATA`, `NOT_FOUND`, `ALREADY_EXISTS`, `UNSUPPORTED`, `GIT`, `CONFLICT`,
`NOT_A_PROJECT`, `NO_PROJECT_OPEN`, `AUTH_REQUIRED`, `EXPORT`, `INTERNAL`. `details` shapes are listed in
[§5.1](#51-error). Rust and `types.ts` must declare exactly the same set (checked by the contract tests).

### 6.8 Wire types (summary)

Defined in `src/backend/types.ts`; the Rust side serializes to exactly these shapes.

| TypeScript | Fields |
|---|---|
| `DirEntryDto` | `path`, `kind: "File"\|"Dir"`, `size`, `modified_ms` |
| `DirtySummary` | `pending_writes`, `in_flight` |
| `CanvasMeta` | `folder`, `schema_version`, `pieces: Record<path, PieceLayout>`, `connections`, `view_state` |
| `PieceLayout` / `ViewState` | `x,y,w,h,collapsed` / `pan_x,pan_y,zoom` |
| `Connection` | `id`, `from`, `to`, `label` |
| `CommitInfo` | `id`, `short_id`, `message`, `author{name,email}`, `timestamp` (s), `parents[]` |
| `GitStatus` | `branch`, `upstream`, `ahead`, `behind`, `modified[]`, `added[]`, `deleted[]`, `untracked[]` |
| `DiffResult` / `FileDiff` | `files[]` / `path`, `textual`, `canvas \| null` |
| `CanvasDiff` | `added_pieces`, `removed_pieces`, `moved[{path,from,to}]`, `connections_added`, `connections_removed` |
| `BlameLine` | `line_number`, `commit`, `author`, `timestamp`, `content` |
| `PushReport` / `PullReport` | `updated, commits_pushed` / `updated, commits_pulled, conflicts[]` |
| `ExportReport` | `documents`, `total_bytes`, `warnings[]` |
| `ReadingOrderReport` | `paths[]`, `warnings[]`, `edge_resolutions[]` |
| `EdgeResolution` | `connection_id`, `status: "respected"\|"overridden"`, `reason: string \| null` |
| `ReconcileReport` | `scanned`, `drift_resolved`, `conflicts` |
| `FileDto` | `path`, `content`, `on_disk_hash`, `dirty`, `conflicted`, `read_only` |
| `RecentProject` | `path`, `name`, `last_opened_ms`, `exists` |

---

## 7. Key flows

### 7.1 Editing a file

```text
file_write(path, text)
  └─ store.write_file: hash → update memory → Clean→Dirty → dirty_changed(count)
       └─ try_send(Write{snapshot, hash, expected_disk_hash})   (in_flight = true)
            └─ worker coalesces; after 500 ms quiet (or 3 s max) →
                 ensure_within_root → drift check → write_atomic (≤ 2 retries)
                   └─ on_saved → store.on_persist_completed
                        └─ latest hash? Clean + dirty_changed(count-1), file_saved
                           └─ status_loop: 2 s quiet → git status → uncommitted_changed
```

Typing 100 characters in a second produces 100 `file_write` calls, **one** disk write, and one pair of
`dirty_changed` events.

### 7.2 External edit while the author has unsaved work

1. The watcher reports `Modified` (or the write's drift check fires first for a queued write).
2. `decide` sees: Dirty + disk hash ≠ memory ≠ last known → `ConflictModified`.
3. The entry becomes Conflicted, `conflict` is emitted **once**, memory is untouched, nothing is enqueued.
4. The author picks: `keep_mine` (overwrite the disk with the buffer) or `take_theirs` (reload from disk).

Had the file been Clean, the change would simply have been reloaded with `external_change: Modified`.

### 7.3 Renaming a folder that has canvases

`file_rename("chapters", "story")` → memory: files, tree and the cached canvases (paths rewritten) move, and so
does the canvas mirror (`.mosaicplus/canvases/chapters/**` → `.mosaicplus/canvases/story/**`) → queue:
`Rename(chapters→story)`, then `Rename(.mosaicplus/canvases/chapters → .mosaicplus/canvases/story)`; pending writes
under the old names are flushed *before* the renames by the worker; dirty entries are re-queued under their new
names. Canvases keep loading because they store piece paths relative to their folder. Deleting a folder is
symmetrical: `Delete(chapters)` then `Delete(.mosaicplus/canvases/chapters)` (both to the OS trash).

### 7.4 Commit

`git_commit` → `flush()` (disk now equals memory; an unresolved conflict aborts here with `CONFLICT`) →
`git.commit` on a blocking thread → refresh status → `uncommitted_changed`.

### 7.5 Restore a version

`git_restore(commit)` → flush → snapshot ref `refs/mosaic/pre-restore/<ts>` → force working tree to the
commit → `invalidate_disk_stamps` + `reconcile` (every changed file is reloaded or dropped, new files added;
the frontend receives `external_change`/`tree_changed`) → status refresh. HEAD is unchanged; the author
commits the restored state if desired.

### 7.6 Pull

`git_pull` → flush → refuse if uncommitted changes → fetch → fast-forward / merge (aborted on conflict) →
if updated, re-sync memory → merge conflicted paths into the report → refresh status.

### 7.7 Closing

`project_close` / switching project: flush (abort and keep open on failure) → cancel tasks → stop watcher →
final flush → stop worker. At application exit the same sequence runs with `force` under a 5 s timeout.

---

## 8. On-disk formats

### 8.1 Project layout — everything the app writes lives in `.mosaicplus/`

```text
<project>/
├── .git/                                       # real Git repository
├── .mosaicplus/                                # app data (hidden from the author's tree; commit it)
│   ├── book.json                               # Book settings (written by the frontend)
│   └── canvases/
│       ├── .canvas.json                        # canvas of the project root
│       └── <folder>/
│           ├── .canvas.json                    # canvas of <folder>
│           └── <sub-folder>/.canvas.json       # …the tree mirrors the project's folders
├── <folder>/…                                  # the author's files, nothing else
└── intro.md
```

* `.mosaicplus/` is meant to be **committed**: canvases are versioned together with the text, and a clone opens
  with every canvas in place.
* Renaming or deleting a folder renames or deletes its mirror in the same operation ([§7.3](#73-renaming-a-folder-that-has-canvases)).
* There is no compatibility with the former layout (`<folder>/<folder>.json` and a root `book.json`): those files
  are ordinary, ignored files now.

### 8.2 Canvas file — `.mosaicplus/canvases/<folder>/.canvas.json`

Sorted keys, 2-space indentation, LF, trailing newline; numbers are written as floating point; piece and
connection paths are relative to the canvas folder (for the root canvas, root-relative).

```json
{
  "connections": [
    { "from": "john.md", "id": 1, "label": "sister", "to": "anna.md" }
  ],
  "pieces": {
    "anna.md": { "collapsed": true, "h": 240.0, "w": 320.0, "x": 400.0, "y": 10.5 },
    "john.md": { "collapsed": false, "h": 240.0, "w": 320.0, "x": 0.0, "y": 0.0 }
  },
  "schemaVersion": 1,
  "viewState": { "panX": 0.0, "panY": 0.0, "zoom": 1.0 }
}
```

Note: the **file** uses camelCase keys (`schemaVersion`, `viewState`, `panX`); the **wire** format used over IPC
uses snake_case (`schema_version`, `view_state`, `pan_x`).

### 8.3 Book settings — `.mosaicplus/book.json`

Written by the frontend through `file_write` (debounced); the backend only stores it. Current shape:
`{ "version": 2, "sourceFolder": "chapters" | "" | null, "includeToc": true, "numberChapters": true }`, where
`sourceFolder` is the canvas whose graph defines the manuscript (`""` is the project root, `null` is none).

### 8.4 Temporary files

Atomic writes create `.mosaic-tmp-*` files next to the target. They are ignored by the watcher, by scans and by
Git (the rule is added to `.git/info/exclude`, never to `.gitignore`).

### 8.5 Git refs created by the backend

| Ref | Purpose |
|---|---|
| `refs/mosaic/pre-restore/<unix-ts>[-n]` | Safety snapshot taken before each restore |

### 8.6 Recent projects — `<app config dir>/recent_projects.json`

```json
[ { "path": "/home/ana/My Book", "name": "My Book", "last_opened_ms": 1730000000000 } ]
```

---

## 9. Configuration and tunables

`ProjectConfig` (defaults) and constants:

| Setting | Default | Where | Meaning |
|---|---|---|---|
| `persist.debounce` | 500 ms | `PersistOptions` | Quiet time before a pending write is flushed |
| `persist.max_wait` | 3 s | `PersistOptions` | Maximum a write can be postponed by continuous edits |
| `persist.max_retries` | 2 | `PersistOptions` | Retries for a failed write (50 ms backoff) |
| `persist.verify_on_write` | true | `PersistOptions` | Drift check before overwriting |
| `reconcile_interval` | 30 s | `ProjectConfig` | Periodic full reconcile (skipped while writes are in flight) |
| `resync_interval` | 1 s | `ProjectConfig` | Retry of deferred/needs-enqueue commands |
| `status_debounce` | 2 s | `ProjectConfig` | Quiet time before git status is recomputed |
| status safety tick | 10 s | `tasks.rs` | Refresh when the cache was invalidated |
| failed-write retry delay | 5 s | `store/state.rs` | Before a `write_failed` entry is re-queued |
| `MAX_LOAD_BYTES` | 5 MiB | `store/state.rs` | Larger files load read-only |
| queue capacity | 1024 | `project/mod.rs` | Persistence, event and watcher channels |
| watcher debounce / bulk threshold | 400 ms / 64 events | `fs/watch.rs` | |
| recent projects cap | 20 | `project/recent.rs` | |
| shutdown timeout | 5 s | `lib.rs` | |

Tests use much shorter intervals through `ProjectConfig`.

---

## 10. Concurrency model

* **Runtime:** Tokio. Every disk and Git operation runs in `spawn_blocking`; commands never block the async
  runtime. Store methods called directly from commands are in-memory only.
* **Persistence worker:** a single task per project; the only writer to disk for document content.
* **Locking rules** (to rule out deadlocks):
  * No `DashMap` guard is held across an `.await` or while sending on a channel; events are collected and
    emitted after guards drop.
  * The tree lock and file-entry guards are not held at the same time.
  * The `deferred` queue lock is never held while sending on the persistence channel.
  * Channel sends from synchronous code are always `try_send`.
* **Ordering:** commands are enqueued in the order the store accepts them; the worker is a single consumer, so
  disk order equals issue order. Back-pressure falls back to the ordered `deferred` queue.
* **Foreign threads:** the notify callback uses `try_send` only.
* **Events:** `tokio::sync::broadcast`; a slow consumer lags (and is told to resync) rather than blocking
  producers.

---

## 11. Testing and quality gates

| Suite | What it proves |
|---|---|
| Unit tests (166) | `error` shapes · `paths` rejection/normalization/serde and the `.mosaicplus/` layout mapping · `fs` atomic writes, permissions, hashing, classification, scan, symlink defense, real watcher · `canvas` round-trip (including the root canvas), determinism, version check, validation, diff · `persist` coalescing, debounce/max-wait, flush, drift, retries, ordering, shutdown/cancel, symlink refusal · `store` state machine, counters, rename/delete recursion, back-pressure ordering, conflicts, reconcile, canvas rules, the hidden and protected app folder, root canvas, canvas mirror on rename/delete · `git` against temp repos and a local bare remote (diverged merge, aborted conflicts, restore snapshot, parallel checkout, auth redaction/provider) · `export` ordering, reading flow (chains, merges, cycles, components, edge resolutions), numbering, TOC anchors, DOCX validity · `project` integration with real worker/watcher/git, JSON files only inside `.mosaicplus/` on disk, canvases surviving a reopen, folder rename/delete moving or removing canvases on disk, export of the project root |
| `tests/architecture.rs` (4) | Dependency graph, `tauri` only in `ipc`, `std::fs` only in `fs` (+2 exceptions), no panicking shortcuts or `unsafe` in production code |
| `tests/contract.rs` (9) | JSON keys of every wire type vs `src/backend/types.ts`; enum values vs TS unions; error codes (exact set); event tags; every command in `commands.ts` exists, is registered, and has the same argument names; `src/lib/paths.ts` and `paths::layout` agree on the `.mosaicplus/` layout. The tests read the real frontend files — there are no copies to keep in sync |
| `tests/e2e.rs` (1) | create → canvas → edit → flush → commit → export (arrow order, MD + DOCX) → external edit → canvas folder rename (mirror moves) → restore → close with unsaved edit → reopen |

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --lib -- -D warnings -W clippy::unwrap_used -W clippy::expect_used \
                      -W clippy::panic -W clippy::indexing_slicing
cargo test --lib --test architecture --test contract --test e2e      # with Tauri
cargo test --no-default-features --lib                               # domain only, no WebKit
```

**Definition of done** for a backend change: the gates above pass on Linux; no platform-specific code path exists
without a `#[cfg]` and a test; and the end-to-end journey still passes — create a project → create folders and
canvases (root included) → create and edit pieces → autosave reaches the disk → commit → edit externally while
clean (event) and while dirty (conflict, resolved both ways) → commit → restore an older version → export Markdown
and DOCX → close with pending writes flushed.

Not covered by automated tests: launching a real window and a real IPC round-trip, Windows/macOS behavior, and
remote Git over HTTPS/SSH.

---

## 12. Extending the backend

### Add a command

1. Implement the domain behavior in `store`/`project` (with tests).
2. Add a `#[tauri::command] pub async fn …` in the matching file under `ipc/commands/` (with a doc comment).
3. Add it to `COMMAND_NAMES` and to the `generate_handler!` list in `ipc/mod.rs`.
4. Add the wrapper to `src/backend/commands.ts` (and any new type to `types.ts`). `tests/contract.rs` reads those
   files directly and fails if the command names or argument names do not match.

### Add an event

Add a `DomainEvent` variant (with `#[serde(tag = "type", rename_all = "snake_case")]` semantics), map it in
`ipc/events.rs::event_name`, add the channel to `BackendEventMap` and its interface to `types.ts`, and extend
`listenBackendEvents`.

### Add a canvas schema version

Today only version 1 is read and there is no migration code. To introduce version 2: bump
`CURRENT_SCHEMA_VERSION`, extend the on-disk struct in `canvas/schema.rs`, and — if existing projects must keep
opening — add a small migration step in `CanvasMeta::from_json` that upgrades older files before validation (the file
is rewritten with the new version at the next save), with a test for each supported old version.

### Change where the app keeps its files

Only `paths/layout.rs` knows the layout. Change it there, update `src/lib/paths.ts` (the contract test compares the
two), and decide what happens to files in the old layout (today: they are ignored).

### Provide Git credentials

Implement `CredentialsProvider` (for example backed by the OS keychain) and build the backend with
`Git2Backend::with_credentials(Arc::new(provider))` in `ipc::new_app_state`. Push, pull and clone will then use it
whenever the caller passes `GitAuth::None`.

### Replace Git

Implement `GitBackend` and return it from the factory passed to `App::new`. Nothing else depends on `git2`.

### Add an export format

Add a renderer next to `markdown.rs`/`docx.rs`, a variant in `ExportFormat`, and a command; ordering, warnings and
atomic output are shared.

---

## 13. Frontend usage examples

```ts
import { backend, listenBackendEvents, MosaicBackendError } from "./backend";

// Open a project and subscribe to its events
const info = await backend.project.open("/home/ana/My Book");
const stop = await listenBackendEvents({
  "project:dirty-changed": (e) => setUnsaved(e.count),
  "project:uncommitted-changed": (e) => setUncommitted(e.count),
  "project:tree-changed": async () => setTree(await backend.project.tree()),
  "file:external-change": async (e) => { if (e.path === current) setText(await backend.files.read(e.path)); },
  "file:conflict": (e) => openConflictDialog(e.path, e.kind),
  "file:save-failed": (e) => toast(`Could not save ${e.path ?? ""}: ${e.message}`),
  "project:resync": async () => reloadEverything(),
});

// Editing: call on every change; the backend debounces and coalesces
await backend.files.write("chapters/one.md", text);

// Resolving a conflict
await backend.files.resolveConflict("chapters/one.md", "keep_mine"); // or "take_theirs"

// Canvas
const meta = await backend.canvas.load("chapters");
meta.pieces["chapters/one.md"].x = 120;
await backend.canvas.save("chapters", meta);

// The project root has a canvas too: folder ""
const rootCanvas = await backend.canvas.load("").catch(() => null); // NOT_FOUND until it is first saved

// Reading order of a canvas (what the Book domain shows), with per-arrow status
const flow = await backend.canvas.readingOrder("chapters");
flow.edge_resolutions.filter((r) => r.status === "overridden");

// Commit (flushes first)
await backend.git.commit("First draft", { name: "Ana", email: "ana@example.com" });

// Export in connection order with TOC and chapter numbers
const report = await backend.export.docx({
  source: { type: "folder", folder: "chapters" },
  include_toc: true,
  number_chapters: true,
  output: "/home/ana/Documents/book.docx",
});
report.warnings.forEach((w) => console.warn(w.kind, w.path));

// Error handling by code
try {
  await backend.git.commit("x", author);
} catch (e) {
  if (e instanceof MosaicBackendError && e.code === "CONFLICT") promptToResolve(e.details?.path);
  else throw e;
}

stop(); // remove listeners
```

---

## 14. Limitations and known gaps

* **Remote Git credentials:** `ipc::new_app_state` builds `Git2Backend::new()` without a provider (no
  keychain). Push/pull/clone work for local/file remotes and for whatever the system's default credentials
  allow; HTTPS tokens and SSH keys need a `CredentialsProvider` ([§12](#12-extending-the-backend)).
* **Renaming a piece** does not rewrite canvases that reference it; the frontend must save the canvas with the new
  path (saving rejects dangling pieces, so stale keys must be replaced).
* **Canvas diff** ignores size, collapsed state and viewport.
* **`file_history`** does not follow renames.
* **DOCX:** the table of contents is a plain list (no page numbers or Word field); raw HTML in Markdown is dropped.
* **Memory model:** only `.md` files and the app files in `.mosaicplus/` (book settings, canvases) are editable
  through the store; other files are visible in the tree but cannot be read or written through the IPC file commands.
* **`behind`** only changes on pull (there is no fetch-only command).
* **Hidden folders have no canvas** (a folder whose name starts with `.` is not part of the structure).
* **No backward compatibility** with the former file layout or with canvas schema v0 while the application is in its
  test phase.
* **Reading flow may repeat pieces:** junction pieces are repeated as context for lighter branches, and a heavier
  chain can override an arrow (reported in `edge_resolutions`).
* **Large/binary files** (> 5 MiB, non-UTF-8, binary) are read-only.
* **One project at a time** per application instance.
* **Platforms:** developed and tested on Linux; the path handling and watcher code are written to be portable but
  Windows/macOS were not exercised. The OS trash must be available for `file_delete` to succeed.
* **Logging:** the backend emits `tracing` events but installs no subscriber; add one in your binary to see them.
* **Doctests** require `rustdoc` (none exist today).

### Troubleshooting

| Symptom | Likely cause |
|---|---|
| A file keeps showing as conflicted | Another program keeps rewriting it; resolve with `take_theirs`, or close the other program |
| `save_failed` with `write_failed` repeatedly | Disk full, read-only folder, or permissions; the entry stays Dirty and is retried every ≥ 5 s |
| `CONFLICT` from `git_commit` / `project_flush` | A file is in conflict; resolve it first |
| `git_pull` reports `conflicts` and nothing changed | The merge was aborted on purpose; commit/merge manually or resolve upstream |
| `file_delete` fails with `IO` | The OS trash is unavailable; the file was **not** deleted |
| New file on disk does not appear | Ignored by `.gitignore`, name invalid for `ProjectPath`, or inside `.git`; run `project_reconcile` |
| Frontend state looks stale after heavy activity | `project:resync` was emitted; reload tree, counters and open files |
# Frontend ⇄ backend bridge

`src/backend/` is the TypeScript API the React frontend uses to call the Rust/Tauri backend. It mirrors the command
names, argument names, DTOs, error format and event names defined under `src/modules/ipc` in the Rust crate. It is the
**source of truth for the wire format**: the Rust types are written to match it and `src-tauri/tests/contract.rs`
reads these files directly and fails when they drift.

```text
src/backend/
├── commands.ts   # projectApi, fileApi, canvasApi, gitApi, exportApi and the `backend` namespace
├── events.ts     # onBackendEvent, listenBackendEvents
├── types.ts      # DTOs, error codes, event map
├── errors.ts     # MosaicBackendError, normalizeBackendError
├── invoke.ts     # invokeBackend (thin wrapper over Tauri's invoke)
└── index.ts
```

Components do not import it directly: stores and hooks do (see the layer rules in `Front-Doc.md`).

## Usage

```ts
import { backend } from "@/backend";

const project = await backend.project.open("/home/user/books/my-book");
const files = await backend.files.list();
const content = await backend.files.read("chapters/opening.md");

await backend.files.write("chapters/opening.md", `${content}\n`);
await backend.project.flush();

const status = await backend.git.status();
```

The namespaces are `backend.project`, `backend.files`, `backend.canvas`, `backend.git` and `backend.export`; the same
objects are exported individually as `projectApi`, `fileApi`, `canvasApi`, `gitApi` and `exportApi`.

### Canvases, including the project root

Every folder can have a canvas, and so can the **project root**, whose folder name is the empty string:

```ts
const meta = await backend.canvas.load("");          // root canvas; NOT_FOUND until it is first saved
await backend.canvas.save("", { ...meta, pieces });  // pieces are the root's direct children
const flow = await backend.canvas.readingOrder("");  // ReadingOrderReport for the Book domain
```

`readingOrder(folder)` returns `{ paths, warnings, edge_resolutions }`: the generated reading order, graph warnings
(`branch`, `merge`, `disconnected_components`, `cycle_broken`, …) and, per connection, whether its ordering was
`respected` or `overridden` (with a `reason`). It works even when the folder has no saved canvas.

### Where the app's own files live

The backend keeps canvases in `.mosaicplus/canvases/…` and the frontend keeps the Book settings in
`.mosaicplus/book.json`. The constants and helpers are in `src/lib/paths.ts`: `APP_DIR`, `BOOK_FILE`,
`canvasFilePath(folder)`, `isAppPath(path)`, `canvasFolders(tree)`. The backend never lists `.mosaicplus/` in
`project_tree` / `file_list` and rejects renaming, deleting or creating folders inside it.

## Backend events

Use `listenBackendEvents` in a React effect. It resolves after all requested listeners are installed and returns a
cleanup function. In this application the only subscriber is `app/EventsBridge.tsx`.

```tsx
import { useEffect } from "react";
import { listenBackendEvents } from "@/backend";

export function ProjectEventBridge() {
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    let cancelled = false;

    void listenBackendEvents({
      "file:saved": ({ path }) => console.info("Saved:", path),
      "file:save-failed": ({ path, kind, message }) => console.warn("Save failed:", path, kind, message),
      "file:external-change": ({ path, kind }) => console.info("External change:", path, kind),
      "file:conflict": ({ path, kind }) => console.warn("File conflict:", path, kind),
      "project:dirty-changed": ({ count }) => console.info("Pending writes:", count),
      "project:uncommitted-changed": ({ count }) => console.info("Uncommitted files:", count),
      "project:tree-changed": () => console.info("Project tree changed"),
      "project:resync": () => console.info("Event queue overflowed: reload everything"),
    }).then((stop) => {
      if (cancelled) stop();
      else cleanup = stop;
    });

    return () => {
      cancelled = true;
      cleanup?.();
    };
  }, []);

  return null;
}
```

Individual listeners are also available through `onBackendEvent(name, handler)`, which resolves to an `unlisten`
function. Note that events can also concern app files: a change of `.mosaicplus/book.json` or of a canvas file arrives
as `file:external-change` with that path, which is how external edits (for example a `git pull`) reach the stores.

## Errors

Every command rejects with an `Error`. Errors serialized by Rust are converted to `MosaicBackendError`, preserving
`code` and `details`. The codes are `IO`, `INVALID_PATH`, `INVALID_METADATA`, `NOT_FOUND`, `ALREADY_EXISTS`,
`UNSUPPORTED`, `GIT`, `CONFLICT`, `NOT_A_PROJECT`, `NO_PROJECT_OPEN`, `AUTH_REQUIRED`, `EXPORT` and `INTERNAL`.

```ts
import { MosaicBackendError, backend } from "@/backend";

try {
  await backend.files.read("missing.md");
} catch (error) {
  if (error instanceof MosaicBackendError) {
    console.error(error.code, error.message, error.details);
  } else {
    console.error(error);
  }
}
```

## Contract notes

- Tauri command arguments are passed using JavaScript camelCase where the Rust command parameter is snake_case, for
  example `authorName`, `authorEmail` and `dest`.
- `ExportOptions` fields remain snake_case because they are fields inside the Rust-deserialized `opts` object. Its
  `ordering` is `"connections"` (default), `"spatial"`, `"alphabetical"` or `"reading_flow"`; a folder source may be
  the project root (`""`).
- Project-relative paths are strings validated by the backend. `""` means the project root wherever a *folder* is
  expected (`files.list`, every `canvas.*` call, an export folder) and is invalid elsewhere.
- `git_clone`, `git_push` and `git_pull` currently use `GitAuth::None` in the Rust IPC implementation; the bridge
  does not expose credentials the commands do not accept.
- Event payloads use the serialized `DomainEvent` discriminator (`type`) and the channel names from `ipc/events.rs`.
- `modified_ms` is a Unix timestamp in milliseconds. Git commit timestamps are Unix seconds.
- To add or change a command: edit `commands.ts` and `types.ts`, then the Rust side; `contract.rs` checks command
  names, argument names, JSON keys, enum values, error codes, event tags and the `.mosaicplus/` layout constants.
