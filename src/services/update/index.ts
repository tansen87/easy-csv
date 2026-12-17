/**
 * Auto-update service.
 *
 * The single place that talks to `@tauri-apps/plugin-updater` and
 * `@tauri-apps/plugin-process`, so UI code never imports them directly and the
 * "who may self-update" rule stays in one spot.
 *
 * Two sources can answer a check:
 * - `github` (default): the Tauri updater plugin against the endpoint in
 *   `src-tauri/tauri.conf.json` (`plugins.updater.endpoints`), signed manifest.
 * - `gitee`: Rust commands `check_gitee_update` / `install_gitee_update`, which
 *   read the Gitee release list and download the platform installer. The chosen
 *   source is persisted by the backend (`get_update_source` / `set_update_source`).
 */
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

/** Manual-download fallback, used whenever the in-app path can't run. */
export const RELEASES_PAGE_URL =
  "https://github.com/tansen87/easy-csv/releases/latest";

/** Gitee mirror download page (manual-download fallback for that source). */
export const GITEE_RELEASES_PAGE_URL =
  "https://gitee.com/tansen87/easy-csv/releases";

/** Which release host a check should ask. Mirrors Rust `AppConfig.update_source`. */
export type UpdateSource = "github" | "gitee";

/** Shape returned by Rust `check_gitee_update` (camelCase). */
interface GiteeUpdateInfo {
  available: boolean;
  version: string;
  currentVersion: string;
  notes: string;
  date: string | null;
  downloadUrl: string | null;
  assetName: string | null;
  pageUrl: string;
  canSelfUpdate: boolean;
}

/** Payload of the `gitee-update-progress` event emitted while downloading. */
interface GiteeInstallProgress {
  phase: "started" | "downloading" | "installing";
  downloaded: number;
  total: number | null;
}

/** Installer download target for a Gitee update. */
export interface GiteeDownload {
  url: string;
  fileName: string;
  /** False on platforms without an in-app install path. */
  canSelfUpdate: boolean;
}

/** Version of the running bundle. Display-only; checks compare against it. */
export async function getCurrentVersion(): Promise<string> {
  return getVersion();
}

/** Where the running build is installed. Mirrors Rust `InstallForm`. */
export type InstallForm =
  | "userScoped"
  | "machineScoped"
  | "appBundleUser"
  | "appBundleSystem"
  | "appImage"
  | "debOrUnpacked"
  | "unknown";

export interface InstallFormInfo {
  form: InstallForm;
  /** Whether "Download and install" may be offered. Decided in Rust. */
  canSelfUpdate: boolean;
  exePath: string | null;
}

export interface UpdateCheck {
  available: boolean;
  /** Version offered by the release manifest. */
  version: string;
  /** Version of the running bundle (same source the updater compares against). */
  currentVersion: string;
  /** Release notes (markdown). */
  notes: string;
  /** ISO-8601 date from the manifest, when present. */
  date: string | null;
}

/**
 * A completed check. `update` is the live plugin handle and is only non-null
 * when an update is actually available — pass it back to `installUpdate`.
 */
export interface UpdateSession extends UpdateCheck {
  update: Update | null;
  /** Which source answered this check. */
  source: UpdateSource;
  /** Release page for the manual-download fallback. */
  releasePageUrl: string;
  /** Gitee installer target; only present when `source === "gitee"`. */
  giteeDownload?: GiteeDownload;
}

/** Normalised download progress. */
export type UpdateProgress =
  | { phase: "started"; total: number | null }
  | { phase: "downloading"; downloaded: number; total: number | null }
  | { phase: "installing" };

/** How the build is installed; decides whether one-click update is offered. */
export async function getInstallForm(): Promise<InstallFormInfo> {
  return invoke<InstallFormInfo>("get_install_form");
}

/** The persisted update source; anything unset reads as GitHub. */
export async function getUpdateSource(): Promise<UpdateSource> {
  const stored = await invoke<string | null>("get_update_source");
  return stored === "gitee" ? "gitee" : "github";
}

/**
 * Ask the configured source for the latest release.
 *
 * Resolves with `available: false` when the build is current — that is a normal
 * outcome, not an error. Network, manifest and signature failures reject with a
 * readable message.
 */
