import { useCallback, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ExecutionHistoryEntry, ExecutionHistoryInput } from "@/types/xan";

/** Default retention: 50 records (settings offer 20 / 50 / 100). */
export const DEFAULT_EXECUTION_HISTORY_LIMIT = 50;

/** F6: persisted execution history access (SQLite via Tauri commands). */
export function useExecutionHistory(
  limit: number = DEFAULT_EXECUTION_HISTORY_LIMIT,
) {
  const [history, setHistory] = useState<ExecutionHistoryEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const loadHistory = useCallback(async () => {
    setLoading(true);
    try {
      const content = await invoke<string>("load_execution_history", {
        limit,
      });
      setHistory(JSON.parse(content));
    } catch (error) {
      console.error("Failed to load execution history:", error);
      setHistory([]);
    } finally {
      setLoading(false);
    }
  }, [limit]);

  const saveEntry = useCallback(async (entry: ExecutionHistoryInput) => {
    try {
      await invoke("save_execution_history", {
        entry: JSON.stringify(entry),
      });
    } catch (error) {
      console.error("Failed to save execution history:", error);
    }
  }, []);

  const clearHistory = useCallback(async () => {
    try {
      await invoke("clear_execution_history");
      setHistory([]);
    } catch (error) {
      console.error("Failed to clear execution history:", error);
      throw error;
    }
  }, []);

  return { history, loading, loadHistory, saveEntry, clearHistory };
}
