import { Button } from "@/components/ui/Button";
import { ScrollArea } from "@/components/ui/ScrollArea";
import { DuckdbEditor } from "@/components/expression/DuckdbEditor";
import { useLanguage } from "@/i18n";
import type { CommandFormProps } from "@/types/dialog";
import { handleCommandSubmit, updateParam } from "./lib/helpers";

/**
 * Dedicated DuckDB SQL dialog body (design 096).
 *
 * Unlike ParamSheet, DuckDB has exactly one meaningful parameter (`sql`): the
 * command token line, "正在编辑 / --sql / 移除" card and "还能加" list are pure
 * noise for it. Keeping this on its own surface leaves a single labelled SQL
 * editor and the add/update footer.
 */
export function DuckdbCommandDialog({
  commandDialog,
  onAddCommand,
  onStepUpdate,
  setCommandDialog,
  headers = [],
  sourceTable,
  bodyMaxHeight = "calc(80vh - 108px)",
}: CommandFormProps) {
  const { t } = useLanguage();
  const sql = typeof commandDialog.params.sql === "string"
    ? commandDialog.params.sql
    : "";
  const disabled = !sql.trim();

  return (
    <div className="flex min-h-0 flex-col">
      <ScrollArea
        className="min-h-0"
        type="auto"
        hideHorizontalScrollbar
        blockContent
        viewportStyle={{ maxHeight: bodyMaxHeight }}
      >
        <div className="px-5 py-4">
          <DuckdbEditor
            value={sql}
            onChange={(next) =>
              updateParam(commandDialog, setCommandDialog, "sql", next)
            }
            columns={headers}
            sourceTable={sourceTable}
            autoFocus
          />
        </div>
      </ScrollArea>

      <div className="flex h-12 shrink-0 items-center justify-end gap-2 border-t border-border px-5">
        <Button
          type="button"
          size="sm"
          disabled={disabled}
          onClick={() =>
            handleCommandSubmit({
              commandDialog,
              onAddCommand,
              onStepUpdate,
              setCommandDialog,
            })
          }
        >
          {commandDialog.isUpdate ? t.update : t.commandAdd}
        </Button>
      </div>
    </div>
  );
}