export async function checkForUpdate(): Promise<UpdateSession> {
  const currentVersion = await getVersion();
  const source = await getUpdateSource();

  if (source === "gitee") {
    let info: GiteeUpdateInfo;
    try {
      info = await invoke<GiteeUpdateInfo>("check_gitee_update");
    } catch (error) {
      throw new Error(describeUpdateError(error));
    }
    const giteeDownload =
      info.available && info.downloadUrl && info.assetName
        ? {
            url: info.downloadUrl,
            fileName: info.assetName,
            canSelfUpdate: info.canSelfUpdate,
          }
        : undefined;
    return {
      available: info.available,
      version: info.version,
      currentVersion: info.currentVersion || currentVersion,
      notes: info.notes,
      date: info.date,
      update: null,
      source: "gitee",
      releasePageUrl: info.pageUrl || GITEE_RELEASES_PAGE_URL,
      giteeDownload,
    };
  }

  let update: Update | null;
  try {
    // An explicit timeout matters: the default has none, and a blocked GitHub
    // connection would hang the check indefinitely.
    update = await check({ timeout: 30_000 });
  } catch (error) {
    throw new Error(describeUpdateError(error));
  }

  if (!update) {
    return {
      available: false,
      version: currentVersion,
      currentVersion,
      notes: "",
      date: null,
      update: null,
      source: "github",
      releasePageUrl: RELEASES_PAGE_URL,
    };
  }

  return {
    available: true,
    version: update.version,
    currentVersion: update.currentVersion || currentVersion,
    notes: update.body ?? "",
    date: update.date ?? null,
    update,
    source: "github",
    releasePageUrl: RELEASES_PAGE_URL,
  };
}

/**
 * Download and install a previously checked update, then relaunch.
 *
 * On Windows the installer replaces the app and the plugin exits the process,
 * so the code after `downloadAndInstall` may never run there; the relaunch is
 * therefore best-effort and every other platform relies on it.
 *
 * The caller must persist user state *before* calling this — see
 * `useUpdater.install`.
 */
export async function installUpdate(
  session: UpdateSession,
  onProgress?: (progress: UpdateProgress) => void,
): Promise<void> {
  if (session.source === "gitee") {
    const download = session.giteeDownload;
    if (!download) {
      throw new Error("No Gitee installer is available for this platform");
    }
    let unlisten: UnlistenFn | null = null;
    try {
      unlisten = await listen<GiteeInstallProgress>(
        "gitee-update-progress",
        (event) => {
          if (!onProgress) return;
          const payload = event.payload;
          switch (payload.phase) {
            case "started":
              onProgress({ phase: "started", total: payload.total ?? null });
              break;
            case "downloading":
              onProgress({
                phase: "downloading",
                downloaded: payload.downloaded,
                total: payload.total ?? null,
              });
              break;
            case "installing":
              onProgress({ phase: "installing" });
              break;
          }
        },
      );
      await invoke("install_gitee_update", {
        url: download.url,
        fileName: download.fileName,
      });
    } catch (error) {
      throw new Error(describeUpdateError(error));
    } finally {
      unlisten?.();
    }
    return;
  }

  const { update } = session;
  if (!update) {
    throw new Error("No update available to install");
  }

  try {
    // Track totals locally so a percentage can be shown; the plugin reports
    // the total once (Started) and then only chunk sizes.
    let total: number | null = null;
    let downloaded = 0;
    await update.downloadAndInstall((event) => {
      if (!onProgress) return;
      switch (event.event) {
        case "Started":
          total = event.data.contentLength ?? null;
          onProgress({ phase: "started", total });
          break;
        case "Progress":
          downloaded += event.data.chunkLength;
          onProgress({ phase: "downloading", downloaded, total });
          break;
        case "Finished":
          onProgress({ phase: "installing" });
          break;
      }
    });
  } catch (error) {
    throw new Error(describeUpdateError(error));
  }
}

/** Restart into the freshly installed build. */
export async function relaunchApp(): Promise<void> {
  await relaunch();
}

/**
 * The plugin surfaces a mix of `Error`, strings and reqwest descriptions.
 * Normalise so the dialog never renders `[object Object]`.
 */
function describeUpdateError(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === "object") {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string") return message;
    try {
      return JSON.stringify(error);
    } catch {
      // fall through
    }
  }
  return String(error);
}
