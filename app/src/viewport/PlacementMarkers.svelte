<!--
The placement points (arrangement points, ticket 14) over the 3D canvas: a dot at each point that
the camera sees, and its name. The positions come from Rust (ViewportCanvas.pointMarkers); the
canvas gets the taps (the markers do not take pointer events), so a tap near a dot picks it with
a tolerance for a finger (arrange-input.ts). The inspector's Placement section does the same
with the keyboard.
Ticket 62: the names never cover each other and stay inside the pane (marker-labels.ts: beside
the dot, else moved up or down with a leader line, else not shown); the selected piece's point is
placed first and in bold; a narrow pane shows the dots and that name only.
-->
<script lang="ts">
  import { placementPointName } from '../i18n/i18n.svelte.js';
  import type { PointMarker } from '../generated/toile_web.js';
  import { LABEL_HEIGHT, layoutLabels } from './marker-labels.js';

  interface Props {
    markers: PointMarker[];
    /** The placement point of the selected piece, or null. */
    selected?: string | null;
  }
  let { markers, selected = null }: Props = $props();

  let width = $state(0);
  let height = $state(0);
  let root: HTMLElement | undefined = $state();

  const shown = $derived(markers.filter((marker) => marker.visible));

  /** The widths of the names (the label's font: 11 px of the UI font, 4 px at each side, 1 px spare), by weight and text. */
  const widths = new Map<string, number>();
  let measure: CanvasRenderingContext2D | null | undefined;
  function labelWidth(text: string, bold: boolean): number {
    const key = `${bold ? 600 : 400} ${text}`;
    let width = widths.get(key);
    if (width === undefined) {
      measure ??= root ? document.createElement('canvas').getContext('2d') : null;
      if (measure && root) {
        measure.font = `${bold ? 600 : 400} 11px ${getComputedStyle(root).getPropertyValue('--font-sans')}`;
        width = Math.ceil(measure.measureText(text).width) + 10;
        widths.set(key, width);
      } else {
        width = text.length * 6.5 + 8;
      }
    }
    return width;
  }

  const labels = $derived(
    layoutLabels(
      shown.map((marker) => {
        const name = placementPointName(marker.key);
        return { key: marker.key, x: marker.x, y: marker.y, name, width: labelWidth(name, marker.key === selected) };
      }),
      { width, height },
      selected,
    ),
  );
</script>

<div class="markers" aria-hidden="true" bind:this={root} bind:clientWidth={width} bind:clientHeight={height}>
  <svg class="leaders" {width} {height}>
    {#each labels as label (label.key)}
      {#if label.leader}
        {@const [[x1, y1], [x2, y2]] = [label.leader.from, label.leader.to]}
        <line class="halo" {x1} {y1} {x2} {y2} />
        <line {x1} {y1} {x2} {y2} />
      {/if}
    {/each}
  </svg>
  {#each shown as marker (marker.key)}
    <div class={['marker', marker.key === selected && 'selected']} data-point={marker.key} style:transform="translate({marker.x - 6}px, {marker.y - 6}px)">
      <span class="dot"></span>
    </div>
  {/each}
  {#each labels as label (label.key)}
    <span
      class={['label', label.key === selected && 'selected']}
      data-label-for={label.key}
      style:transform="translate({label.left}px, {label.top}px)"
      style:width="{label.width}px"
      style:height="{LABEL_HEIGHT}px">{label.name}</span
    >
  {/each}
</div>

<style>
  .markers {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .leaders {
    position: absolute;
    inset: 0;
  }
  .leaders line {
    stroke: var(--canvas-outline);
    stroke-width: 1;
  }
  .leaders line.halo {
    stroke: var(--viewport-halo);
    stroke-width: 3;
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
  .selected .dot {
    background: var(--viewport-selection);
  }
  .label {
    position: absolute;
    left: 0;
    top: 0;
    box-sizing: border-box;
    padding: 1px var(--space-1);
    font-size: 11px;
    line-height: 16px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ink);
    background: color-mix(in srgb, var(--surface-raised) 88%, transparent);
    border-radius: var(--radius-sm);
  }
  .label.selected {
    font-weight: 600;
  }
</style>
