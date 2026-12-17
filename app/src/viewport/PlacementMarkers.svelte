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

  const shown = $derived(markers.filter((marker) => marker.visible));

  /** The label's font, as in the style below: 11 px IBM Plex Sans, 4 px at each side. */
  let measure: CanvasRenderingContext2D | null | undefined;
  function labelWidth(text: string, bold: boolean): number {
    measure ??= typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d');
    if (!measure) return text.length * 6.5 + 8;
    measure.font = `${bold ? 600 : 400} 11px "IBM Plex Sans", system-ui, sans-serif`;
    return Math.ceil(measure.measureText(text).width) + 10;
  }

  const labels = $derived.by(() => {
    const names = new Map(shown.map((marker) => [marker.key, placementPointName(marker.key)]));
    const boxes = layoutLabels(
      shown.map((marker) => ({ key: marker.key, x: marker.x, y: marker.y, width: labelWidth(names.get(marker.key)!, marker.key === selected) })),
      { width, height },
      selected,
    );
    return boxes.map((box) => {
      const marker = shown.find((m) => m.key === box.key)!;
      const right = box.left > marker.x;
      return { ...box, name: names.get(box.key)!, from: [marker.x, marker.y], to: [right ? box.left : box.left + box.width, box.top + box.height / 2] };
    });
  });
</script>

<div class="markers" aria-hidden="true" bind:clientWidth={width} bind:clientHeight={height}>
  <svg class="leaders" width={width} height={height}>
    {#each labels.filter((label) => label.leader) as label (label.key)}
      <line class="halo" x1={label.from[0]} y1={label.from[1]} x2={label.to[0]} y2={label.to[1]} />
      <line x1={label.from[0]} y1={label.from[1]} x2={label.to[0]} y2={label.to[1]} />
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
