import React, { useCallback, useState, useRef, useEffect } from "react";
import { createPortal } from "react-dom";
import { Handle, Position } from "reactflow";
import { X, Lock, Maximize2, Minimize2 } from "lucide-react";
import { Card } from "@/components/ui/Card";
import { Select } from "@/components/ui/Select";
import { DelimiterModeSelect } from "@/components/ui/DelimiterModeSelect";
import { ScrollArea } from "@/components/ui/ScrollArea";
import { useLanguage } from "@/i18n";
import { DelimiterMode, DelimiterSource, TabularFormat } from "@/types/xan";
import { delimiterLabel } from "@/utils/separateHistory";

const PREVIEW_ROW_LIMIT = 100;

export interface TableNodeData {
  headers: string[];
  rows: string[][];
  columnWidths: Record<number, number>;
  fileName?: string;
  onContextMenu: (col: number, x: number, y: number) => void;
  onRename: (col: number, newName: string) => void;
  onSave: () => void;
  onDelete?: () => void;
  delimiter?: string;
  delimiterMode?: DelimiterMode;
  delimiterSource?: DelimiterSource;
  delimiterConfidence?: "high" | "low" | "none";
  onDelimiterChange?: (mode: DelimiterMode) => void;
  inputFormat?: TabularFormat;
  sourceTable?: string;
  locked?: boolean;
}

