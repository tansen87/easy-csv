import { useLayoutEffect, useRef, useState } from "react";

import { useLanguage } from "@/i18n";
import { cn } from "@/lib/utils";
import type { ViewMode } from "@/hooks/useViewMode";

const MODES: ViewMode[] = ["simple", "advanced"];

/**
 * Simple / advanced workspace switch (design 089).
 *
 * The look is the original menu-bar switch: a 24px track, a white pill with a
 * hairline border, 10.5px labels. Only the movement changed — the pill is a
 * single thumb that slides between the labels with the same transform-only,
 * 200ms `ease-out` animation as the settings language picker (design 040).
 *
 * The labels are measured so the two halves stay equal and the thumb always
 * lands on a whole label, in either language.
 */
export function ViewModeSwitch({
  value,
  onChange,
  className,
}: {
  value: ViewMode;
  onChange: (mode: ViewMode) => void;
  className?: string;
}) {
  const { t } = useLanguage();
  const index = value === "advanced" ? 1 : 0;
  const labelRefs = useRef<Array<HTMLSpanElement | null>>([]);
  /** Width of one half: the widest label plus its padding and pill border. */
  const [segment, setSegment] = useState(0);

  useLayoutEffect(() => {
    const widest = Math.max(
      0,
      ...labelRefs.current.map((node) => node?.offsetWidth ?? 0),
    );
    const next = widest + 18; // 8px padding + 1px pill border on each side
    setSegment((prev) => (prev === next ? prev : next));
  }, [t.simpleMode, t.advancedMode]);

  const step = segment + 2; // gap-0.5 between the two halves

  return (
    <div
      role="tablist"
      aria-label={`${t.simpleMode} / ${t.advancedMode}`}
      className={cn(
        "relative flex items-center gap-0.5 rounded-md bg-foreground/5 p-0.5",
        className,
      )}
    >
      <span
        aria-hidden="true"
        className="absolute left-0.5 top-0.5 h-5 rounded border border-border bg-card shadow-[0_1px_1px_rgba(0,0,0,0.05)] transition-transform duration-200 ease-out"
        style={{
          width: segment,
          transform: `translateX(${index * step}px)`,
        }}
      />
      {MODES.map((mode, modeIndex) => (
        <button
          key={mode}
          type="button"
          role="tab"
          aria-selected={value === mode}
          onClick={() => onChange(mode)}
          style={{ width: segment || undefined }}
          className={cn(
            "relative z-10 h-5 rounded px-2 text-[10.5px] leading-5 transition-colors",
            value === mode
              ? "font-medium text-foreground"
              : "text-muted-foreground hover:text-foreground",
          )}
        >
          <span
            ref={(node) => {
              labelRefs.current[modeIndex] = node;
            }}
            className="whitespace-nowrap"
          >
            {mode === "simple" ? t.simpleMode : t.advancedMode}
          </span>
        </button>
      ))}
    </div>
  );
}