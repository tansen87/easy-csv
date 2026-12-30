import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  AlignLeft,
  AlertTriangle,
  ChevronDown,
  Columns3,
  Search,
  X,
} from "lucide-react";

import {
  duckdbFunctions,
  duckdbKeywords,
  duckdbTableFunctions,
  duckdbTemplates,
  type DuckdbTemplateGroup,
} from "@/data/duckdb";
import { ScrollArea } from "@/components/ui/ScrollArea";
import { cn } from "@/lib/utils";
import { useLanguage } from "@/i18n";
import type { Translations } from "@/i18n/translations";
import { caretPosition, measurePopover, type PopoverPlacement } from "./popover";
import {
  formatSql,
  highlightSql,
  precheckSql,
  scanSqlContext,
  type SqlPrecheckResult,
} from "./sqlHighlight";

interface DuckdbEditorProps {
  value: string;
  onChange: (value: string) => void;
  columns?: string[];
  placeholder?: string;
  autoFocus?: boolean;
  /**
   * The selected table of a `.duckdb` input: substituted into templates at the
   * `table_name` placeholder, e.g. the SRC TABLE template becomes
   * `SELECT * FROM src.<table> LIMIT 100;`.
   */
  sourceTable?: string;
}

interface Suggestion {
  label: string;
  insert: string;
  /** Caret position inside `insert`; defaults to the end. */
  cursorOffset?: number;
  badge: "keyword" | "function" | "column" | "table";
  description?: string;
  signature?: string;
}

/** Rank of each kind in the list: columns first, keywords last. */
const KIND_ORDER: Record<Suggestion["badge"], number> = {
  column: 0,
  function: 1,
  table: 2,
  keyword: 3,
};

/** Quiet three-letter code shown in the list's first column. */
const TYPE_CODES: Record<Suggestion["badge"], string> = {
  column: "col",
  function: "fn",
  keyword: "kw",
  table: "tbl",
};

/** Only used for scrolling; the popover shows at most 6 rows at a time. */
const MAX_SUGGESTIONS = 40;
const MAX_COLUMNS = 200;
const EDITOR_LINE_HEIGHT = 22;
const EDITOR_PADDING_TOP = 8;

const KBD_CLASS =
  "rounded border border-border bg-card px-1 py-px font-mono text-[10px] leading-4 text-muted-foreground";

const TEMPLATE_GROUP_ORDER: DuckdbTemplateGroup[] = [
  "basic",
  "aggregate",
  "window",
  "join",
];

function fuzzyMatch(label: string, query: string): number | null {
  const lower = label.toLowerCase();
  if (lower.startsWith(query)) return 0;
  if (lower.includes(query)) return 1;
  let qi = 0;
  for (let i = 0; i < lower.length && qi < query.length; i++) {
    if (lower[i] === query[qi]) qi++;
  }
  return qi === query.length ? 2 : null;
}

function suggestionKindLabel(
  t: Translations,
  badge: Suggestion["badge"] | undefined,
): string {
  switch (badge) {
    case "column":
      return t.duckdbSuggestionKindColumn;
    case "function":
      return t.duckdbSuggestionKindFunction;
    case "keyword":
      return t.duckdbSuggestionKindKeyword;
    case "table":
      return t.duckdbSuggestionKindTable;
    default:
      return "";
  }
}

function precheckMessage(t: Translations, result: SqlPrecheckResult): string {
  const key =
    result.kind === "quote"
      ? t.duckdbPrecheckQuote
      : result.kind === "paren"
        ? t.duckdbPrecheckParen
        : t.duckdbPrecheckComment;
  return key.replace("{line}", String(result.line));
}

function lineColAt(text: string, pos: number): { line: number; col: number } {
  const clamped = Math.max(0, Math.min(pos, text.length));
  const before = text.slice(0, clamped);
  const line = before.split("\n").length;
  const lastNewline = before.lastIndexOf("\n");
  return { line, col: clamped - lastNewline };
}

/** Indent / outdent every selected line by two spaces. */
function adjustIndent(
  text: string,
  start: number,
  end: number,
  outdent: boolean,
): { next: string; start: number; end: number } {
  const lineStart = text.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
  const nextNewline = text.indexOf("\n", end);
  const lineEnd = nextNewline === -1 ? text.length : nextNewline;
  const block = text.slice(lineStart, lineEnd);
  const lines = block.split("\n");
  const changed = lines.map((line) => {
    if (outdent) return line.replace(/^ {1,2}/, "");
    return `  ${line}`;
  });
  const replaced = changed.join("\n");
  const next = text.slice(0, lineStart) + replaced + text.slice(lineEnd);
  const firstLineDelta = changed[0].length - lines[0].length;
  return {
    next,
    start: Math.max(lineStart, start + firstLineDelta),
    end: Math.max(start, end + (replaced.length - block.length)),
  };
}

