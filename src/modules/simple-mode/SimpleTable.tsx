import React, { useMemo } from "react";

import { cn } from "@/lib/utils";
import { numericColumns } from "@/modules/results/lib/resultTable";

interface SimpleTableProps {
  headers: string[];
  rows: string[][];
  emptyLabel: string;
}

/**
 * Ledger table for the simple-mode result card (design 084 vocabulary, scaled
 * to the card): one rule under the head, hairlines between rows, no vertical
 * rules. Numbers are right aligned in tabular figures; an empty cell is a
 * short hairline instead of a blank square.
 */
export const SimpleTable = React.memo(function SimpleTable({
  headers,
  rows,
  emptyLabel,
}: SimpleTableProps) {
  const numeric = useMemo(
    () => numericColumns(rows, headers.length),
    [rows, headers.length],
  );

  if (headers.length === 0) {
    return (
      <div className="flex h-full items-center justify-center px-6 text-[11.5px] text-muted-foreground">
        {emptyLabel}
      </div>
    );
  }

  return (
    <table className="w-full border-separate border-spacing-0 text-[12px]">
      <thead>
        <tr>
          <th className="sticky left-0 top-0 z-20 h-8 w-10 bg-card px-2 text-right font-mono text-[9.5px] font-normal tabular-nums text-muted-foreground/60">
            #
          </th>
          {headers.map((header, index) => (
            <th
              key={`${header}-${index}`}
              scope="col"
              className={cn(
                "sticky top-0 z-10 h-8 whitespace-nowrap bg-card px-3 text-[10.5px] font-medium text-muted-foreground",
                numeric[index] ? "text-right" : "text-left",
              )}
              title={header}
            >
              {header}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((row, rowIndex) => (
          <tr key={rowIndex} className="group/row">
            <td className="sticky left-0 z-10 h-[34px] w-10 border-t border-border-soft bg-card px-2 text-right font-mono text-[9.5px] tabular-nums text-muted-foreground/50">
              {rowIndex + 1}
            </td>
            {headers.map((_, cellIndex) => {
              const raw = row[cellIndex] ?? "";
              const value = raw.trim();
              return (
                <td
                  key={cellIndex}
                  className={cn(
                    "h-[34px] max-w-[320px] truncate whitespace-nowrap border-t border-border-soft px-3",
                    numeric[cellIndex] &&
                      "text-right font-mono text-[11px] tabular-nums text-foreground",
                  )}
                  title={value === "" ? undefined : raw}
                >
                  {value === "" ? (
                    <span
                      className="inline-block h-px w-3 align-middle bg-foreground/25"
                      aria-hidden="true"
                    />
                  ) : (
                    raw
                  )}
                </td>
              );
            })}
          </tr>
        ))}
      </tbody>
    </table>
  );
});