import { describe, it, expect, vi, beforeEach } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { Dispatch, ReactNode, SetStateAction } from "react";

import { invoke } from "@tauri-apps/api/core";
import { LanguageProvider } from "@/i18n";
import { usePipelineVersions } from "@/hooks/usePipelineVersions";
import { xanCommands } from "@/data/commands";
import { PipelineStep, PipelineTab } from "@/types/xan";

/**
 * Versions on disk keep the **stored** step form (commandId only). The bug
 * this pins: `loadVersions` used to rebuild full command objects into state,
 * and the next tag/rename/delete write then leaked `description`,
 * `descriptionCn` and the whole parameter catalogue into the versions file.
 */

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

const command = xanCommands.find((cmd) => cmd.id === "filter")!;
const step: PipelineStep = {
  id: "s1",
  command,
  parameters: { expressions: "" },
  alias: "a1",
};

function makeTab(overrides: Partial<PipelineTab> = {}): PipelineTab {
  return {
    id: "t1",
    name: "T",
    createdAt: "2026-11-28 10:00:00",
    updatedAt: "2026-11-28 10:00:00",
    pipeline: [step],
    edges: [],
    versions: [],
    ...overrides,
  } as PipelineTab;
}

describe("usePipelineVersions storage shape (design 084 feedback)", () => {
  let saved: string[] = [];

  beforeEach(() => {
    saved = [];
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async (cmd: string, args?: any) => {
      if (cmd === "load_pipeline_versions")
        return saved[saved.length - 1] ?? "[]";
      if (cmd === "save_pipeline_versions") {
        saved.push(args.versions);
        return null;
      }
      return null;
    });
  });

  /** `tabs` lives in a mutable holder so rerenders see the updated state. */
  function renderVersions(initial: PipelineTab) {
    let tabs = [initial];
    const setTabs: Dispatch<SetStateAction<PipelineTab[]>> = (updater) => {
      tabs =
        typeof updater === "function"
          ? (updater as (prev: PipelineTab[]) => PipelineTab[])(tabs)
          : updater;
    };
    const { result, rerender } = renderHook(
      () => usePipelineVersions(tabs, setTabs, "t1"),
      {
        wrapper: ({ children }: { children: ReactNode }) => (
          <LanguageProvider>{children}</LanguageProvider>
        ),
      },
    );
    return {
      result,
      sync: () => rerender(),
      get tabs() {
        return tabs;
      },
    };
  }

  it("keeps descriptions out of the file across save → load → rename", async () => {
    const view = renderVersions(makeTab());

    await act(async () => {
      await view.result.current.saveVersion("first");
    });
    expect(JSON.parse(saved[0])[0].steps[0].commandId).toBe(command.id);

    // Load comes back stripped (as written); state must not balloon it.
    await act(async () => {
      await view.result.current.loadVersions();
    });
    view.sync();

    await act(async () => {
      await view.result.current.renameVersion(
        view.tabs[0]!.versions![0]!.id,
        "renamed",
      );
    });
    const written = JSON.parse(saved[saved.length - 1]);
    const text = JSON.stringify(written);
    expect(text).not.toContain("description");
    expect(text).not.toContain("descriptionCn");
    expect(written[0].steps[0].commandId).toBe(command.id);
    expect(written[0].message).toBe("renamed");
  });

  it("does not save a duplicate version right after a load", async () => {
    const view = renderVersions(makeTab());

    await act(async () => {
      await view.result.current.saveVersion("first");
    });
    const countAfterFirstSave = saved.length;

    // Loading must not turn the stored steps into a shape that snapshotsEqual
    // can no longer match against the live pipeline.
    await act(async () => {
      await view.result.current.loadVersions();
    });
    view.sync();

    await act(async () => {
      await view.result.current.saveVersion();
    });
    expect(saved.length).toBe(countAfterFirstSave);
  });

  it("restore still rebuilds runnable steps with the full command", async () => {
    const view = renderVersions(makeTab());

    await act(async () => {
      await view.result.current.saveVersion("first");
      await view.result.current.loadVersions();
    });
    view.sync();

    await act(async () => {
      await view.result.current.restoreVersion(view.tabs[0]!.versions![0]!.id);
    });

    const restored = view.tabs[0].pipeline[0] as PipelineStep;
    expect(restored.command.id).toBe(command.id);
  });
});
