import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { LanguageProvider } from "@/i18n";
import { translations } from "@/i18n/translations";
import {
  EmptyState,
  type EmptyStateTasks,
  type RecentFile,
  type RecentFlow,
} from "@/modules/data-preview/EmptyState";

const t = translations.en;

const RECENT_FILES: RecentFile[] = Array.from({ length: 6 }, (_, index) => ({
  path: `D:/work/file-${index + 1}.csv`,
  name: `file-${index + 1}.csv`,
  openedAt: `2026-11-0${index + 1} 14:32:00`,
}));

function renderEmptyState(
  recentFiles: RecentFile[] = [],
  tasks: EmptyStateTasks = {},
  recentFlows: RecentFlow[] = [],
  onOpenFlow = vi.fn(),
) {
  const onOpenFile = vi.fn();
  const onImportPipeline = vi.fn();
  const onLoadDemo = vi.fn();
  const onOpenUrl = vi.fn();
  const onOpenRecentFile = vi.fn();

  const utils = render(
    <LanguageProvider>
      <EmptyState
        onOpenFile={onOpenFile}
        onImportPipeline={onImportPipeline}
        onLoadDemo={onLoadDemo}
        onOpenUrl={onOpenUrl}
        recentFiles={recentFiles}
        onOpenRecentFile={onOpenRecentFile}
        recentFlows={recentFlows}
        onOpenFlow={onOpenFlow}
        tasks={tasks}
      />
    </LanguageProvider>,
  );

  return {
    ...utils,
    onOpenFile,
    onImportPipeline,
    onLoadDemo,
    onOpenUrl,
    onOpenRecentFile,
    onOpenFlow,
  };
}

describe("EmptyState (design 097 §5.2)", () => {
  it("leads with the drop zone and the two primary actions", () => {
    renderEmptyState();

    expect(screen.getByText(t.emptyTitle)).toBeTruthy();
    expect(screen.getByText(t.emptySubtitle)).toBeTruthy();
    expect(screen.getByText(t.emptyDropHint)).toBeTruthy();
    expect(screen.getByRole("button", { name: t.openFile })).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t.onboardingSeeExample }),
    ).toBeTruthy();
  });

  it("wires open, sample, import and GitHub entries", () => {
    const handlers = renderEmptyState();

    fireEvent.click(screen.getByRole("button", { name: t.openFile }));
    expect(handlers.onOpenFile).toHaveBeenCalledTimes(1);

    fireEvent.click(
      screen.getByRole("button", { name: t.onboardingSeeExample }),
    );
    expect(handlers.onLoadDemo).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: t.emptyImportFlow }));
    expect(handlers.onImportPipeline).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: t.starOnGitHub }));
    expect(handlers.onOpenUrl).toHaveBeenCalledWith(
      "https://github.com/tansen87/easy-csv",
    );
  });

  it("renders only task cards that have a real handler and calls them", () => {
    const mergeCsv = vi.fn();
    const diffCsv = vi.fn();
    renderEmptyState([], { mergeCsv, diffCsv });

    expect(screen.getByRole("button", { name: new RegExp(t.emptyTaskMerge) }))
      .toBeTruthy();
    expect(screen.getByRole("button", { name: new RegExp(t.emptyTaskDiff) }))
      .toBeTruthy();
    // No handler wired -> no dead card.
    expect(screen.queryByRole("button", { name: new RegExp(t.emptyTaskSplitBadRows) }))
      .toBeNull();

    fireEvent.click(screen.getByRole("button", { name: new RegExp(t.emptyTaskMerge) }));
    expect(mergeCsv).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: new RegExp(t.emptyTaskDiff) }));
    expect(diffCsv).toHaveBeenCalledTimes(1);
  });

  it("omits the sample table preview from the empty state", () => {
    const { container } = renderEmptyState();

    expect(container.textContent).not.toContain("14,447.65");
    expect(screen.queryByText(t.emptySampleCaption)).toBeNull();
    expect(screen.getByRole("heading", { name: t.emptyTitle })).toBeTruthy();

    for (const command of ["search", "dedup", "groupby"]) {
      expect(container.textContent).not.toContain(command);
    }
  });

  it("numbers recent files and keeps at most five", () => {
    const { container } = renderEmptyState(RECENT_FILES);

    expect(screen.getByText(t.recentFiles)).toBeTruthy();
    const rows = container.querySelectorAll("button.grid");
    expect(rows.length).toBe(5);

    expect(rows[0].textContent).toContain("file-1.csv");
    expect(rows[0].textContent).toContain("11-01 14:32");
    expect(rows[4].textContent).toContain("file-5.csv");
    expect(container.textContent).not.toContain("file-6.csv");
  });

  it("hides the recent block when there are no files", () => {
    const { container } = renderEmptyState();

    expect(screen.queryByText(t.recentFiles)).toBeNull();
    expect(container.querySelectorAll("button.grid").length).toBe(0);
  });

  it("lists recent flows and applies one on click", () => {
    const flows: RecentFlow[] = [
      { id: "f1", name: "去重并筛选金额", updated: "2026-12-30 09:10:00", stepCount: 2 },
    ];
    const { onOpenFlow } = renderEmptyState([], {}, flows);

    expect(screen.getByText(t.emptyRecentFlows)).toBeTruthy();
    const flowButton = screen.getByRole("button", { name: /去重并筛选金额/ });
    expect(flowButton.textContent).toContain("2");
    fireEvent.click(flowButton);
    expect(onOpenFlow).toHaveBeenCalledWith("f1");
  });

  it("does not render the examples section", () => {
    renderEmptyState();
    expect(screen.queryByText(t.emptyExamplesTitle)).toBeNull();
  });
});
