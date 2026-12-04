import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorView } from "@codemirror/view";
import { tags as t } from "@lezer/highlight";

const MONO = "var(--font-mono)";

/** Built only from CSS variables, so light and dark follow the app theme. */
const highlightStyle = HighlightStyle.define([
  { tag: [t.propertyName, t.attributeName], color: "var(--code-key)" },
  { tag: [t.string, t.attributeValue], color: "var(--code-string)" },
  { tag: [t.number], color: "var(--code-number)" },
  { tag: [t.bool, t.null, t.keyword], color: "var(--code-keyword)" },
  { tag: [t.tagName, t.angleBracket], color: "var(--method-delete)" },
  { tag: [t.comment, t.docComment, t.processingInstruction], color: "var(--text-muted)" },
  { tag: [t.punctuation, t.separator, t.bracket], color: "var(--code-punct)" },
]);

const editorTheme = EditorView.theme({
  "&": { color: "var(--text-primary)", backgroundColor: "var(--bg-panel)", height: "100%" },
  "&.cm-focused": { outline: "2px solid var(--focus-ring)", outlineOffset: "-2px" },
  ".cm-scroller": { fontFamily: MONO, fontSize: "var(--font-size)", lineHeight: "var(--line-height)", overflow: "auto" },
  ".cm-gutters": { backgroundColor: "transparent", color: "var(--text-muted)", border: "0" },
  ".cm-lineNumbers .cm-gutterElement": { padding: "0 12px 0 8px", minWidth: "36px" },
  ".cm-content": { caretColor: "var(--text-primary)", padding: "2px 0" },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--text-primary)" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground": {
    backgroundColor: "var(--accent-default)",
    opacity: "0.25",
  },
  ".cm-matchingBracket": { outline: "1px solid var(--border-strong)", backgroundColor: "transparent" },
  ".var-ok": { color: "var(--accent-default)", fontWeight: "bold" },
  ".var-secret": { color: "var(--method-post)", fontWeight: "bold" },
  ".var-dynamic": { color: "var(--method-patch)", fontWeight: "bold" },
  ".var-missing": {
    color: "var(--status-error)",
    textDecoration: "underline wavy",
  },
  ".search-mark": { backgroundColor: "var(--accent-subtle)", color: "var(--text-primary)" },
  ".search-mark-current": { backgroundColor: "var(--accent-default)", color: "var(--accent-on)" },
  ".cm-tooltip": {
    border: "1px solid var(--border-strong)",
    backgroundColor: "var(--bg-elevated)",
    borderRadius: "6px",
    color: "var(--text-primary)",
    padding: "4px 8px",
    fontFamily: "var(--font-ui)",
    fontSize: "var(--font-size)",
  },
});

export const editorThemeExtensions = [editorTheme, syntaxHighlighting(highlightStyle)];
export const singleLineTheme = EditorView.theme({
  "&": { height: "auto" },
  ".cm-scroller": { overflow: "hidden" },
  ".cm-line": { whiteSpace: "pre" },
});
