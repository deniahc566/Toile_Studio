<!--
The printable 41.5° guide of the bending test (ticket 26), at true scale: the top of the box, the
front edge, the 41.5° line and a 15 cm scale. It is a child of <body> while it is mounted, hidden
on screen; for print, only it shows (the app and the dialog are hidden). Sizes are in mm (CSS mm
are true mm when the page prints at 100 %); the scale lets the person check that.
-->
<script module lang="ts">
  /** The angle of the line, degrees below the horizontal (toile_engine::measure::BENDING_ANGLE). */
  export const ANGLE = 41.5;
  /** The length of the 41.5° line, mm. */
  export const LINE_LENGTH = 150;
  /** The length of the scale, mm. */
  export const SCALE_LENGTH = 150;
</script>

<script lang="ts">
  import type { Attachment } from 'svelte/attachments';

  /** Moves the sheet to <body>, so that the print rule can hide everything else. */
  const toBody: Attachment<HTMLElement> = (node) => {
    document.body.append(node);
    return () => node.remove();
  };

  // The figure, mm: the front edge at (EDGE_X, TOP_Y).
  const WIDTH = 180;
  const HEIGHT = 140;
  const EDGE_X = 56;
  const TOP_Y = 14;
  const radians = (ANGLE * Math.PI) / 180;
  const end = [EDGE_X + LINE_LENGTH * Math.cos(radians), TOP_Y + LINE_LENGTH * Math.sin(radians)];
  const arc = 30;
  const arcEnd = [EDGE_X + arc * Math.cos(radians), TOP_Y + arc * Math.sin(radians)];
  const label = [EDGE_X + (arc + 4) * Math.cos(radians / 2), TOP_Y + (arc + 4) * Math.sin(radians / 2)];

  const ticks = Array.from({ length: SCALE_LENGTH + 1 }, (_, mm) => mm);
</script>

<div class="bending-guide" data-theme="light" data-testid="bending-guide" {@attach toBody}>
  <h1>Toile bending guide: 41.5°</h1>
  <p><strong>Print this page at 100 %.</strong> Do not use “Fit to page”.</p>
  <p>Measure the scale at the bottom. The distance from 0 to 10 must be 10 cm. If it is not 10 cm, print the page again at 100 %.</p>
  <ol>
    <li>Glue the page to thin card.</li>
    <li>Hold the card against the side of a box. Put the top line level with the top of the box.</li>
    <li>Put the corner mark at the front edge of the box.</li>
    <li>Put a strip of fabric (2.5 cm wide) on the box, next to the card. Point it across the front edge.</li>
    <li>Slowly push the strip over the edge. Stop when its tip touches the 41.5° line.</li>
    <li>Mark the strip at the edge. Measure from the mark to the tip with the scale. This is the overhang.</li>
  </ol>

  <svg
    class="figure"
    width="{WIDTH}mm"
    height="{HEIGHT}mm"
    viewBox="0 0 {WIDTH} {HEIGHT}"
    role="img"
    aria-label="The top line, the front edge and the 41.5° line"
  >
    <rect class="box" x="4" y={TOP_Y} width={EDGE_X - 4} height={HEIGHT - TOP_Y - 4} />
    <text x="8" y={TOP_Y + 10}>Side of the box</text>
    <line class="top" x1="4" y1={TOP_Y} x2={WIDTH - 4} y2={TOP_Y} />
    <text x={EDGE_X + 40} y={TOP_Y - 3}>Top of the box</text>
    <line class="edge" x1={EDGE_X} y1={TOP_Y - 8} x2={EDGE_X} y2={TOP_Y + 8} />
    <circle class="mark" cx={EDGE_X} cy={TOP_Y} r="1.2" />
    <text x={EDGE_X - 2} y={TOP_Y - 3} text-anchor="end">Front edge</text>
    <line class="angle" data-testid="angle-line" x1={EDGE_X} y1={TOP_Y} x2={end[0]} y2={end[1]} />
    <path class="thin" d="M{EDGE_X + arc} {TOP_Y} A {arc} {arc} 0 0 1 {arcEnd[0]} {arcEnd[1]}" />
    <text class="big" x={label[0]} y={label[1] + 2}>41.5°</text>
  </svg>

  <svg
    class="scale"
    data-testid="guide-scale"
    width="{SCALE_LENGTH + 10}mm"
    height="16mm"
    viewBox="-5 0 {SCALE_LENGTH + 10} 16"
    role="img"
    aria-label="A scale of 15 cm"
  >
    <line class="top" x1="0" y1="1" x2={SCALE_LENGTH} y2="1" />
    {#each ticks as mm (mm)}
      <line class="thin" x1={mm} y1="1" x2={mm} y2={mm % 10 === 0 ? 7 : mm % 5 === 0 ? 5 : 3.5} />
      {#if mm % 10 === 0}<text x={mm} y="12" text-anchor="middle">{mm / 10}</text>{/if}
    {/each}
    <text x={SCALE_LENGTH + 2} y="6">cm</text>
  </svg>
</div>

<style>
  .bending-guide {
    display: none;
    color: var(--ink);
    font-family: var(--font-sans);
    font-size: 11pt;
    line-height: 1.35;
  }
  @media print {
    .bending-guide {
      display: block;
    }
    /* While the guide is mounted, only it prints: the app and the dialog are its siblings. */
    :global(body:has(> .bending-guide) > :not(.bending-guide)) {
      display: none !important;
    }
    :global(body:has(> .bending-guide)) {
      background: none;
    }
  }
  :global {
    @page {
      margin: 12mm;
    }
  }
  h1 {
    margin: 0 0 3mm;
    font-family: var(--font-serif);
    font-size: 18pt;
    font-weight: 500;
  }
  p,
  ol {
    margin: 0 0 2mm;
  }
  ol {
    padding-left: 6mm;
  }
  svg {
    display: block;
    margin-top: 3mm;
    stroke: currentColor;
    fill: none;
    overflow: visible;
  }
  text {
    stroke: none;
    fill: currentColor;
    font-size: 3.2px;
  }
  .big {
    font-size: 5px;
    font-weight: 600;
  }
  .box {
    stroke-width: 0.25;
    stroke-dasharray: 1.5 1;
  }
  .top {
    stroke-width: 0.6;
  }
  .edge,
  .thin {
    stroke-width: 0.25;
  }
  .angle {
    stroke-width: 0.5;
  }
  .mark {
    stroke: none;
    fill: currentColor;
  }
</style>
