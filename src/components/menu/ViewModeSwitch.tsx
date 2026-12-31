import { useLanguage } from "@/i18n";
import { cn } from "@/lib/utils";
import type { ViewMode } from "@/hooks/useViewMode";

/**
 * Table / pipeline workspace switch (design 089, restored by request).
 *
 * The title bar shows only the brand word "Easy Csv": clicking it toggles
 * between the two workspaces, the colour carries the mode, and a toast
 * announces the mode it just switched to.
 */
export function ViewModeSwitch({
  value,
  onChange,
  onNotify,
  className,
}: {
  value: ViewMode;
  onChange: (mode: ViewMode) => void;
  /** Called with the new mode's label so the shell can show a toast. */
  onNotify?: (message: string) => void;
  className?: string;
}) {
  const { t } = useLanguage();
  const label = value === "simple" ? t.simpleMode : t.advancedMode;
  const next = value === "simple" ? "advanced" : "simple";

  const handleClick = () => {
    onChange(next);
    onNotify?.(next === "simple" ? t.simpleMode : t.advancedMode);
  };

  return (
    <button
      type="button"
      onClick={handleClick}
      aria-label={`Easy Csv · ${label}`}
      className={cn(
        "h-6 rounded-md px-2 text-xs font-semibold tracking-tight transition-colors",
        value === "simple"
          ? "text-warning hover:bg-warning/10"
          : "text-primary hover:bg-primary/10",
        className,
      )}
    >
      Easy Csv
    </button>
  );
}
