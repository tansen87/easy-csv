import { describe, it, expect, vi, beforeEach } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { check } from "@tauri-apps/plugin-updater";
import { listen } from "@tauri-apps/api/event";

import {
  checkForUpdate,
  getUpdateSource,
  installUpdate,
  type UpdateSession,
} from "@/services/update";

vi.mock("@tauri-apps/api/app", () => ({
  getVersion: vi.fn(async () => "0.8.7"),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));
vi.mock("@tauri-apps/plugin-updater", () => ({
  check: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: vi.fn(async () => {}),
}));

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  vi.clearAllMocks();
});

describe("update source selection", () => {
  it("defaults to GitHub when nothing is stored", async () => {
    invokeMock.mockResolvedValueOnce(null);
    await expect(getUpdateSource()).resolves.toBe("github");
  });

  it("reads the persisted Gitee source", async () => {
    invokeMock.mockResolvedValueOnce("gitee");
    await expect(getUpdateSource()).resolves.toBe("gitee");
  });

  it("checks Gitee through the backend command, not the GitHub plugin", async () => {
    invokeMock
      .mockResolvedValueOnce("gitee")
      .mockResolvedValueOnce({
        available: true,
        version: "0.9.0",
        currentVersion: "0.8.7",
        notes: "fixes",
        date: "2026-12-16T10:00:00+08:00",
        downloadUrl:
          "https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/EasyCsv_0.9.0_x64-setup.exe",
        assetName: "EasyCsv_0.9.0_x64-setup.exe",
        pageUrl: "https://gitee.com/tansen87/easy-csv/releases",
        canSelfUpdate: true,
      });

    const session = await checkForUpdate();

    expect(vi.mocked(check)).not.toHaveBeenCalled();
    expect(invokeMock).toHaveBeenCalledWith("check_gitee_update");
    expect(session.source).toBe("gitee");
    expect(session.available).toBe(true);
    expect(session.version).toBe("0.9.0");
    expect(session.update).toBeNull();
    expect(session.giteeDownload).toEqual({
      url: "https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/EasyCsv_0.9.0_x64-setup.exe",
      fileName: "EasyCsv_0.9.0_x64-setup.exe",
      canSelfUpdate: true,
    });
  });

  it("keeps GitHub as the default path", async () => {
    invokeMock.mockResolvedValueOnce("github");
    vi.mocked(check).mockResolvedValueOnce(null);

    const session = await checkForUpdate();

    expect(vi.mocked(check)).toHaveBeenCalledWith({ timeout: 30_000 });
    expect(session.source).toBe("github");
    expect(session.available).toBe(false);
    expect(session.version).toBe("0.8.7");
  });
});

describe("installing a Gitee update", () => {
  it("hands the installer URL to the backend after subscribing to progress", async () => {
    const unlisten = vi.fn();
    vi.mocked(listen).mockResolvedValueOnce(unlisten);
    invokeMock.mockResolvedValueOnce(undefined);

    const session: UpdateSession = {
      available: true,
      version: "0.9.0",
      currentVersion: "0.8.7",
      notes: "",
      date: null,
      update: null,
      source: "gitee",
      releasePageUrl: "https://gitee.com/tansen87/easy-csv/releases",
      giteeDownload: {
        url: "https://gitee.com/tansen87/easy-csv/releases/download/v0.9.0/EasyCsv_0.9.0_x64-setup.exe",
        fileName: "EasyCsv_0.9.0_x64-setup.exe",
        canSelfUpdate: true,
      },
    };

    await installUpdate(session, vi.fn());

    expect(vi.mocked(listen)).toHaveBeenCalledWith(
      "gitee-update-progress",
      expect.any(Function),
    );
    expect(invokeMock).toHaveBeenCalledWith("install_gitee_update", {
      url: session.giteeDownload!.url,
      fileName: "EasyCsv_0.9.0_x64-setup.exe",
    });
    expect(unlisten).toHaveBeenCalled();
  });

  it("surfaces the backend's refusal as a readable error", async () => {
    vi.mocked(listen).mockResolvedValueOnce(vi.fn());
    invokeMock.mockRejectedValueOnce("refusing to download an update from a host other than Gitee");

    const session: UpdateSession = {
      available: true,
      version: "0.9.0",
      currentVersion: "0.8.7",
      notes: "",
      date: null,
      update: null,
      source: "gitee",
      releasePageUrl: "https://gitee.com/tansen87/easy-csv/releases",
      giteeDownload: {
        url: "https://example.com/evil.exe",
        fileName: "evil.exe",
        canSelfUpdate: true,
      },
    };

    await expect(installUpdate(session)).rejects.toThrow(
      "refusing to download an update from a host other than Gitee",
    );
  });
});