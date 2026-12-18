import type { Attachment } from 'svelte/attachments';

/**
 * Long press for finger and Apple Pencil: after `ms` without moving more than `tolerance` px,
 * the element gets a `contextmenu` event at the press point. A context menu then opens as it
 * does for a right click. Mouse input is ignored (it has a right button). With `onpress`, that
 * runs instead of the event (the Tooltip shows itself: ticket 62).
 *
 *   <div {@attach longPress()}>…</div>
 */
export function longPress(ms = 500, tolerance = 8, onpress?: (x: number, y: number) => void): Attachment<HTMLElement> {
  return (node) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let pointerId = -1;
    let x = 0;
    let y = 0;

    const cancel = () => {
      if (timer) clearTimeout(timer);
      timer = undefined;
    };
    const down = (e: PointerEvent) => {
      if (e.pointerType === 'mouse') return;
      cancel(); // a second finger (a pinch) is not a long press
      if (!e.isPrimary) return;
      pointerId = e.pointerId;
      x = e.clientX;
      y = e.clientY;
      timer = setTimeout(() => {
        timer = undefined;
        if (onpress) onpress(x, y);
        else node.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: x, clientY: y, button: 2 }));
      }, ms);
    };
    const move = (e: PointerEvent) => {
      if (timer && e.pointerId === pointerId && Math.hypot(e.clientX - x, e.clientY - y) > tolerance) cancel();
    };

    node.addEventListener('pointerdown', down);
    node.addEventListener('pointermove', move);
    node.addEventListener('pointerup', cancel);
    node.addEventListener('pointercancel', cancel);
    return () => {
      cancel();
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', cancel);
      node.removeEventListener('pointercancel', cancel);
    };
  };
}
