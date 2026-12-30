import { describe, expect, it } from "vitest";
import {
  formatSql,
  highlightSql,
  precheckSql,
  scanSqlContext,
  tokenizeSql,
} from "@/components/expression/sqlHighlight";

describe("sqlHighlight · tokenizer", () => {
  it("keeps arithmetic operators separate from numbers", () => {
    const tokens = tokenizeSql("SELECT 1+2, 1-2, 1.2e-3");
    expect(
      tokens
        .filter((token) => token.type === "number")
        .map((token) => token.value),
    ).toEqual(["1", "2", "1", "2", "1.2e-3"]);
    expect(
      tokens
        .filter((token) => token.type === "operator")
        .map((token) => token.value),
    ).toEqual(["+", "-"]);
  });

  it("supports doubled single-quote escapes inside strings", () => {
    const tokens = tokenizeSql("SELECT 'it''s ready' AS note");
    const string = tokens.find((token) => token.type === "string");
    expect(string?.value).toBe("'it''s ready'");
  });

  it("treats double-quoted values as identifiers, not strings", () => {
    const tokens = tokenizeSql('SELECT "order total" FROM input');
    const ident = tokens.find((token) => token.value === '"order total"');
    expect(ident?.type).toBe("identifier");
  });

  it("supports dollar-quoted strings", () => {
    const tokens = tokenizeSql("SELECT $$select from$$");
    const string = tokens.find((token) => token.type === "string");
    expect(string?.value).toBe("$$select from$$");
  });

  it("does not highlight keywords/functions inside strings or comments", () => {
    const html = highlightSql("-- SELECT\nSELECT 'count('");
    expect(html.match(/expr-keyword/g)?.length).toBe(1);
    expect(html).toContain('<span class="expr-comment">-- SELECT</span>');
    expect(html).toContain('<span class="expr-string">\'count(\'</span>');
  });

  it("recognizes function calls even with whitespace before the parenthesis", () => {
    const html = highlightSql("SELECT count (*)");
    expect(html).toContain('<span class="expr-function">count</span>');
  });

  it("recognizes known columns and the virtual input relation", () => {
    const html = highlightSql("SELECT amount FROM input", ["amount"]);
    expect(html).toContain('<span class="expr-column">amount</span>');
    expect(html).toContain('<span class="expr-column">input</span>');
  });

  it("highlights a selected DuckDB source table name", () => {
    const html = highlightSql("SELECT * FROM src.orders", [], "main.orders");
    expect(html).toContain('<span class="expr-column">orders</span>');
  });
});

describe("sqlHighlight · context", () => {
  it("detects strings and comments at the cursor", () => {
    expect(scanSqlContext("SELECT 'abc'", 9).inString).toBe(true);
    expect(scanSqlContext("-- comment", 5).inComment).toBe(true);
    expect(scanSqlContext('SELECT "col"', 9).inQuotedIdentifier).toBe(true);
    expect(scanSqlContext("SELECT co", 9).inString).toBe(false);
  });

  it("treats an unclosed string at EOF as still inside the string", () => {
    const sql = "SELECT 'abc";
    expect(scanSqlContext(sql, sql.length).inString).toBe(true);
  });
});

describe("sqlHighlight · precheck", () => {
  it("reports unclosed strings with their line", () => {
    expect(precheckSql("SELECT *\nWHERE x = 'abc")).toEqual({
      kind: "quote",
      line: 2,
    });
  });

  it("reports unclosed parentheses with the opening line", () => {
    expect(precheckSql("SELECT (\n  1")).toEqual({ kind: "paren", line: 1 });
  });

  it("reports unclosed block comments", () => {
    expect(precheckSql("SELECT 1\n/* note")).toEqual({
      kind: "comment",
      line: 2,
    });
  });

  it("accepts balanced SQL and ignores quotes inside comments", () => {
    expect(precheckSql("SELECT ('a') FROM input -- '")).toBeNull();
  });
});

describe("sqlHighlight · formatSql", () => {
  it("normalizes line endings, tabs and trailing whitespace", () => {
    expect(formatSql("SELECT\r\n\t*\t\r\n\r\n\r\nFROM input   ")).toBe(
      "SELECT\n  *\n\nFROM input",
    );
  });
});