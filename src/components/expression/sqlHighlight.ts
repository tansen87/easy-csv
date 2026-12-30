import { duckdbKeywords } from "@/data/duckdb";

export type SqlTokenType =
  | "keyword"
  | "function"
  | "string"
  | "number"
  | "column"
  | "operator"
  | "comment"
  | "identifier"
  | "punctuation";

export interface SqlToken {
  type: SqlTokenType;
  value: string;
  start: number;
  end: number;
}

export interface SqlScanContext {
  inComment: boolean;
  inString: boolean;
  inQuotedIdentifier: boolean;
}

export interface SqlPrecheckResult {
  kind: "quote" | "paren" | "comment";
  line: number;
}

function isIdentStart(ch: string): boolean {
  return /[a-zA-Z_]/.test(ch);
}

function isIdentChar(ch: string): boolean {
  return /[a-zA-Z0-9_$]/.test(ch);
}

function dollarQuoteTag(sql: string, i: number): string | null {
  if (sql[i] !== "$") return null;
  const match = sql.slice(i).match(/^\$(?:[A-Za-z_][A-Za-z0-9_]*)?\$/);
  return match ? match[0] : null;
}

/** Tokenize SQL for highlighting and context inspection. */
export function tokenizeSql(
  sql: string,
  columns?: readonly string[],
  sourceTable?: string,
): SqlToken[] {
  const tokens: SqlToken[] = [];
  const knownColumns = new Set(
    (columns ?? []).map((column) => column.toLowerCase()),
  );
  const sourceTableName = sourceTable?.split(".").pop()?.toLowerCase();
  const n = sql.length;
  let i = 0;

  const push = (type: SqlTokenType, start: number, end: number) => {
    tokens.push({ type, value: sql.slice(start, end), start, end });
  };

  while (i < n) {
    const ch = sql[i];

    // Line comment
    if (ch === "-" && sql[i + 1] === "-") {
      const start = i;
      while (i < n && sql[i] !== "\n") i++;
      push("comment", start, i);
      continue;
    }

    // Block comment
    if (ch === "/" && sql[i + 1] === "*") {
      const start = i;
      i += 2;
      while (i < n && !(sql[i] === "*" && sql[i + 1] === "/")) i++;
      i = Math.min(i + 2, n);
      push("comment", start, i);
      continue;
    }

    // Dollar-quoted string ($$...$$ / $tag$...$tag$)
    const dollarTag = dollarQuoteTag(sql, i);
    if (dollarTag) {
      const start = i;
      const close = sql.indexOf(dollarTag, i + dollarTag.length);
      i = close === -1 ? n : close + dollarTag.length;
      push("string", start, i);
      continue;
    }

    // Single-quoted string: SQL escapes a quote by doubling it.
    if (ch === "'") {
      const start = i;
      i++;
      while (i < n) {
        if (sql[i] === "'") {
          if (sql[i + 1] === "'") {
            i += 2;
            continue;
          }
          i++;
          break;
        }
        if (sql[i] === "\\") i++;
        i++;
      }
      push("string", start, Math.min(i, n));
      continue;
    }

    // Double-quoted identifier: quotes are escaped by doubling.
    if (ch === '"') {
      const start = i;
      i++;
      while (i < n) {
        if (sql[i] === '"') {
          if (sql[i + 1] === '"') {
            i += 2;
            continue;
          }
          i++;
          break;
        }
        i++;
      }
      push("identifier", start, Math.min(i, n));
      continue;
    }

    // Numbers: keep operators separate (`1+2` is number, operator, number).
    if (/\d/.test(ch) || (ch === "." && i + 1 < n && /\d/.test(sql[i + 1]))) {
      const match = sql
        .slice(i)
        .match(/^(?:\d[\d_]*(?:\.[\d_]*)?|\.[\d_]+)(?:[eE][+-]?\d[\d_]*)?/);
      if (match) {
        const start = i;
        i += match[0].length;
        push("number", start, i);
        continue;
      }
    }

    // Identifiers / keywords / functions / columns
    if (isIdentStart(ch)) {
      const start = i;
      while (i < n && isIdentChar(sql[i])) i++;
      const word = sql.slice(start, i);
      const lower = word.toLowerCase();
      const nextNonSpace = (() => {
        let j = i;
        while (j < n && /\s/.test(sql[j])) j++;
        return sql[j];
      })();

      if (lower === "input" || lower === sourceTableName) {
        push("column", start, i);
      } else if (duckdbKeywords.has(lower)) {
        push("keyword", start, i);
      } else if (nextNonSpace === "(") {
        push("function", start, i);
      } else if (knownColumns.has(lower)) {
        push("column", start, i);
      } else {
        push("identifier", start, i);
      }
      continue;
    }

    // Multi-character and single-character operators
    if ("+-*/=<>!|&~%".includes(ch)) {
      const start = i;
      const op = sql.slice(i).match(/^(?:::|>=|<=|<>|!=|\|\||->>|->|[-+*/=<>!|&~%])/);
      i += op ? op[0].length : 1;
      push("operator", start, i);
      continue;
    }

    // Everything else is punctuation/whitespace; group runs to keep tokens lean.
    const start = i;
    i++;
    push("punctuation", start, i);
  }

  return tokens;
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

const TOKEN_CLASS: Record<SqlTokenType, string> = {
  keyword: "expr-keyword",
  function: "expr-function",
  string: "expr-string",
  number: "expr-number",
  column: "expr-column",
  operator: "expr-operator",
  comment: "expr-comment",
  identifier: "expr-column",
  punctuation: "",
};

/** Render SQL as escaped HTML with token classes for the editor overlay. */
export function highlightSql(
  sql: string,
  columns?: readonly string[],
  sourceTable?: string,
): string {
  const tokens = tokenizeSql(sql, columns, sourceTable);
  let out = "";
  let cursor = 0;
  for (const token of tokens) {
    if (token.start > cursor) {
      out += escapeHtml(sql.slice(cursor, token.start));
    }
    const cls = TOKEN_CLASS[token.type];
    out += cls
      ? `<span class="${cls}">${escapeHtml(token.value)}</span>`
      : escapeHtml(token.value);
    cursor = token.end;
  }
  if (cursor < sql.length) out += escapeHtml(sql.slice(cursor));
  return out;
}

function isClosedQuotedToken(token: SqlToken): boolean {
  if (token.type !== "identifier" && token.type !== "string") return true;
  const value = token.value;
  if (value[0] === "'" || value[0] === '"') {
    return value.length >= 2 && value[value.length - 1] === value[0];
  }
  if (value[0] === "$") {
    const tag = dollarQuoteTag(value, 0);
    return (
      tag !== null &&
      value.length >= tag.length * 2 &&
      value.endsWith(tag)
    );
  }
  return true;
}

/** Whether the cursor sits inside a SQL comment or quoted token. */
export function scanSqlContext(sql: string, pos: number): SqlScanContext {
  const tokens = tokenizeSql(sql);
  let token = tokens.find((entry) => pos > entry.start && pos < entry.end);

  if (!token) {
    // Cursor at the end of an unclosed/line token is still inside it.
    token = tokens.find(
      (entry) =>
        pos === entry.end &&
        ((entry.type === "comment" &&
          (entry.value.startsWith("--") || !entry.value.endsWith("*/"))) ||
          ((entry.type === "string" || entry.type === "identifier") &&
            entry.end === sql.length &&
            !isClosedQuotedToken(entry))),
    );
  }

  if (!token) {
    return { inComment: false, inString: false, inQuotedIdentifier: false };
  }
  return {
    inComment: token.type === "comment",
    inString: token.type === "string",
    inQuotedIdentifier: token.type === "identifier",
  };
}

/**
 * Lightweight precheck: detects unterminated quotes, block comments and
 * unbalanced opening parentheses. It intentionally does not try to parse SQL.
 */
export function precheckSql(sql: string): SqlPrecheckResult | null {
  const n = sql.length;
  const parens: number[] = [];
  let line = 1;
  let i = 0;

  while (i < n) {
    const ch = sql[i];
    const next = sql[i + 1];

    if (ch === "\n") {
      line++;
      i++;
      continue;
    }

    if (ch === "-" && next === "-") {
      while (i < n && sql[i] !== "\n") i++;
      continue;
    }

    if (ch === "/" && next === "*") {
      const startLine = line;
      i += 2;
      let closed = false;
      while (i < n) {
        if (sql[i] === "\n") line++;
        if (sql[i] === "*" && sql[i + 1] === "/") {
          i += 2;
          closed = true;
          break;
        }
        i++;
      }
      if (!closed) return { kind: "comment", line: startLine };
      continue;
    }

    const dollarTag = dollarQuoteTag(sql, i);
    if (dollarTag) {
      const startLine = line;
      const close = sql.indexOf(dollarTag, i + dollarTag.length);
      if (close === -1) {
        for (let j = i; j < n; j++) if (sql[j] === "\n") line++;
        return { kind: "quote", line: startLine };
      }
      for (let j = i; j < close; j++) if (sql[j] === "\n") line++;
      i = close + dollarTag.length;
      continue;
    }

    if (ch === "'" || ch === '"') {
      const quote = ch;
      const startLine = line;
      i++;
      let closed = false;
      while (i < n) {
        if (sql[i] === "\n") line++;
        if (sql[i] === quote) {
          if (sql[i + 1] === quote) {
            i += 2;
            continue;
          }
          i++;
          closed = true;
          break;
        }
        if (quote === "'" && sql[i] === "\\") i++;
        i++;
      }
      if (!closed) return { kind: "quote", line: startLine };
      continue;
    }

    if (ch === "(") {
      parens.push(line);
      i++;
      continue;
    }
    if (ch === ")") {
      parens.pop();
      i++;
      continue;
    }

    i++;
  }

  if (parens.length > 0) {
    return { kind: "paren", line: parens[parens.length - 1] };
  }
  return null;
}

/**
 * Conservative formatter: normalizes line endings/trailing whitespace and
 * re-indents using two spaces, keeping the SQL text intact otherwise.
 */
export function formatSql(sql: string): string {
  return sql
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.replace(/\t/g, "  ").replace(/[ \t]+$/g, ""))
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}