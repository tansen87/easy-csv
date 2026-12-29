import type { PipelineTab } from "@/types/xan";
import type { TabSnapshot } from "@/utils/session";
import { serializeTabSnapshot } from "@/utils/session";
import { formatDateTime } from "@/utils/format";

/**
 * The one file format shared by the template library and the workflow
 * export/import (design decision 2026-11-28).
 *
 * Before this, "模板" wrote `.easycsv-template.json` (`{version:1, templates}`)
 * while "导出工作流" wrote `.easycsv-flow.json` (a flat object). Both carried a
 * pipeline, both had their own parser, and the two drifted: only templates kept
 * variables, only workflows claimed the current tab. Now both go through this
 * module and every entry is the same thing: a name plus a tab snapshot.
 */
export const WORKFLOW_FILE_VERSION = 2;

export interface WorkflowFileEntry {
  name: string;
  description?: string;
  snapshot: TabSnapshot;
}

export interface WorkflowFile {
  version: typeof WORKFLOW_FILE_VERSION;
  kind: "workflow";
  workflows: WorkflowFileEntry[];
}

/**
 * Snapshot for a workflow file: pipeline, edges, input path, variables — but
 * never the parsed rows. A data dump makes the file grow with the CSV and goes
 * stale the moment the source changes.
 */
export function workflowSnapshotFromTab(
  tab: PipelineTab,
  delimiter: string,
): TabSnapshot {
  return {
    ...serializeTabSnapshot(tab),
    defaultDelimiter: delimiter,
    data: undefined,
    headers: undefined,
  };
}

/** Strip rows from an existing snapshot (used when exporting a template). */
export function withoutSnapshotData(snapshot: TabSnapshot): TabSnapshot {
  return { ...snapshot, data: undefined, headers: undefined };
}

export function buildWorkflowFile(
  entries: WorkflowFileEntry[],
): WorkflowFile {
  return {
    version: WORKFLOW_FILE_VERSION,
    kind: "workflow",
    workflows: entries,
  };
}

function newSnapshotId(): string {
  return `workflow-${Date.now()}-${Math.random().toString(36).slice(2, 11)}`;
}

/**
 * Read any workflow-ish payload we have ever written:
 *  - v2 `{ version: 2, workflows: [...] }`
 *  - v1 template `{ version: 1, templates: [...] }`, a bare array, or one template
 *  - the old flat `.easycsv-flow.json` `{ name, pipeline, edges, ... }`
 *
 * Returns `[]` for anything without a pipeline, so callers only deal with one
 * shape and one empty case.
 */
export function parseWorkflowFile(text: string): WorkflowFileEntry[] {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch {
    return [];
  }

  const candidates: unknown[] = Array.isArray(data)
    ? data
    : Array.isArray((data as { workflows?: unknown[] })?.workflows)
      ? ((data as { workflows: unknown[] }).workflows as unknown[])
      : Array.isArray((data as { templates?: unknown[] })?.templates)
        ? ((data as { templates: unknown[] }).templates as unknown[])
        : [data];

  return candidates
    .map(toEntry)
    .filter((entry): entry is WorkflowFileEntry => entry !== null);
}

function toEntry(value: unknown): WorkflowFileEntry | null {
  if (!value || typeof value !== "object") return null;
  const record = value as Record<string, unknown>;

  // Template-shaped entry (v2 or v1).
  if (
    record.snapshot &&
    typeof record.snapshot === "object" &&
    Array.isArray((record.snapshot as TabSnapshot).pipeline)
  ) {
    const snapshot = record.snapshot as TabSnapshot;
    return {
      name: asString(record.name) || snapshot.name || "Workflow",
      description: asString(record.description),
      snapshot,
    };
  }

  // Legacy flat workflow: the object itself is the pipeline.
  if (Array.isArray(record.pipeline)) {
    const name = asString(record.name) || "Workflow";
    const now = formatDateTime(new Date());
    return {
      name,
      snapshot: {
        id: newSnapshotId(),
        name,
        created: asString(record.created) || now,
        updated: asString(record.created) || now,
        pipeline: record.pipeline as TabSnapshot["pipeline"],
        edges: Array.isArray(record.edges)
          ? (record.edges as TabSnapshot["edges"])
          : [],
        inputFile: asString(record.inputFile) || undefined,
        defaultDelimiter: asString(record.defaultDelimiter) || undefined,
        inputPosition:
          record.inputPosition && typeof record.inputPosition === "object"
            ? (record.inputPosition as TabSnapshot["inputPosition"])
            : undefined,
      },
    };
  }

  return null;
}

function asString(value: unknown): string {
  return typeof value === "string" ? value : "";
}