function toggleLineComment(
  text: string,
  start: number,
  end: number,
): { next: string; start: number; end: number } {
  const lineStart = text.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
  const nextNewline = text.indexOf("\n", end);
  const lineEnd = nextNewline === -1 ? text.length : nextNewline;
  const block = text.slice(lineStart, lineEnd);
  const lines = block.split("\n");
  const allCommented = lines.every((line) => /^\s*-- ?/.test(line));
  const changed = lines.map((line) =>
    allCommented
      ? line.replace(/^(\s*)-- ?/, "$1")
      : line.replace(/^(\s*)/, "$1-- "),
  );
  const replaced = changed.join("\n");
  return {
    next: text.slice(0, lineStart) + replaced + text.slice(lineEnd),
    start: lineStart,
    end: lineStart + replaced.length,
  };
}

export function DuckdbEditor({
  value,
  onChange,
  columns = [],
  placeholder = "SELECT ... FROM input ...",
  autoFocus = false,
  sourceTable,
}: DuckdbEditorProps) {
  const { t } = useLanguage();
  const listboxId = useId();

  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const highlightRef = useRef<HTMLDivElement>(null);
  const highlightInnerRef = useRef<HTMLDivElement>(null);
  const gutterInnerRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const templateWrapRef = useRef<HTMLDivElement>(null);
  const columnsWrapRef = useRef<HTMLDivElement>(null);
  const findInputRef = useRef<HTMLInputElement>(null);
  const isComposingRef = useRef(false);

  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [selIndex, setSelIndex] = useState(0);
  const [range, setRange] = useState({ start: 0, end: 0 });
  /** Current word when nothing matched, so the list can say so instead of vanishing. */
  const [noMatch, setNoMatch] = useState<string | null>(null);
  const [placement, setPlacement] = useState<PopoverPlacement | null>(null);
  const [caretPos, setCaretPos] = useState(0);
  const [templateOpen, setTemplateOpen] = useState(false);
  const [columnsOpen, setColumnsOpen] = useState(false);
  const [columnQuery, setColumnQuery] = useState("");
  const [findOpen, setFindOpen] = useState(false);
  const [findQuery, setFindQuery] = useState("");
  const [replaceQuery, setReplaceQuery] = useState("");
  const [findNoMatch, setFindNoMatch] = useState(false);

  const normalizedColumns = useMemo(
    () => columns.map((column) => column.trim()).filter(Boolean),
    [columns],
  );

  const vocabulary = useMemo<Suggestion[]>(() => {
    const kw: Suggestion[] = [...duckdbKeywords]
      .filter((k) => !k.includes("-"))
      .map((k) => ({
        label: k,
        insert: `${k} `,
        badge: "keyword" as const,
      }));
    const fn: Suggestion[] = duckdbFunctions.map((f) => ({
      label: f.name,
      insert: `${f.name}()`,
      cursorOffset: f.name.length + 1,
      badge: "function" as const,
      signature: f.signature,
      description: f.description,
    }));
    const tf: Suggestion[] = duckdbTableFunctions.map((f) => ({
      label: f.name,
      insert: `${f.name}()`,
      cursorOffset: f.name.length + 1,
      badge: "table" as const,
      signature: f.signature,
      description: f.description,
    }));
    const col: Suggestion[] = normalizedColumns.map((c) => ({
      label: c,
      insert: c,
      badge: "column" as const,
    }));
    return [...col, ...fn, ...tf, ...kw];
  }, [normalizedColumns]);

  const findSuggestions = useCallback(
    (
      text: string,
      pos: number,
    ): { items: Suggestion[]; start: number; end: number } => {
      const context = scanSqlContext(text, pos);
      if (context.inComment || context.inString || context.inQuotedIdentifier) {
        return { items: [], start: pos, end: pos };
      }

      let start = pos;
      while (start > 0 && /[a-zA-Z0-9_$]/.test(text[start - 1])) start--;
      const word = text.slice(start, pos).toLowerCase();
      if (!word) return { items: [], start, end: pos };

      const before = text.slice(0, start);
      const dotContext = /\.\s*$/.test(before);
      if (dotContext) {
        const colItems = normalizedColumns
          .map((column) => ({
            label: column,
            insert: column,
            badge: "column" as const,
          }))
          .filter((item) => fuzzyMatch(item.label, word) !== null)
          .sort(
            (a, b) =>
              (fuzzyMatch(a.label, word) ?? 9) -
                (fuzzyMatch(b.label, word) ?? 9) ||
              a.label.length - b.label.length ||
              a.label.localeCompare(b.label),
          )
          .slice(0, MAX_SUGGESTIONS);
        return { items: colItems, start, end: pos };
      }

      const precedingWord = before
        .replace(/\s+$/, "")
        .match(/([a-zA-Z_]+)$/)?.[1]
        ?.toLowerCase();
      const tableContext =
        precedingWord !== undefined &&
        ["from", "join", "into", "update"].includes(precedingWord);

      const ranked: Array<{ item: Suggestion; score: number }> = [];
      for (const item of vocabulary) {
        const match = fuzzyMatch(item.label, word);
        if (match === null) continue;
        const kindRank = tableContext
          ? item.badge === "table"
            ? 0
            : (KIND_ORDER[item.badge] ?? 9) + 1
          : KIND_ORDER[item.badge];
        ranked.push({ item, score: match * 100 + kindRank });
      }
      ranked.sort(
        (a, b) =>
          a.score - b.score ||
          a.item.label.length - b.item.label.length ||
          a.item.label.localeCompare(b.item.label),
      );

      return {
        items: ranked.slice(0, MAX_SUGGESTIONS).map((entry) => entry.item),
        start,
        end: pos,
      };
    },
    [normalizedColumns, vocabulary],
  );

  const closeSuggestions = useCallback(() => {
    setSuggestions([]);
    setNoMatch(null);
  }, []);

  const updateSuggestions = useCallback(
    (text: string, pos: number) => {
      const res = findSuggestions(text, pos);
      if (res.items.length > 0) {
        setSuggestions(res.items);
        setRange(res);
        setSelIndex(0);
        setNoMatch(null);
      } else {
        setSuggestions([]);
        setRange(res);
        const word = text.slice(res.start, res.end);
        setNoMatch(word.length >= 2 ? word : null);
      }
    },
    [findSuggestions],
  );

  const setCaretAfterPaint = useCallback((start: number, end = start) => {
    requestAnimationFrame(() => {
      const ta = textareaRef.current;
      if (!ta) return;
      ta.focus();
      ta.setSelectionRange(start, end);
      setCaretPos(end);
    });
  }, []);

  const commitEdit = useCallback(
    (next: string, start: number, end = start) => {
      onChange(next);
      closeSuggestions();
      setCaretPos(start);
      setCaretAfterPaint(start, end);
    },
    [onChange, closeSuggestions, setCaretAfterPaint],
  );

  const insertAt = useCallback(
    (
      text: string,
      start: number,
      end: number,
      insert: string,
      cursorOffset?: number,
    ) => {
      const next = text.slice(0, start) + insert + text.slice(end);
      const caret = start + (cursorOffset ?? insert.length);
      commitEdit(next, caret, caret);
    },
    [commitEdit],
  );

  const acceptSuggestion = useCallback(
    (suggestion: Suggestion) => {
      insertAt(
        value,
        range.start,
        range.end,
        suggestion.insert,
        suggestion.cursorOffset,
      );
    },
    [insertAt, range.end, range.start, value],
  );

  const updateCaretMetrics = useCallback(() => {
    const ta = textareaRef.current;
    if (!ta) return;
    setCaretPos(ta.selectionStart ?? 0);
  }, []);

  const handleChange = useCallback(
    (e: React.ChangeEvent<HTMLTextAreaElement>) => {
      const el = e.target;
      const v = el.value;
      const pos = el.selectionStart ?? v.length;
      onChange(v);
      setCaretPos(pos);
      if (isComposingRef.current) {
        closeSuggestions();
        return;
      }
      updateSuggestions(v, pos);
    },
    [onChange, closeSuggestions, updateSuggestions],
  );

  const handleCompositionStart = useCallback(() => {
    isComposingRef.current = true;
    closeSuggestions();
  }, [closeSuggestions]);

  const handleCompositionEnd = useCallback(
    (e: React.CompositionEvent<HTMLTextAreaElement>) => {
      isComposingRef.current = false;
      const el = e.currentTarget;
      const pos = el.selectionStart ?? el.value.length;
      setCaretPos(pos);
      updateSuggestions(el.value, pos);
    },
    [updateSuggestions],
  );

  const toggleLineCommentAtCaret = useCallback(() => {
    const ta = textareaRef.current;
    if (!ta) return;
    const start = ta.selectionStart ?? 0;
    const end = ta.selectionEnd ?? start;
    const result = toggleLineComment(value, start, end);
    commitEdit(result.next, result.start, result.end);
  }, [commitEdit, value]);

  const openFind = useCallback(() => {
    setFindOpen(true);
    setFindNoMatch(false);
    requestAnimationFrame(() => {
      findInputRef.current?.focus();
      findInputRef.current?.select();
    });
  }, []);

  const syncHighlight = useCallback(() => {
    const ta = textareaRef.current;
    const outer = highlightRef.current;
    const inner = highlightInnerRef.current;
    const gutter = gutterInnerRef.current;
    if (!ta || !outer || !inner) return;
    const width = `${ta.clientWidth}px`;
    if (inner.style.width !== width) {
      inner.style.width = width;
    }
    outer.scrollTop = ta.scrollTop;
    outer.scrollLeft = ta.scrollLeft;
    if (gutter) {
      gutter.style.transform = `translateY(-${ta.scrollTop}px)`;
    }
  }, []);

  const findNext = useCallback(
    (query: string, from?: number) => {
      const ta = textareaRef.current;
      if (!ta || !query) return;
      const hay = value.toLowerCase();
      const needle = query.toLowerCase();
      const startAt = from ?? ta.selectionEnd ?? 0;
      let index = hay.indexOf(needle, startAt);
      if (index === -1 && startAt > 0) index = hay.indexOf(needle, 0);
      if (index === -1) {
        setFindNoMatch(true);
        return;
      }
      setFindNoMatch(false);
      ta.focus();
      ta.setSelectionRange(index, index + query.length);
      setCaretPos(index);
      // Keep the match visible in the scroll viewport.
      requestAnimationFrame(() => {
        const lineStart = value.lastIndexOf("\n", Math.max(0, index - 1)) + 1;
        const top = caretPosition(ta, lineStart).top;
        if (top < ta.scrollTop) {
          ta.scrollTop = Math.max(0, top - 12);
        } else if (top + 24 > ta.scrollTop + ta.clientHeight) {
          ta.scrollTop = top + 24 - ta.clientHeight;
        }
        syncHighlight();
      });
    },
    [value, syncHighlight],
  );

  const replaceOne = useCallback(() => {
    const ta = textareaRef.current;
    if (!ta || !findQuery) return;
    const start = ta.selectionStart ?? 0;
    const end = ta.selectionEnd ?? start;
    if (value.slice(start, end).toLowerCase() === findQuery.toLowerCase()) {
      const next =
        value.slice(0, start) + replaceQuery + value.slice(end);
      commitEdit(next, start + replaceQuery.length);
      setFindNoMatch(false);
      return;
    }
    findNext(findQuery);
  }, [commitEdit, findNext, findQuery, replaceQuery, value]);

  const replaceAll = useCallback(() => {
    if (!findQuery) return;
    const escaped = findQuery.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const matcher = new RegExp(escaped, "gi");
    const next = value.replace(matcher, () => replaceQuery);
    if (next === value) {
      setFindNoMatch(true);
      return;
    }
    setFindNoMatch(false);
    commitEdit(next, next.length);
  }, [commitEdit, findQuery, replaceQuery, value]);

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
      if (isComposingRef.current) return;
      const ta = e.currentTarget;

      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        e.stopPropagation();
        openFind();
        return;
      }

      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key === "/") {
        e.preventDefault();
        e.stopPropagation();
        toggleLineCommentAtCaret();
        return;
      }

      if (suggestions.length > 0) {
        switch (e.key) {
          case "Escape":
            e.preventDefault();
            e.stopPropagation();
            closeSuggestions();
            return;
          case "ArrowDown":
            e.preventDefault();
            setSelIndex((i) => (i + 1) % suggestions.length);
            return;
          case "ArrowUp":
            e.preventDefault();
            setSelIndex((i) => (i - 1 + suggestions.length) % suggestions.length);
            return;
          case "Tab":
            if (!e.shiftKey) {
              e.preventDefault();
              e.stopPropagation();
              acceptSuggestion(suggestions[selIndex]);
              return;
            }
            break;
          case "Enter":
            if (!e.shiftKey) {
              e.preventDefault();
              e.stopPropagation();
              acceptSuggestion(suggestions[selIndex]);
              return;
            }
            break;
          default:
            break;
        }
      } else if (e.key === "Escape" && noMatch) {
        e.preventDefault();
        e.stopPropagation();
        closeSuggestions();
        return;
      }

      if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        const start = ta.selectionStart ?? value.length;
        const end = ta.selectionEnd ?? value.length;
        const before = value.slice(0, start);
        const lineStart = before.lastIndexOf("\n") + 1;
        const currentLine = before.slice(lineStart);
        const indent = currentLine.match(/^\s*/)?.[0] ?? "";
        const trimmedBefore = before.replace(/\s+$/, "");
        const extraIndent =
          trimmedBefore.endsWith("(") || trimmedBefore.endsWith("[")
            ? "  "
            : "";
        const insert = `\n${indent}${extraIndent}`;
        commitEdit(
          value.slice(0, start) + insert + value.slice(end),
          start + insert.length,
        );
        return;
      }

      if (e.key === "Tab") {
        const start = ta.selectionStart ?? value.length;
        const end = ta.selectionEnd ?? value.length;
        if (e.shiftKey) {
          const lineStart =
            value.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
          const linePrefix = value.slice(lineStart, start);
          const multiLine = value.slice(start, end).includes("\n");
          if (!multiLine && !/^ {1,2}/.test(linePrefix)) {
            return; // let Shift+Tab move focus backwards when nothing to outdent
          }
          e.preventDefault();
          e.stopPropagation();
          const adjusted = adjustIndent(value, start, end, true);
          commitEdit(adjusted.next, adjusted.start, adjusted.end);
          return;
        }
        e.preventDefault();
        e.stopPropagation();
        const adjusted = adjustIndent(value, start, end, false);
        commitEdit(adjusted.next, adjusted.start, adjusted.end);
        return;
      }

      // Auto-pair brackets/quotes when collapsed and outside comments/strings.
      if (
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey &&
        !e.shiftKey &&
        ta.selectionStart === ta.selectionEnd
      ) {
        const pos = ta.selectionStart ?? value.length;
        const context = scanSqlContext(value, pos);
        const quoted = context.inString || context.inComment || context.inQuotedIdentifier;
        if (!quoted && e.key === "(") {
          e.preventDefault();
          e.stopPropagation();
          insertAt(value, pos, pos, "()", 1);
          return;
        }
        if (!quoted && (e.key === "'" || e.key === '"')) {
          e.preventDefault();
          e.stopPropagation();
          if (value[pos] === e.key) {
            setCaretAfterPaint(pos + 1);
          } else {
            insertAt(value, pos, pos, `${e.key}${e.key}`, 1);
          }
          return;
        }
        if (!quoted && e.key === ")") {
          if (value[pos] === ")") {
            e.preventDefault();
            e.stopPropagation();
            setCaretAfterPaint(pos + 1);
          }
          return;
        }
      }
    },
    [
      acceptSuggestion,
      closeSuggestions,
      commitEdit,
      insertAt,
      noMatch,
      openFind,
      selIndex,
      setCaretAfterPaint,
      suggestions,
      toggleLineCommentAtCaret,
      value,
    ],
  );

  const highlighted = useMemo(
    () => highlightSql(value, normalizedColumns, sourceTable),
    [value, normalizedColumns, sourceTable],
  );

  const precheck = useMemo(() => precheckSql(value), [value]);
  const lines = useMemo(() => value.split("\n"), [value]);
  const { line: caretLine, col: caretCol } = lineColAt(value, caretPos);

  const rangeRef = useRef(range);
  rangeRef.current = range;

  const placeSuggestions = useCallback(() => {
    const ta = textareaRef.current;
    if (!ta) return;
    setPlacement(measurePopover(ta, rangeRef.current.start));
  }, []);

  useEffect(() => {
    syncHighlight();
    const raf = requestAnimationFrame(() => {
      updateCaretMetrics();
      syncHighlight();
    });
    return () => cancelAnimationFrame(raf);
  }, [value, highlighted, syncHighlight, updateCaretMetrics]);

  useEffect(() => {
    const ta = textareaRef.current;
    if (!ta || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => {
      syncHighlight();
      placeSuggestions();
    });
    ro.observe(ta);
    return () => ro.disconnect();
  }, [syncHighlight, placeSuggestions]);

  useEffect(() => {
    const ta = textareaRef.current;
    if (!ta) return;
    ta.style.height = "auto";
    const minHeight = 240;
    const maxHeight = 400;
    ta.style.height = `${Math.min(Math.max(ta.scrollHeight, minHeight), maxHeight)}px`;
  }, [value]);

  useEffect(() => {
    if (suggestions.length > 0 || noMatch) placeSuggestions();
  }, [suggestions, noMatch, value, placeSuggestions]);

  useEffect(() => {
    if (findOpen) {
      requestAnimationFrame(() => {
        findInputRef.current?.focus();
        findInputRef.current?.select();
      });
    }
  }, [findOpen]);

  useEffect(() => {
    if (!templateOpen && !columnsOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (templateWrapRef.current?.contains(target)) return;
      if (columnsWrapRef.current?.contains(target)) return;
      setTemplateOpen(false);
      setColumnsOpen(false);
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    return () => document.removeEventListener("pointerdown", onPointerDown, true);
  }, [templateOpen, columnsOpen]);

  useEffect(() => {
    const row = listRef.current?.querySelector<HTMLElement>(
      `[data-suggestion-index="${selIndex}"]`,
    );
    const viewport = row?.closest<HTMLElement>(
      "[data-radix-scroll-area-viewport]",
    );
    if (!row || !viewport) return;
    const rowRect = row.getBoundingClientRect();
    const viewRect = viewport.getBoundingClientRect();
    if (rowRect.top < viewRect.top) {
      viewport.scrollTop += rowRect.top - viewRect.top;
    } else if (rowRect.bottom > viewRect.bottom) {
      viewport.scrollTop += rowRect.bottom - viewRect.bottom;
    }
  }, [selIndex, suggestions]);

  const handleScroll = useCallback(() => {
    syncHighlight();
    placeSuggestions();
  }, [syncHighlight, placeSuggestions]);

  const insertTemplate = useCallback(
    (templateSql: string) => {
      const ta = textareaRef.current;
      const start = ta?.selectionStart ?? value.length;
      const end = ta?.selectionEnd ?? value.length;
      const sql = templateSql
        .replace(/\n+$/, "")
        .replace("table_name", sourceTable || "table_name");
      const before = value.slice(0, start);
      const after = value.slice(end);
      const lead = before.length > 0 && !/\n\s*$/.test(before) ? "\n" : "";
      const trail = after.length > 0 && !/^\s*\n/.test(after) ? "\n" : "";
      const insert = `${lead}${sql}${trail}`;
      insertAt(value, start, end, insert, lead.length + sql.length);
      setTemplateOpen(false);
    },
    [insertAt, sourceTable, value],
  );

  const insertColumn = useCallback(
    (column: string) => {
      const ta = textareaRef.current;
      const start = ta?.selectionStart ?? value.length;
      const end = ta?.selectionEnd ?? start;
      insertAt(value, start, end, column);
      setColumnsOpen(false);
      setColumnQuery("");
    },
    [insertAt, value],
  );

  const handleFormat = useCallback(() => {
    const formatted = formatSql(value);
    if (formatted !== value) {
      commitEdit(formatted, formatted.length);
    } else {
      textareaRef.current?.focus();
    }
    setTemplateOpen(false);
    setColumnsOpen(false);
  }, [commitEdit, value]);

  const filteredColumns = useMemo(() => {
    const query = columnQuery.trim().toLowerCase();
    return normalizedColumns
      .filter((column) => !query || column.toLowerCase().includes(query))
      .slice(0, MAX_COLUMNS);
  }, [columnQuery, normalizedColumns]);

  const activeSuggestion = suggestions[selIndex];
  const typedWord = value.slice(range.start, range.end).toLowerCase();
  const activeLineIndex = caretLine - 1;
  const activeLineTop =
    EDITOR_PADDING_TOP + activeLineIndex * EDITOR_LINE_HEIGHT;
  const errorLine = precheck?.line ?? null;

  return (
    <div className="space-y-2">
      {/* Toolbar: templates, columns, format */}
      <div className="flex flex-wrap items-center gap-1.5">
        <div ref={templateWrapRef} className="relative">
          <button
            type="button"
            onClick={() => {
              setTemplateOpen((open) => !open);
              setColumnsOpen(false);
            }}
            aria-expanded={templateOpen}
            className="inline-flex h-7 items-center gap-1.5 rounded-md border border-border bg-card px-2.5 text-[11.5px] font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          >
            {t.duckdbInsertTemplate}
            <ChevronDown
              className={cn(
                "h-3 w-3 transition-transform",
                templateOpen && "rotate-180",
              )}
            />
          </button>
          {templateOpen && (
            <div
              role="menu"
              className="absolute top-[34px] left-0 z-50 w-[230px] rounded-lg border border-border bg-popover p-1.5 shadow-[0_10px_28px_-14px_oklch(0.2_0.02_80_/_30%),0_1px_3px_oklch(0.2_0.02_80_/_6%)]"
            >
              {TEMPLATE_GROUP_ORDER.map((group) => {
                const items = duckdbTemplates.filter(
                  (template) => template.group === group,
                );
                if (items.length === 0) return null;
                return (
                  <div key={group}>
                    {items.map((template) => (
                      <button
                        key={template.key}
                        type="button"
                        role="menuitem"
                        onClick={() => insertTemplate(template.sql)}
                        className="flex h-7 w-full items-center justify-between rounded px-2 text-left text-xs text-foreground transition-colors hover:bg-muted"
                      >
                        <span className="truncate">{template.label}</span>
                        <span className="ml-2 font-mono text-[9.5px] text-muted-foreground/60">
                          {template.key}
                        </span>
                      </button>
                    ))}
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div ref={columnsWrapRef} className="relative">
          <button
            type="button"
            disabled={normalizedColumns.length === 0}
            onClick={() => {
              setColumnsOpen((open) => !open);
              setTemplateOpen(false);
              setColumnQuery("");
            }}
            aria-expanded={columnsOpen}
            className="inline-flex h-7 items-center gap-1.5 rounded-md border border-border bg-card px-2.5 text-[11.5px] font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:cursor-not-allowed disabled:opacity-40"
          >
            <Columns3 className="h-3 w-3" />
            {t.duckdbColumns}
            <span className="font-mono text-[10px] tabular-nums">
              ({normalizedColumns.length})
            </span>
          </button>
          {columnsOpen && (
            <div className="absolute top-[34px] left-0 z-50 flex w-[228px] flex-col overflow-hidden rounded-lg border border-border bg-popover shadow-[0_10px_28px_-14px_oklch(0.2_0.02_80_/_30%),0_1px_3px_oklch(0.2_0.02_80_/_6%)]">
              <label className="flex h-[34px] items-center gap-1.5 border-b border-border/50 px-2.5 text-[11.5px] text-muted-foreground">
                <Search className="h-3 w-3 shrink-0" />
                <input
                  value={columnQuery}
                  onChange={(event) => setColumnQuery(event.target.value)}
                  placeholder={t.searchColumns}
                  aria-label={t.searchColumns}
                  className="min-w-0 flex-1 bg-transparent text-foreground outline-none placeholder:text-muted-foreground"
                />
              </label>
              <ScrollArea
                type="auto"
                hideHorizontalScrollbar
                blockContent
                viewportClassName="max-h-[196px]"
              >
                <div className="p-1">
                  {filteredColumns.length > 0 ? (
                    filteredColumns.map((column) => (
                      <button
                        key={column}
                        type="button"
                        onClick={() => insertColumn(column)}
                        className="flex h-7 w-full items-center gap-2 rounded px-2 text-left font-mono text-xs text-foreground transition-colors hover:bg-muted"
                      >
                        <span className="min-w-0 flex-1 truncate">{column}</span>
                        <span className="font-mono text-[9.5px] text-muted-foreground/60">
                          col
                        </span>
                      </button>
                    ))
                  ) : (
                    <p className="px-2 py-3 text-center text-[11px] text-muted-foreground">
                      {t.duckdbNoColumns}
                    </p>
                  )}
                </div>
              </ScrollArea>
              <div className="flex h-7 items-center border-t border-border/50 px-2.5 text-[10.5px] text-muted-foreground/70">
                {t.duckdbColumnsHint}
              </div>
            </div>
          )}
        </div>

        <div className="ml-auto flex items-center gap-1.5">
          <button
            type="button"
            onClick={handleFormat}
            className="inline-flex h-7 items-center gap-1.5 rounded-md border border-border bg-card px-2.5 text-[11.5px] font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          >
            <AlignLeft className="h-3 w-3" />
            {t.duckdbFormat}
          </button>
        </div>
      </div>

      {findOpen && (
        <div className="space-y-1 rounded-md border border-border bg-card p-1.5">
          <div className="flex items-center gap-1.5">
            <Search className="h-3 w-3 shrink-0 text-muted-foreground" />
            <input
              ref={findInputRef}
              value={findQuery}
              onChange={(event) => {
                setFindQuery(event.target.value);
                setFindNoMatch(false);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  if (event.shiftKey) {
                    replaceOne();
                  } else {
                    findNext(findQuery);
                  }
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  event.stopPropagation();
                  setFindOpen(false);
                  textareaRef.current?.focus();
                }
              }}
              placeholder={t.duckdbFindPlaceholder}
              aria-label={t.duckdbFindPlaceholder}
              className="min-w-0 flex-1 bg-transparent text-xs text-foreground outline-none placeholder:text-muted-foreground"
            />
            {findNoMatch && (
              <span className="shrink-0 text-[10px] text-danger">
                {t.duckdbFindNoMatch}
              </span>
            )}
            <button
              type="button"
              onClick={() => {
                setFindOpen(false);
                textareaRef.current?.focus();
              }}
              aria-label={t.close}
              className="flex h-5 w-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-muted hover:text-foreground"
            >
              <X className="h-3 w-3" />
            </button>
          </div>
          <div className="flex items-center gap-1.5 pl-[18px]">
            <input
              value={replaceQuery}
              onChange={(event) => setReplaceQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  replaceOne();
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  event.stopPropagation();
                  setFindOpen(false);
                  textareaRef.current?.focus();
                }
              }}
              placeholder={t.duckdbReplacePlaceholder}
              aria-label={t.duckdbReplacePlaceholder}
              className="min-w-0 flex-1 bg-transparent text-xs text-foreground outline-none placeholder:text-muted-foreground"
            />
            <button
              type="button"
              onClick={replaceOne}
              disabled={!findQuery}
              className="h-5 shrink-0 rounded px-1.5 text-[10.5px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:opacity-40"
            >
              {t.duckdbReplace}
            </button>
            <button
              type="button"
              onClick={replaceAll}
              disabled={!findQuery}
              className="h-5 shrink-0 rounded px-1.5 text-[10.5px] text-muted-foreground transition-colors hover:bg-muted hover:text-foreground disabled:opacity-40"
            >
              {t.duckdbReplaceAll}
            </button>
          </div>
        </div>
      )}

      <div className="relative">
        <div
          className={cn(
            "flex overflow-hidden rounded-md border border-input bg-background focus-within:ring-2 focus-within:ring-ring",
          )}
        >
          <div
            className="relative w-9 shrink-0 overflow-hidden border-r border-border/50 bg-muted/25 select-none"
            aria-hidden="true"
          >
            <div
              ref={gutterInnerRef}
              className="py-2 text-right font-mono text-[11px] leading-[22px] tabular-nums text-muted-foreground/65"
            >
              {lines.map((_, index) => (
                <div
                  key={index}
                  className={cn(
                    "h-[22px] pr-2",
                    index === activeLineIndex &&
                      "bg-muted/70 text-foreground",
                    errorLine === index + 1 &&
                      "bg-danger/10 text-danger",
                  )}
                >
                  {index + 1}
                </div>
              ))}
            </div>
          </div>

          <div className="relative min-w-0 flex-1">
            <div
              ref={highlightRef}
              aria-hidden="true"
              className="pointer-events-none absolute inset-0 z-0 overflow-hidden"
            >
              <div
                aria-hidden="true"
                className="absolute right-0 left-0 bg-primary/[0.045]"
                style={{ top: activeLineTop, height: EDITOR_LINE_HEIGHT }}
              />
              <div
                ref={highlightInnerRef}
                className="relative whitespace-pre-wrap break-all p-2 font-mono text-[13.5px] leading-[22px] tab-2"
                dangerouslySetInnerHTML={{ __html: highlighted + "\n" }}
              />
            </div>

            <textarea
              ref={textareaRef}
              value={value}
              onChange={handleChange}
              onKeyDown={handleKeyDown}
              onSelect={updateCaretMetrics}
              onClick={updateCaretMetrics}
              onCompositionStart={handleCompositionStart}
              onCompositionEnd={handleCompositionEnd}
              onScroll={handleScroll}
              onMouseUp={() => closeSuggestions()}
              onBlur={() =>
                setTimeout(() => {
                  closeSuggestions();
                }, 120)
              }
              aria-label={t.duckdbSqlQuery}
              aria-autocomplete="list"
              aria-expanded={suggestions.length > 0}
              aria-controls={suggestions.length > 0 ? listboxId : undefined}
              aria-activedescendant={
                suggestions.length > 0 ? `${listboxId}-${selIndex}` : undefined
              }
              placeholder={placeholder}
              autoFocus={autoFocus}
              spellCheck={false}
              autoCapitalize="off"
              autoComplete="off"
              className={cn(
                "relative z-10 block min-h-[240px] w-full resize-none whitespace-pre-wrap break-all bg-transparent p-2 font-mono text-[13.5px] leading-[22px] text-transparent caret-black outline-none dark:caret-white expr-editor-scrollbar selection:bg-primary/20",
              )}
            />

            {/* Autocomplete popover — pinned to the word being typed, flipping
                above the caret when the editor bottom is close. */}
            {(suggestions.length > 0 || noMatch) && placement && (
              <div
                ref={listRef}
                className="absolute z-50 overflow-hidden rounded-lg border bg-popover shadow-md"
                style={{
                  left: placement.left,
                  width: placement.width,
                  ...(placement.above
                    ? { bottom: placement.offset }
                    : { top: placement.offset }),
                }}
              >
                {suggestions.length > 0 ? (
                  <>
                    <ScrollArea
                      id={listboxId}
                      role="listbox"
                      aria-label={t.duckdbColumns}
                      style={{ height: placement.listHeight }}
                      hideHorizontalScrollbar
                    >
                      <div className="p-1">
                        {suggestions.map((s, i) => {
                          const active = i === selIndex;
                          const prefixLength = s.label
                            .toLowerCase()
                            .startsWith(typedWord)
                            ? typedWord.length
                            : 0;
                          return (
                            <div
                              key={`${s.badge}-${s.label}`}
                              id={`${listboxId}-${i}`}
                              role="option"
                              aria-selected={active}
                              data-suggestion-index={i}
                              onMouseDown={(e) => {
                                e.preventDefault();
                                acceptSuggestion(s);
                              }}
                              onMouseEnter={() => setSelIndex(i)}
                              className={cn(
                                "relative grid h-7 cursor-pointer grid-cols-[24px_1fr_auto] items-center gap-x-2.5 rounded px-2",
                                "hover:bg-muted/55",
                                active && "bg-brand-soft hover:bg-brand-soft",
                              )}
                            >
                              {active && (
                                <span
                                  aria-hidden="true"
                                  className="absolute top-1 bottom-1 left-0 w-0.5 rounded-full bg-primary"
                                />
                              )}
                              <span
                                className={cn(
                                  "font-mono text-[10.5px]",
                                  active
                                    ? "text-primary"
                                    : "text-muted-foreground/70",
                                )}
                              >
                                {TYPE_CODES[s.badge]}
                              </span>
                              <span className="min-w-0 truncate font-mono text-[13px] font-medium">
                                <span className="text-primary">
                                  {s.label.slice(0, prefixLength)}
                                </span>
                                {s.label.slice(prefixLength)}
                              </span>
                              {s.signature && (
                                <span className="max-w-[200px] justify-self-end truncate font-mono text-[11.5px] text-muted-foreground">
                                  {s.signature}
                                </span>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    </ScrollArea>
                    <div className="flex h-8 items-center gap-2.5 border-t border-border-soft px-2.5 text-[11.5px] text-muted-foreground">
                      <span className="min-w-0 flex-1 truncate">
                        <span className="font-medium text-foreground">
                          {suggestionKindLabel(t, activeSuggestion?.badge)}
                        </span>
                        {activeSuggestion?.description
                          ? ` · ${activeSuggestion.description}`
                          : activeSuggestion?.badge === "column"
                            ? ` · ${t.duckdbColumnsHint}`
                            : ""}
                      </span>
                      <span className="flex shrink-0 items-center gap-1">
                        <span className={KBD_CLASS}>↑↓</span>
                        <span className={KBD_CLASS}>Tab / Enter</span>
                        <span className={KBD_CLASS}>Esc</span>
                      </span>
                    </div>
                  </>
                ) : (
                  <div className="flex h-8 items-center gap-2 px-2.5 text-[11.5px] text-muted-foreground">
                    <span className="min-w-0 flex-1 truncate">
                      {t.duckdbSuggestionNoMatch}{" "}
                      <span className="font-mono text-foreground">
                        “{noMatch}”
                      </span>
                    </span>
                    <span className={KBD_CLASS}>Esc</span>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>

        {precheck && (
          <div
            role="status"
            className="mt-2 flex items-start gap-2 rounded-md border border-danger/25 bg-danger/[0.07] px-2.5 py-1.5 text-[11.5px] leading-snug text-danger"
          >
            <AlertTriangle className="mt-px h-3.5 w-3.5 shrink-0" />
            <span>{precheckMessage(t, precheck)}</span>
          </div>
        )}

        <div className="flex min-h-7 items-center gap-3 pt-1.5 font-mono text-[10.5px] text-muted-foreground/70">
          <span className="min-w-0 flex-1 truncate font-sans text-[10.5px] text-muted-foreground">
            {t.duckdbInputHint}
          </span>
          <span className="tabular-nums">
            Ln {caretLine}, Col {caretCol}
          </span>
        </div>
      </div>
    </div>
  );
}