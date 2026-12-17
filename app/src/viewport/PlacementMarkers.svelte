<!--
The placement points (arrangement points, ticket 14) over the 3D canvas: a dot and a label at
each point that the camera sees. The positions come from Rust (ViewportCanvas.pointMarkers); the
canvas gets the taps (the markers do not take pointer events), so a tap near a dot picks it with
a tolerance for a finger (arrange-input.ts). The inspector's Placement section does the same
with the keyboard.
-->
<script lang="ts">
  import { placementPointName } from '../i18n/i18n.svelte.js';
  import type { PointMarker } from '../generated/toile_web.js';

  let { markers }: { markers: PointMarker[] } = $props();

  const shown = $derived(markers.filter((marker) => marker.visible));
  /** The labels go away from the middle of the points, so the left and right points do not cover each other. */
  const middle = $derived(shown.reduce((sum, marker) => sum + marker.x, 0) / Math.max(shown.length, 1));
</script>

<div class="markers" aria-hidden="true">
  {#each shown as marker (marker.key)}
    <div
      class={['marker', marker.x < middle - 4 && 'left']}
      data-point={marker.key}
      style:transform="translate({marker.x - 6}px, {marker.y - 6}px)"
    >
      <span class="dot"></span>
      <span class="label">{placementPointName(marker.key)}</span>
    </div>
  {/each}
</div>

<style>
  .markers {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  /* A 12 px box centered on the point. */
  .marker {
    position: absolute;
    left: 0;
    top: 0;
    width: 12px;
    height: 12px;
  }
  .dot {
    position: absolute;
    inset: 0;
    box-sizing: border-box;
    border-radius: 50%;
    background: var(--canvas-outline);
    border: 3px solid var(--viewport-halo);
    background-clip: padding-box;
    box-shadow: 0 0 0 1px var(--viewport-halo);
  }
  .label {
    position: absolute;
    left: 16px;
    top: -3px;
    padding: 1px var(--space-1);
    font-size: 11px;
    line-height: 16px;
    white-space: nowrap;
    color: var(--ink);
    background: color-mix(in srgb, var(--surface-raised) 82%, transparent);
    border-radius: var(--radius-sm);
  }
  .left .label {
    left: auto;
    right: 16px;
  }
</style>
