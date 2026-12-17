// An error with a message for the user, in the one form that the app reads (ticket 39): the form
// that the engine throws (crates/web `message_error`): `key` and `values` for the app's catalogs;
// its `message` is the key, for the console. The storage throws these too; `errorText` and `keyOf`
// (i18n.svelte.ts) read them.
import type { EngineMessage } from './generated/toile_web.js';

/** An `Error` with the message `key` (a key of the catalogs) and its `values`. */
export function messageError(key: string, values: EngineMessage['values'] = {}): Error & EngineMessage {
  return Object.assign(new Error(key), { key, values });
}
