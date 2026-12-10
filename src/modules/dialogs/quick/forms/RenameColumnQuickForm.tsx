import { useState } from "react";
import { Search } from "lucide-react";

import { ScrollArea } from "@/components/ui/ScrollArea";
import { cn } from "@/lib/utils";
import { useLanguage } from "@/i18n";
import { QuickActionShell } from "@/modules/dialogs/quick/QuickActionShell";
import { buildQuickCommand } from "@/modules/dialogs/quick/lib/buildQuickCommand";
import { initialDraftFor } from "@/modules/dialogs/quick/lib/initialDraft";
import { useQuickAliasLabels } from "@/modules/dialogs/quick/lib/labels";
import type {
  QuickFormProps,
  RenameColumnDraft,
} from "@/modules/dialogs/quick/types";

/** Drafts stored before design 089 rev 2 kept a single column / new name. */
interface LegacyRenameDraft extends RenameColumnDraft {
  column?: string;
  newName?: string;
}

/**
 * Guided `xan rename` (design 089): a two-column mapping table. Every source
 * header is listed once, the new name starts as a copy of it, and only the rows
 * that differ from their source become part of the step. Several columns can be
 * renamed at once.
 */
export function RenameColumnQuickForm({
  request,
  onApply,
  onAdvanced,
  onClose,
}: QuickFormProps) {
  const { t } = useLanguage();
  const labels = useQuickAliasLabels();
  const initial = initialDraftFor(request, "rename-column") as
    | LegacyRenameDraft
    | undefined;

  const headers = initial?.headers?.length ? initial.headers : request.headers;
  const initialNames = headers.map((header, index) => {
    const stored = initial?.names?.[index];
    if (stored !== undefined) return stored;
    // Legacy single-column draft: apply its one rename to the header list.
    if (initial?.column === header && initial.newName) return initial.newName;
    return header;
  });
  const [names, setNames] = useState<string[]>(initialNames);
  const [search, setSearch] = useState("");

  const setNameAt = (index: number, value: string) => {
    setNames((prev) => prev.map((name, i) => (i === index ? value : name)));
  };

  const trimmed = names.map((name) => name.trim());
  const changed = headers.map((header, index) => trimmed[index] !== header);

  const invalidRows = new Set<number>();
  trimmed.forEach((name, index) => {
    const duplicate = trimmed.some(
      (other, otherIndex) => otherIndex !== index && other === name,
    );
    if (!name || name.includes(",") || duplicate) invalidRows.add(index);
  });

  const errorText = trimmed.some((name) => !name)
    ? t.renameErrorEmpty
    : trimmed.some((name) => name.includes(","))
      ? t.renameErrorComma
      : invalidRows.size > 0
        ? t.renameErrorDuplicate
        : "";

  const draft: RenameColumnDraft = { kind: "rename-column", headers, names };
  const result = buildQuickCommand(draft, labels);
  const detail = headers
    .map((header, index) =>
      changed[index] ? `${header} → ${trimmed[index]}` : "",
    )
    .filter(Boolean)
    .join(", ");

  const focusIndex =
    !initial && request.col !== undefined && request.col < headers.length
      ? request.col
      : -1;

  // Search both sides of the mapping: find a source column or one already
  // renamed. Hidden rows keep their edited names and still go into the step.
  const query = search.trim().toLowerCase();
  const visibleRows = headers
    .map((header, index) => ({ header, index }))
    .filter(
      ({ header, index }) =>
        !query ||
        header.toLowerCase().includes(query) ||
        names[index].toLowerCase().includes(query),
    );
  const listHeight = Math.min(Math.max(visibleRows.length, 1), 6) * 32 + 8;

  return (
    <QuickActionShell
      title={t.renameColumnAction}
      anchor={request}
      width={348}
      summary={result ? { command: result.type, detail } : undefined}
      blocked={
        !result
          ? errorText
            ? t.renameBlockedInvalid
            : t.renameBlockedNoChange
          : undefined
      }
      canApply={!!result}
      editing={!!request.stepId}
      onApply={() => result && onApply(result, draft)}
      onAdvanced={() => result && onAdvanced(result)}
      onClose={onClose}
    >
      <div className="overflow-hidden rounded-md border bg-card">
        <div className="flex h-7 items-center gap-1.5 border-b px-2">
          <Search className="h-3 w-3 shrink-0 text-muted-foreground/60" />
          <input
            type="text"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder={t.sortSearchColumns}
            aria-label={t.sortSearchColumns}
            spellCheck={false}
            className="h-full w-full bg-transparent text-[11.5px] outline-none placeholder:text-muted-foreground/60"
          />
        </div>
        <div className="grid h-[26px] grid-cols-[minmax(0,1fr)_minmax(0,1fr)_40px] items-center gap-2 border-b bg-background/60 px-2 text-[10px] text-muted-foreground">
          <span className="truncate">{t.renameSourceColumn}</span>
          <span className="truncate">{t.renameTargetColumn}</span>
          <span />
        </div>
        <ScrollArea
          style={{ height: listHeight }}
          hideHorizontalScrollbar
          blockContent
        >
          <div className="py-1">
            {visibleRows.length === 0 ? (
              <span className="block px-2 py-1.5 text-[11.5px] text-muted-foreground/70">
                {t.sortNoMatches}
              </span>
            ) : (
              visibleRows.map(({ header, index }) => {
                const isChanged = changed[index];
                const invalid = invalidRows.has(index);
                return (
                  <div
                    key={`${header}-${index}`}
                    className={cn(
                      "grid h-8 grid-cols-[minmax(0,1fr)_minmax(0,1fr)_40px] items-center gap-2 px-2",
                      isChanged && "bg-primary/[0.025]",
                    )}
                  >
                    <span
                      className="truncate text-[11.5px] text-muted-foreground"
                      title={header}
                    >
                      {header}
                    </span>
                    <input
                      value={names[index]}
                      onChange={(event) => setNameAt(index, event.target.value)}
                      aria-label={`${t.renameTargetColumn} · ${header}`}
                      autoFocus={index === focusIndex}
                      spellCheck={false}
                      className={cn(
                        "h-[26px] w-full rounded-[4px] border bg-background px-1.5 text-[12px] text-foreground outline-none transition-colors placeholder:text-muted-foreground/60 focus-visible:ring-2 focus-visible:ring-ring/40",
                        invalid
                          ? "border-danger/60 bg-danger/[0.04]"
                          : isChanged
                            ? "border-primary/45 bg-primary/[0.04]"
                            : "border-border-soft",
                      )}
                    />
                    <span
                      className={cn(
                        "justify-self-start rounded-[3px] px-1 text-[9px] leading-4",
                        isChanged ? "bg-primary/10 text-primary" : "",
                      )}
                    >
                      {isChanged ? t.renameChangedBadge : ""}
                    </span>
                  </div>
                );
              })
            )}
          </div>
        </ScrollArea>
      </div>

      {errorText && (
        <p className="text-[10px] leading-4 text-danger">{errorText}</p>
      )}
    </QuickActionShell>
  );
}