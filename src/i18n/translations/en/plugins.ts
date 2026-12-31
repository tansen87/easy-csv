/** Plugin catalog & in-app install */
export const enPlugins = {
  plugins: "Plugins",
  pluginNone: "No plugins available",
  pluginInstalled: "Installed",
  pluginMissing: "Not installed",

  // Row actions
  pluginDownload: "Download",
  pluginUpdate: "Update",
  pluginUninstall: "Uninstall",
  pluginOpenFolder: "Open plugin folder",
  pluginHomepage: "Homepage",
  pluginRefresh: "Fetch the latest version",
  pluginRefreshHint: "Refresh catalog",
  pluginRetry: "Retry",

  // Progress / state
  pluginDownloading: "Downloading",
  pluginVerifying: "Verifying",
  pluginInstalling: "Installing",
  pluginChecking: "Checking",
  pluginCancel: "Cancel",
  pluginCancelling: "Cancelling…",
  pluginLoadingCatalog: "Loading the plugin catalog…",
  pluginStaleHint:
    "The network is unavailable; this is the cached catalog from an earlier fetch",

  // Sources
  pluginSourceRegistry: "Installed by the app",
  pluginSourceManual: "Added by hand",
  pluginSourcePath: "On system PATH",
  pluginUpdateAvailable: "Update available",

  // Errors
  pluginCatalogFailed: "Failed to load the plugin catalog",
  pluginInstallFailed: "Plugin install failed",
  pluginUninstallFailed: "Plugin uninstall failed",
  pluginUninstallConfirmTitle: "Uninstall this plugin ?",
  pluginUninstallConfirmDesc:
    "The executable will be deleted from the plugin folder and its commands will stop working.",
  pluginUninstallManualHint:
    "This plugin was not installed by the app; remove it with whatever put it there.",

  // Startup guidance
  pluginSetupTitle: "Missing required plugins",
  pluginSetupDesc:
    "Setting up the xan component automatically - CSV tools work as soon as it finishes. If the download fails, retry or place it in the plugin folder yourself",
  pluginSetupInstall: "Download and install",
  pluginSetupOpenFolder: "Open plugin folder",
  pluginSetupLater: "Later",
  pluginSetupInstalled: "xan is installed - every command is available now",

  // Download acceleration
  pluginPrefixTitle: "Download acceleration prefix",
  pluginPrefixDesc:
    "When GitHub is slow to reach directly, set a proxy prefix (e.g. https://ghproxy.example/)",
  pluginPrefixPlaceholder: "https://ghproxy.example/",
  pluginPrefixSave: "Save",
  pluginPrefixClear: "Clear",
  pluginPrefixSaved: "Download prefix saved",
  pluginPrefixCleared: "Download prefix cleared",
} satisfies Record<string, string>;
