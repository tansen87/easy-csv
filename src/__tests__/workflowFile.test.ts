import { describe, expect, it } from "vitest";

import {
  WORKFLOW_FILE_VERSION,
  buildWorkflowFile,
  parseWorkflowFile,
  withoutSnapshotData,
} from "@/utils/workflowFile";
import type { TabSnapshot } from "@/utils/session";

const snapshot = {
  id: "tab-1",
  name: "销售清洗",
  created: "2026-11-28 10:00:00",
  updated: "2026-11-28 10:00:00",
  pipeline: [{ id: "s1", commandId: "filter", parameters: {}, position: { x: 0, y: 0 } }],
  edges: [],
} as unknown as TabSnapshot;

describe("workflowFile", () => {
  it("round-trips a v2 workflow file", () => {
    const file = buildWorkflowFile([{ name: "销售清洗", snapshot }]);
    expect(file.version).toBe(WORKFLOW_FILE_VERSION);
    expect(file.kind).toBe("workflow");

    const entries = parseWorkflowFile(JSON.stringify(file));
    expect(entries).toHaveLength(1);
    expect(entries[0].name).toBe("销售清洗");
    expect(entries[0].snapshot.pipeline).toHaveLength(1);
  });

  it("reads the old template payload with several templates", () => {
    const entries = parseWorkflowFile(
      JSON.stringify({
        version: 1,
        templates: [
          { id: "tpl-1", name: "A", snapshot },
          { id: "tpl-2", name: "B", snapshot },
        ],
      }),
    );
    expect(entries.map((entry) => entry.name)).toEqual(["A", "B"]);
  });

  it("reads a bare template array and a single template object", () => {
    expect(parseWorkflowFile(JSON.stringify([{ name: "A", snapshot }]))).toHaveLength(1);
    expect(parseWorkflowFile(JSON.stringify({ name: "A", snapshot }))).toHaveLength(1);
  });

  it("reads the old flat workflow file", () => {
    const entries = parseWorkflowFile(
      JSON.stringify({
        name: "旧工作流",
        pipeline: [{ id: "s1", commandId: "filter", parameters: {} }],
        edges: [],
        inputFile: "data.csv",
        defaultDelimiter: ",",
        inputPosition: { x: 10, y: 20 },
      }),
    );
    expect(entries).toHaveLength(1);
    expect(entries[0].name).toBe("旧工作流");
    expect(entries[0].snapshot.pipeline).toHaveLength(1);
    expect(entries[0].snapshot.inputFile).toBe("data.csv");
    expect(entries[0].snapshot.inputPosition).toEqual({ x: 10, y: 20 });
  });

  it("ignores invalid files", () => {
    expect(parseWorkflowFile("not json")).toEqual([]);
    expect(parseWorkflowFile(JSON.stringify({ hello: "world" }))).toEqual([]);
  });

  it("drops rows and headers when exporting", () => {
    const withData = {
      ...snapshot,
      headers: ["a"],
      data: [["1"]],
    } as TabSnapshot;
    const stripped = withoutSnapshotData(withData);
    expect(stripped.headers).toBeUndefined();
    expect(stripped.data).toBeUndefined();
    expect(stripped.pipeline).toHaveLength(1);
  });
});
