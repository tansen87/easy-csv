import { describe, expect, it } from "vitest";

import { buildEquivalentXanCommand } from "@/modules/table-workspace/lib/equivalentCommand";
import type { PipelineStep } from "@/types/xan";

function step(id: string, fields: Partial<PipelineStep> = {}): PipelineStep {
  return {
    id,
    command: {
      id: "filter",
      name: "filter",
      description: "",
      descriptionCn: "",
      category: "Filter",
      parameters: [],
    },
    parameters: {},
    ...fields,
  };
}

describe("equivalent xan command (design 097 §7.5)", () => {  it("chains structural steps and skips output", () => {
    const filter = step("f1", {
      command: {
        id: "filter",
        name: "filter",
        description: "",
        descriptionCn: "",
        category: "Filter",
        parameters: [
          {
            name: "expression",
            type: "string",
            description: "",
            required: true,
            isPositional: true,
          },
        ],
      },
      parameters: { expression: 'col("金额") > 1000' },
    });
    const sort = step("s1", {
      command: {
        id: "sort",
        name: "sort",
        description: "",
        descriptionCn: "",
        category: "Sort",
        parameters: [
          {
            name: "select",
            type: "string",
            description: "",
            required: false,
          },
          {
            name: "reverse",
            type: "flag",
            description: "",
            required: false,
          },
        ],
      },
      parameters: { select: "金额", reverse: true },
    });
    const output = step("o1", { command: { ...filter.command, id: "output", name: "output" } });
    const command = buildEquivalentXanCommand([filter, sort, output]);
    expect(command).toContain("xan filter");
    expect(command).toContain('"col(\\"金额\\") > 1000"');
    expect(command).toMatch(/xan sort --select .*金额.* --reverse/);
    expect(command).not.toContain("xan output");
  });
});

