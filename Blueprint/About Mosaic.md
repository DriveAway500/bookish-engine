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