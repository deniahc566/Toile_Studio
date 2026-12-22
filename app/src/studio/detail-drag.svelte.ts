// The drag of a detail from the library onto the 3D garment (v2 ticket 08): the Details tab moves
// it (the pointer), the 3D view lights the places where it fits and takes the drop
// (viewport/DetailPlaces.svelte).

export interface DraggedDetail {
  detail: string;
  /** The kind of attach point it goes to. */
  kind: string;
  /** The pointer, CSS px of the window. */
  x: number;
  y: number;
}

export class DetailDrag {
  current: DraggedDetail | null = $state.raw(null);
  /** Takes the drop; set by the 3D view. A drop that it does not take changes nothing. */
  ondrop: ((dropped: DraggedDetail) => void) | null = null;

  move(dragged: DraggedDetail): void {
    this.current = dragged;
  }

  drop(x: number, y: number): void {
    const dragged = this.current;
    this.current = null;
    if (dragged) this.ondrop?.({ ...dragged, x, y });
  }

  cancel(): void {
    this.current = null;
  }
}
