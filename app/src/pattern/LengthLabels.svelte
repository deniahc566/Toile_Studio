<!--
The segment lengths of the selection on the 2D canvas: HTML text over the canvas (text in WebGPU
is costly, and HTML text can be read and zoomed). Rust gives the positions in CSS px
(PatternCanvas.lengthLabels, after each frame), so the labels follow the view. They take no
pointer input: the pointer goes through them to the canvas.
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import { formatLength } from '../format.js';
  import type { LengthLabel } from '../generated/toile_web.js';

  let { labels }: { labels: LengthLabel[] } = $props();
</script>

{#if labels.length > 0}
  <ul class="length-labels" aria-label={t('pattern.lengths')}>
    {#each labels as label (label.segment)}
      <li class="tl-text-data" style:transform="translate({label.x}px, {label.y}px) translate(-50%, -50%)" data-testid="length-label">
        {formatLength(label.length)}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .length-labels {
    position: absolute;
    inset: 0;
    margin: 0;
    padding: 0;
    overflow: hidden;
    list-style: none;
    pointer-events: none;
  }
  li {
    position: absolute;
    left: 0;
    top: 0;
    padding: 0 var(--space-1);
    white-space: nowrap;
    color: var(--ink);
    background: var(--canvas-bg);
    border-radius: var(--radius-xs);
  }
</style>
