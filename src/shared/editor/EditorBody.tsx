import { useEffect, useLayoutEffect, useRef } from "react";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";
import { useEditorStore } from "@/state";
import { FOCUS_EDITOR_EVENT } from "@/hooks";

const theme = EditorView.theme({
  "&": { height: "100%", color: "var(--fg)", backgroundColor: "transparent", fontSize: "17px" },
  ".cm-content": { padding: "4px 28px 96px", lineHeight: "1.85", caretColor: "var(--accent)" },
  ".cm-line": { padding: "0" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--accent)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { backgroundColor: "color-mix(in srgb, var(--accent) 22%, transparent) !important" },
  ".cm-scroller": { overflow: "auto" },
});

const highlight = HighlightStyle.define([
  { tag: t.heading1, fontSize: "1.55em", fontWeight: "500", lineHeight: "1.5" },
  { tag: t.heading2, fontSize: "1.3em", fontWeight: "500" },
  { tag: [t.heading3, t.heading4], fontWeight: "600" },
  { tag: t.quote, fontStyle: "italic", color: "var(--muted)" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.strong, fontWeight: "700" },
  { tag: t.monospace, fontFamily: "var(--font-mono, ui-monospace, monospace)", fontSize: "0.9em" },
  { tag: t.link, color: "var(--accent)" },
]);

const roCompartment = new Compartment();
const roExt = (ro: boolean) => [EditorState.readOnly.of(ro), EditorView.editable.of(!ro)];

/**
 * One EditorView for the whole panel; per-tab EditorState (undo history, selection) is cached and swapped on tab change.
 * The store buffer is the source of truth: user input flows in via setBuffer, external reloads flow back via dispatch.
 */
export function EditorBody({ tabId, readOnly, visible = true }: { tabId: string; readOnly: boolean; visible?: boolean }) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const states = useRef(new Map<string, EditorState>());
  const current = useRef<string | null>(null);
  const silent = useRef(false);
  const buffer = useEditorStore((s) => s.buffers[tabId]) ?? "";

  const makeState = (doc: string) =>
    EditorState.create({
      doc,
      extensions: [
        history(), keymap.of([...defaultKeymap, ...historyKeymap]), markdown(), EditorView.lineWrapping,
        theme, syntaxHighlighting(highlight), roCompartment.of(roExt(readOnly)),
        EditorView.updateListener.of((u) => {
          if (u.docChanged && !silent.current && current.current) useEditorStore.getState().setBuffer(current.current, u.state.doc.toString());
        }),
      ],
    });

  // Mount the view before paint so the visible editor starts with the selected document.
  useLayoutEffect(() => {
    const v = new EditorView({ state: makeState(buffer), parent: host.current! });
    view.current = v;
    current.current = tabId;
    if (
      !readOnly
      && useEditorStore.getState().activeTabId === tabId
      && host.current?.getClientRects().length
    ) v.focus();
    return () => { v.destroy(); view.current = null; };
  }, []);

  // Keep the tab heading and CodeMirror document in sync within the same paint. A passive effect
  // leaves a window where typing can still be written to the previously active tab.
  useLayoutEffect(() => {
    const v = view.current;
    if (!v) return;
    const changedTab = current.current !== tabId;
    if (changedTab) {
      const previous = current.current;
      if (previous) {
        if (useEditorStore.getState().tabs.some((tab) => tab.id === previous)) {
          states.current.set(previous, v.state);
        } else {
          states.current.delete(previous);
        }
      }
      const next = states.current.get(tabId) ?? makeState(useEditorStore.getState().buffers[tabId] ?? "");
      states.current.delete(tabId);
      silent.current = true;
      v.setState(next);
      silent.current = false;
      current.current = tabId;
    }
    v.dispatch({ effects: roCompartment.reconfigure(roExt(readOnly)) });
    if (
      changedTab
      && !readOnly
      && useEditorStore.getState().activeTabId === tabId
      && host.current?.getClientRects().length
    ) v.focus();
  }, [tabId, readOnly]);

  useLayoutEffect(() => {
    if (visible) view.current?.requestMeasure();
  }, [visible]);

  // Cached EditorStates must not outlive their tabs. Reopening a closed path should not revive
  // its old undo history or cursor state.
  useEffect(() => useEditorStore.subscribe((state) => {
    const openIds = new Set(state.tabs.map((tab) => tab.id));
    for (const id of states.current.keys()) {
      if (!openIds.has(id)) states.current.delete(id);
    }
  }), []);

  // external buffer changes (reload from disk, conflict resolution)
  useEffect(() => {
    const v = view.current;
    if (!v || current.current !== tabId) return;
    if (v.state.doc.length === buffer.length && v.state.doc.toString() === buffer) return;
    silent.current = true;
    v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: buffer } });
    silent.current = false;
  }, [buffer, tabId]);

  // Rule 1: opening a file focuses CodeMirror
  useEffect(() => {
    const focus = (event: Event) => {
      if (
        !readOnly
        && event instanceof CustomEvent
        && event.detail === tabId
        && useEditorStore.getState().activeTabId === tabId
      ) view.current?.focus();
    };
    window.addEventListener(FOCUS_EDITOR_EVENT, focus);
    return () => window.removeEventListener(FOCUS_EDITOR_EVENT, focus);
  }, [readOnly, tabId]);

  return <div ref={host} className="h-full min-h-0 flex-1 overflow-hidden" />;
}
