import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  version: string;
  tauriVersion: string;
  platform: string;
  arch: string;
  /** Release name, e.g. "Windows 11 Pro 24H2 (26100.2314)". */
  osVersion: string;
  /** WebView2 / WebKit version reported by the webview runtime. */
  webviewVersion: string;
}

const PLATFORM_LABELS: Record<string, string> = {
  windows: "Windows",
  macos: "macOS",
  linux: "Linux",
};

const ARCH_LABELS: Record<string, string> = {
  x86_64: "x64",
  aarch64: "arm64",
  x86: "x86",
  i686: "x86",
  arm: "arm",
};

export function appPlatformLabel(info: AppInfo | null): string {
  return info ? (PLATFORM_LABELS[info.platform] ?? info.platform) : "—";
}

export function appArchLabel(info: AppInfo | null): string {
  return info ? (ARCH_LABELS[info.arch] ?? info.arch) : "—";
}

// Windows ships WebView2, macOS/Linux the system WebKit. The engine name is
// the useful half: "158.0.4370.45" alone means nothing in a bug report.
export function appWebviewLine(info: AppInfo | null): string {
  if (!info?.webviewVersion) return "—";
  const engine = info.platform === "windows" ? "WebView2" : "WebKit";
  return `${engine} ${info.webviewVersion}`;
}

// The OS release already names the platform; keep the bare platform as the
// fallback for hosts that cannot report a release.
export function appSystemLine(info: AppInfo | null): string {
  if (!info) return "—";
  return `${info.osVersion || appPlatformLabel(info)} · ${appArchLabel(info)}`;
}

/** Build facts for issue reports: one fact per line, so pasting stays readable. */
export function buildAppInfoReport(info: AppInfo): string {
  return [
    `easy-csv ${info.version}`,
    `Tauri ${info.tauriVersion}`,
    appWebviewLine(info),
    appSystemLine(info),
  ].join("\n");
}

export function useAppInfo(enabled = true): AppInfo | null {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    void (async () => {
      try {
        const next = await invoke<AppInfo>("get_app_info");
        if (!cancelled) setInfo(next ?? null);
      } catch {
        // Keep the em dashes; the view still opens with what it knows.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [enabled]);

  return info;
}
