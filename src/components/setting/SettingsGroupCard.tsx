import React from "react";

interface SettingsGroupCardProps {
  children: React.ReactNode;
}

/**
 * The quiet surface that holds one group's rows. No nested border: the group
 * heading plus row hairlines already carry the structure inside the settings
 * page, so the list reads as one continuous sheet.
 *
 * The last row drops its own bottom border so it does not double with the
 * surface edge. Rows carry their own 16px inset (see `SettingsRow`), so the
 * wrapper adds no padding.
 */
export function SettingsGroupCard({ children }: SettingsGroupCardProps) {
  return (
    <div className="overflow-hidden rounded-lg bg-card">
      <div className="[&>*:last-child]:border-b-0">{children}</div>
    </div>
  );
}
