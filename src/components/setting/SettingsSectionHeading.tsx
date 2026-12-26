import React from "react";

interface SettingsSectionHeadingProps {
  /** Anchor id - `sectionElementId(groupId)`. */
  id: string;
  name: string;
  /** Optional trailing content, e.g. the plugin summary. */
  children?: React.ReactNode;
}

/**
 * The heading of one settings group. With one group rendered per page this is
 * the page title: quiet, unnumbered, with a hairline carrying the eye across.
 *
 * Shared on purpose: `SettingsTabContent` renders it generically, and groups
 * that bring their own content (the plugin / shortcut panels) render it
 * themselves - so the two cannot drift apart.
 */
export function SettingsSectionHeading({
  id,
  name,
  children,
}: SettingsSectionHeadingProps) {
  return (
    <h3
      id={id}
      tabIndex={-1}
      className="flex items-center gap-2 pb-2 pl-4 text-[12px] font-medium text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
    >
      {name}
      <span aria-hidden className="h-px min-w-4 flex-1 bg-border/70" />
      {children}
    </h3>
  );
}
