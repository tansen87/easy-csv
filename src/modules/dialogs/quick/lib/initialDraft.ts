import type { QuickActionRequest } from "@/types/dialog";
import type { QuickDraft } from "@/modules/dialogs/quick/types";

/**
 * Return `request.initialDraft` when it belongs to the form being opened.
 * Simple-mode editing stores the guided draft on the step; a row click feeds
 * it back here so the friendly form reopens with the user's values.
 */
export function initialDraftFor<K extends QuickDraft["kind"]>(
  request: QuickActionRequest,
  kind: K,
): Extract<QuickDraft, { kind: K }> | undefined {
  const draft = request.initialDraft as QuickDraft | undefined;
  if (!draft || draft.kind !== kind) return undefined;
  return draft as Extract<QuickDraft, { kind: K }>;
}