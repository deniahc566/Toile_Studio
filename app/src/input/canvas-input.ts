// The DOM part of the canvas input rules (pointer-policy.svelte.ts has the rules): pen data from
// a PointerEvent, pointer capture, Safari's page gestures, and the context menu of a long press.
// The 2D pane uses them now; the 3D pane uses the same.
//
// The canvases also need the `tl-surface` class (@toile/ui): no browser pan or double-tap zoom, no
// overscroll, no text selection, no loupe or callout, no tap highlight.
import type { PenData } from './pointer-policy.svelte.js';

/** Pressure and tilt of an Apple Pencil (the mouse and fingers have default values). */
export function penData(event: PointerEvent): PenData {
  return { pressure: event.pressure, tiltX: event.tiltX, tiltY: event.tiltY };
}

/** Keeps the pointer on the canvas when it goes outside. A synthetic event (tests) has no active pointer: then nothing. */
export function capturePointer(element: Element, pointerId: number): void {
  try {
    element.setPointerCapture(pointerId);
  } catch {
    // NotFoundError: no active pointer with this ID.
  }
}

/**
 * Safari sends gesture events for a pinch (fingers or trackpad) and zooms the page unless they
 * are prevented. Prevents them on the canvas always; the pane's own gesture listeners still zoom
 * the view. Returns a function that removes the listeners.
 */
export function blockPageGestures(element: HTMLElement): () => void {
  const prevent = (event: Event) => event.preventDefault();
  const types = ['gesturestart', 'gesturechange', 'gestureend'];
  for (const type of types) element.addEventListener(type, prevent, { passive: false });
  return () => {
    for (const type of types) element.removeEventListener(type, prevent);
  };
}

/**
 * Opens the context menu of a long press at (x, y), CSS px in the canvas: a contextmenu event as
 * for a right click, so the ContextMenu around the canvas opens there. Give that ContextMenu
 * `longPress={false}`: the pointer policy is the one long press path of a canvas.
 */
export function dispatchContextMenu(element: HTMLElement, x: number, y: number): void {
  const rect = element.getBoundingClientRect();
  element.dispatchEvent(
    new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      composed: true,
      clientX: rect.left + x,
      clientY: rect.top + y,
      button: 2,
    }),
  );
}

/** The pointerType of a contextmenu event (a PointerEvent in Chrome; a MouseEvent elsewhere and for synthetic events). */
export function contextMenuPointerType(event: MouseEvent): string {
  return 'pointerType' in event && typeof event.pointerType === 'string' ? event.pointerType : '';
}
