// One scrub of a number field (a drag on its label) is one undo step, in every panel: the edits
// that the field sends on the way are one gesture.
import type { EngineStore } from './engine.svelte.js';

export function scrubGesture(engine: EngineStore, event: PointerEvent): void {
  if (event.button !== 0 || !engine.snapshot?.project) return;
  if (!(event.target as Element).closest?.('.tl-num__scrub')) return;
  engine.tryDispatch({ type: 'beginGesture' });
  const end = () => {
    window.removeEventListener('pointerup', end);
    window.removeEventListener('pointercancel', end);
    engine.tryDispatch({ type: 'commitGesture' });
  };
  window.addEventListener('pointerup', end);
  window.addEventListener('pointercancel', end);
}
