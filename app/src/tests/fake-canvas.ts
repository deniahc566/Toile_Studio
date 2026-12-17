// Test helpers for the 2D tools (ticket 43): the buttons of the draft overlay and a press on one.
import type { DraftAction, Tools } from '../pattern/tools.svelte.js';

/** The ids of the overlay's buttons now (the enabled actions of the open draft), or null without one. */
export function overlayButtons(tools: Tools): DraftAction['id'][] | null {
  const draft = tools.activeDraft;
  return draft?.open ? draft.actions.filter((action) => action.enabled).map((action) => action.id) : null;
}

/** Presses a button of the overlay. False if it is not there. */
export function press(tools: Tools, id: DraftAction['id']): boolean {
  const action = tools.activeDraft?.actions.find((a) => a.id === id && a.enabled);
  action?.run();
  return action !== undefined;
}
