<!--
A detail dragged from the library over the 3D garment (v2 ticket 08): the places where it fits
(its kind's attach edges on the design, ViewportView.places()) light up, and the nearest one more
when the pointer is near it. A drop near a place puts the detail there (one undo step); a drop
anywhere else, or Esc, changes nothing. The detail's drawing follows the pointer.
-->
<script lang="ts">
  import { detailName, setDetail } from '../design/design.js';
  import type { Command, DesignSnapshot, GarmentPlace } from '../generated/toile_web.js';
  import type { DetailDrag } from '../studio/detail-drag.svelte.js';
  import DetailGlyph from '../studio/library/DetailGlyph.svelte';
  import { nearestPlace, visibleRuns } from './places.js';
  import type { ViewportView } from './viewport-view.svelte.js';

  interface Props {
    drag: DetailDrag;
    view: ViewportView;
    design: DesignSnapshot | null;
    dispatch: (command: Command) => unknown;
  }
  let { drag, view, design, dispatch }: Props = $props();

  let root: HTMLElement | undefined = $state();

  /** The places of the dragged detail's kind, as the last frame has the cloth. */
  let places: GarmentPlace[] = $state.raw([]);
  const kind = $derived(drag.current?.kind ?? null);
  $effect(() => {
    void view.handles; // a new frame: the cloth or the camera moved
    places = kind === null || !design?.live ? [] : view.places().filter((p) => p.design === design.id && p.kind === kind);
  });

  /** The pointer on the view, or null outside it. */
  function local(point: { x: number; y: number }): { x: number; y: number } | null {
    const box = root?.getBoundingClientRect();
    if (!box || point.x < box.left || point.x > box.right || point.y < box.top || point.y > box.bottom) return null;
    return { x: point.x - box.left, y: point.y - box.top };
  }

  const at = $derived(drag.current ? local(drag.current) : null);
  const near = $derived(at ? nearestPlace(places, at) : null);

  $effect(() => {
    drag.ondrop = (dropped) => {
      const point = local(dropped);
      const attach = design?.attach.find((a) => a.kind === dropped.kind);
      if (!design?.live || !attach || !point || !attach.offered.includes(dropped.detail) || !nearestPlace(places, point)) return;
      if (attach.detail !== dropped.detail) dispatch(setDetail(design, dropped.kind, dropped.detail));
    };
    return () => {
      drag.ondrop = null;
    };
  });

  const points = (run: [number, number][]) => run.map(([x, y]) => `${x},${y}`).join(' ');
</script>

<div class="places" bind:this={root}>
  {#if drag.current}
    <svg class="lines" data-testid="detail-places" data-near={near ? '' : undefined}>
      {#each places as place (place)}
        {#each visibleRuns(place.line) as run (run)}
          <polyline class="halo" points={points(run)} />
          <polyline class={['lit', near && 'near']} data-place={place.kind} points={points(run)} />
        {/each}
      {/each}
    </svg>
    <div class="ghost" aria-hidden="true" style:transform="translate({drag.current.x + 12}px, {drag.current.y + 12}px)">
      <span class="glyph"><DetailGlyph id={drag.current.detail} /></span>
      <span>{detailName(drag.current.detail)}</span>
    </div>
  {/if}
</div>

<style>
  .places {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .lines {
    width: 100%;
    height: 100%;
    overflow: hidden;
  }
  polyline {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .halo {
    stroke: var(--viewport-halo);
    stroke-width: 9;
  }
  .lit {
    stroke: var(--viewport-selection);
    stroke-width: 3;
  }
  .near {
    stroke-width: 6;
  }
  .ghost {
    position: fixed;
    top: 0;
    left: 0;
    z-index: 100;
    display: grid;
    justify-items: center;
    gap: var(--space-1);
    width: 96px;
    padding: var(--space-2);
    font-size: var(--tl-label);
    color: var(--ink);
    background: var(--surface-raised);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-pop);
  }
  .glyph {
    display: block;
    width: 64px;
    aspect-ratio: 6 / 5;
  }
</style>
