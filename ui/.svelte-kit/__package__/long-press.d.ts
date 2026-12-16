import type { Attachment } from 'svelte/attachments';
/**
 * Long press for finger and Apple Pencil: after `ms` without moving more than `tolerance` px,
 * the element gets a `contextmenu` event at the press point. A context menu then opens as it
 * does for a right click. Mouse input is ignored (it has a right button).
 *
 *   <div {@attach longPress()}>…</div>
 */
export declare function longPress(ms?: number, tolerance?: number): Attachment<HTMLElement>;