export function TableNode({
  data,
  selected,
}: {
  data: TableNodeData;
  selected: boolean;
}) {
  const { t } = useLanguage();
  const {
    headers,
    rows,
    columnWidths,
    fileName,
    onContextMenu,
    onRename,
    onSave,
    onDelete,
    delimiter,
    delimiterMode,
    delimiterSource,
    delimiterConfidence,
    onDelimiterChange,
    inputFormat,
    sourceTable,
    locked,
  } = data;
  const [editingCol, setEditingCol] = useState<number | null>(null);
  const [editValue, setEditValue] = useState("");
  const [showSaveButton, setShowSaveButton] = useState(false);
  const [delimiterOpen, setDelimiterOpen] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const scrollContainerRef = useRef<HTMLDivElement>(null);

  // Delimiter badge: a compact readout that opens the shared delimiter control
  // on click. The control edits the app-wide mode, so
  // the settings page shows the very same value.
  const delimiterLocked = !!delimiterMode && delimiterMode !== "auto";
  const delimiterDotClass = delimiterLocked
    ? "bg-muted-foreground"
    : delimiterSource === "fallback" || delimiterConfidence === "low"
      ? "bg-warning"
      : "bg-success";

  const duplicateCounts = headers.reduce<Record<string, number>>((acc, h) => {
    acc[h] = (acc[h] || 0) + 1;
    return acc;
  }, {});
  const duplicateHeaders = Object.entries(duplicateCounts).filter(
    ([_, count]) => count > 1,
  );

  const handleWheel = useCallback((e: React.WheelEvent) => {
    e.stopPropagation();
  }, []);

  useEffect(() => {
    if (fullscreen) return;
    const viewport = scrollContainerRef.current?.closest(
      "[data-radix-scroll-area-viewport]",
    ) as HTMLElement | null;
    if (!viewport) return;

    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey) return;
      e.preventDefault();
      viewport.scrollLeft += e.deltaY + e.deltaX;
    };
    viewport.addEventListener("wheel", onWheel, { passive: false });
    return () => viewport.removeEventListener("wheel", onWheel);
  }, [fullscreen]);

  useEffect(() => {
    if (!fullscreen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && editingCol === null) {
        setFullscreen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [fullscreen, editingCol]);

  const handleTableMouseDown = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    e.preventDefault();
  }, []);

  const handleTableMouseMove = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
  }, []);

  const handleTableMouseUp = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
  }, []);

  /**
   * Commit a pending inline edit before starting another one. Without this,
   * switching columns through the header Select unmounts the previous input
   * and the first rename is silently lost.
   */
  const commitEdit = (col: number | null, value: string) => {
    if (col === null) return;
    const next = value.trim();
    if (next && next !== headers[col]) {
      onRename(col, next);
      setShowSaveButton(true);
    }
  };

  const handleStartEdit = (col: number, currentValue: string) => {
    // Double-clicking the input of the column already being edited must not
    // reset the typed value back to the original header.
    if (col === editingCol) return;
    commitEdit(editingCol, editValue);
    setEditingCol(col);
    setEditValue(currentValue);
    if (scrollContainerRef.current) {
      const colWidth = columnWidths[col] || 100;
      const containerWidth = scrollContainerRef.current.clientWidth;
      const targetScroll = col * colWidth - containerWidth / 2 + colWidth / 2;
      scrollContainerRef.current.scrollLeft = Math.max(0, targetScroll);
    }
  };

  const handleHeaderSelect = (colIndex: number) => {
    if (colIndex === editingCol) return;
    commitEdit(editingCol, editValue);
    setEditingCol(colIndex);
    setEditValue(headers[colIndex]);
    if (scrollContainerRef.current) {
      const colWidth = columnWidths[colIndex] || 100;
      const containerWidth = scrollContainerRef.current.clientWidth;
      const targetScroll =
        colIndex * colWidth - containerWidth / 2 + colWidth / 2;
      scrollContainerRef.current.scrollLeft = Math.max(0, targetScroll);
    }
  };

  const handleFinishEdit = () => {
    commitEdit(editingCol, editValue);
    setEditingCol(null);
    setEditValue("");
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") {
      handleFinishEdit();
    } else if (e.key === "Escape") {
      setEditingCol(null);
      setEditValue("");
    }
  };

  const renderCard = (isFullscreen: boolean) => (
    <Card
      role={isFullscreen ? "dialog" : undefined}
      aria-label={isFullscreen ? "Input Data" : undefined}
      className={
        isFullscreen
          ? "fixed inset-x-0 bottom-0 top-9 z-floating flex w-auto flex-col overflow-hidden rounded-none border-x-0 border-b-0 shadow-lg"
          : `w-[500px] overflow-hidden transition-all duration-200 ${
              selected
                ? "border-[var(--canvas-ink)] shadow-sm ring-2 ring-[var(--canvas-ink-soft)]"
                : "border-border/60 hover:border-primary/30"
            }`
      }
    >
      {/* TableNode 的双向 Handle */}
      {!isFullscreen && (
        <>
          <Handle
            type="source"
            position={Position.Right}
            id="table-right-source"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="target"
            position={Position.Left}
            id="table-left-target"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="source"
            position={Position.Left}
            id="table-left-source"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="target"
            position={Position.Right}
            id="table-right-target"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="source"
            position={Position.Top}
            id="table-top-source"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="target"
            position={Position.Top}
            id="table-top-target"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="source"
            position={Position.Bottom}
            id="table-bottom-source"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
          <Handle
            type="target"
            position={Position.Bottom}
            id="table-bottom-target"
            className="opacity-0"
            style={{ opacity: 0, pointerEvents: "none" }}
          />
        </>
      )}
      <div className="table-node-header px-2 py-1 bg-muted/50 flex items-center gap-2">
        <span className="font-semibold text-sm">Input Data</span>
        <div className="flex-1 nodrag nowheel">
          <Select
            value=""
            onChange={(value) => {
              const colIndex = headers.indexOf(value);
              if (colIndex !== -1) {
                handleHeaderSelect(colIndex);
              }
            }}
            options={headers.map((h, _i) => ({ label: h, value: h }))}
            placeholder={t.headerRename}
          />
        </div>
        {/* Non-CSV inputs (parquet / duckdb) have no delimiter: show a
            read-only format badge instead of the delimiter one. */}
        {inputFormat && inputFormat !== "csv" && (
          <span
            className="nodrag shrink-0 flex items-center h-6 px-1.5 rounded-md border bg-muted/40 text-[11px] font-medium uppercase tracking-wide text-muted-foreground"
            title={inputFormat === "duckdb" ? sourceTable : undefined}
          >
            {inputFormat === "parquet"
              ? t.inputFormatParquet
              : t.inputFormatDuckdb}
            {inputFormat === "duckdb" && sourceTable ? ` · ${sourceTable}` : ""}
          </span>
        )}
        {delimiter !== undefined && delimiter !== "" && (
          <div className="nodrag nowheel shrink-0">
            {delimiterOpen ? (
              <DelimiterModeSelect
                value={delimiterMode || "auto"}
                onChange={(value) => {
                  setDelimiterOpen(false);
                  onDelimiterChange?.(value);
                }}
                placeholder={t.csvDelimiter}
                width={150}
              />
            ) : (
              <button
                type="button"
                onClick={() => setDelimiterOpen(true)}
                className="flex items-center gap-1 h-6 px-1.5 rounded-md border bg-background hover:bg-accent transition-colors"
              >
                {delimiterLocked && (
                  <Lock className="h-3 w-3 text-muted-foreground" />
                )}
                <span className="font-mono text-xs">
                  {delimiterLabel(delimiter)}
                </span>
                <span
                  className={`w-1.5 h-1.5 rounded-full ${delimiterDotClass}`}
                />
              </button>
            )}
          </div>
        )}
        <button
          type="button"
          onClick={() => setFullscreen((value) => !value)}
          aria-label={isFullscreen ? t.exitFullscreen : t.fullscreen}
          aria-pressed={isFullscreen}
          className="nodrag w-5 h-5 rounded-md flex items-center justify-center hover:bg-primary/10 transition-colors"
        >
          {isFullscreen ? (
            <Minimize2 className="h-3 w-3" />
          ) : (
            <Maximize2 className="h-3 w-3" />
          )}
        </button>
        {!locked && (
          <button
            onClick={() => onDelete?.()}
            aria-label={t.close}
            className="nodrag w-5 h-5 rounded-md flex items-center justify-center hover:bg-primary/10 transition-colors"
          >
            <X className="h-3 w-3" />
          </button>
        )}
      </div>
      <ScrollArea
        className={
          isFullscreen
            ? "nodrag nowheel min-h-0 flex-1"
            : "nodrag nowheel cursor-default"
        }
        style={{ cursor: "default" }}
        onWheel={handleWheel}
        onMouseDown={handleTableMouseDown}
        onMouseMove={handleTableMouseMove}
        onMouseUp={handleTableMouseUp}
      >
        <div
          className={isFullscreen ? "min-w-max" : "min-w-max h-41"}
          ref={scrollContainerRef}
        >
          <table className="border-collapse">
            <colgroup>
              {headers.map((_, colIndex) => (
                <col
                  key={colIndex}
                  style={{ width: columnWidths[colIndex] || 100 }}
                />
              ))}
            </colgroup>
            <thead className="bg-muted/30 sticky top-0">
              <tr>
                {headers.map((header, colIndex) => (
                  <th
                    key={colIndex}
                    className="border border-border/30 px-2 py-1.5 text-xs font-semibold text-left truncate min-w-[100px]"
                    onContextMenu={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      onContextMenu(colIndex, e.clientX, e.clientY);
                    }}
                    onDoubleClick={() => handleStartEdit(colIndex, header)}
                  >
                    {editingCol === colIndex ? (
                      <input
                        type="text"
                        value={editValue}
                        onChange={(e) => setEditValue(e.target.value)}
                        onBlur={handleFinishEdit}
                        onKeyDown={handleKeyDown}
                        className="w-full bg-background px-1 py-0.5 text-xs border border-primary rounded"
                        autoFocus
                      />
                    ) : (
                      header
                    )}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {(isFullscreen ? rows : rows.slice(0, PREVIEW_ROW_LIMIT)).map((row, rowIndex) => (
                <tr key={rowIndex} className="hover:bg-muted/20">
                  {headers.map((_, colIndex) => (
                    <td
                      key={colIndex}
                      className="border border-border/30 px-2 py-1 text-xs truncate min-w-[100px]"
                      onContextMenu={(e) => {
                        e.preventDefault();
                        e.stopPropagation();
                        onContextMenu(colIndex, e.clientX, e.clientY);
                      }}
                    >
                      {row[colIndex] || ""}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </ScrollArea>
      {duplicateHeaders.length > 0 && (
        <div className="px-3 py-1.5 bg-warning-soft border-warning/20 text-xs text-warning">
          duplicate column:{" "}
          {duplicateHeaders
            .map(([name, count]) => `${name}(${count})`)
            .join(", ")}
        </div>
      )}
      <div className="table-node-footer flex h-7 cursor-grab select-none items-center gap-2 border-t border-border/40 px-3 active:cursor-grabbing">
        {showSaveButton && !locked ? (
          <div className="ml-auto flex min-w-0 items-center gap-2">
            <span className="shrink-0 text-[11px] text-warning">
              {t.renamePending}
            </span>
            <button
              onClick={() => {
                onSave();
                setShowSaveButton(false);
              }}
              className="nodrag h-6 shrink-0 cursor-pointer rounded-md border border-warning/40 bg-warning-soft px-2 text-[11px] font-medium text-warning transition-colors hover:bg-warning/15"
            >
              {t.saveRenameStep}
            </button>
          </div>
        ) : (
          <>
            <span className="min-w-0 truncate font-mono text-[11px] text-muted-foreground">
              {fileName || "-"}
            </span>
            <span className="ml-auto shrink-0 font-mono text-[11px] tabular-nums text-muted-foreground">
              {t.inputRowsCols
                .replace(
                  "{rows}",
                  String(
                    isFullscreen
                      ? rows.length
                      : Math.min(rows.length, PREVIEW_ROW_LIMIT),
                  ),
                )
                .replace("{cols}", String(headers.length))}
            </span>
          </>
        )}
      </div>
    </Card>
  );

  if (fullscreen) {
    return createPortal(renderCard(true), document.body);
  }
  return renderCard(false);
}
