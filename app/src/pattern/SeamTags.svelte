<!--
The seam tags on the 2D canvas (ticket 10): a chip "S1" at the middle of each side of a seam,
inside the piece, outlined in the seam color (--seam-1 … --seam-8). When the two sides are not
equal, the tag shows the difference ("S2 Δ 3.4 mm") with a status-danger outline. Rust gives the
positions in CSS px (PatternCanvas.seamTags, after each frame) and the direction into the piece:
the chip goes on that side of its position, so a long tag does not cover the edge. The mirror of a
seam between two folded pieces (ticket 36) has its own two tags, the same text, on the other half of
each piece. The tags take no pointer input.
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import { formatLength } from '../format.js';
  import type { SeamSnapshot, SeamTag } from '../generated/toile_web.js';

  let { tags, seams, selected }: { tags: SeamTag[]; seams: SeamSnapshot[]; selected: number[] } = $props();

  const byId = $derived(new Map(seams.map((seam) => [seam.id, seam])));
  const shown = $derived(tags.flatMap((tag) => {
    const seam = byId.get(tag.seam);
    return seam ? [{ tag, seam }] : [];
  }));
</script>

{#if shown.length > 0}
  <ul class="seam-tags" aria-label={t('pattern.seamTags')}>
    {#each shown as { tag, seam } (`${tag.seam}-${tag.side}-${tag.mirror}`)}
      <li
        class="tl-text-data-strong"
        class:unequal={seam.unequal}
        class:selected={selected.includes(seam.id)}
        style:--tag-color="var(--seam-{seam.color + 1})"
        style:transform="translate({tag.x}px, {tag.y}px) translate({50 * tag.nx - 50}%, {50 * tag.ny - 50}%)"
        data-testid="seam-tag"
        data-seam={seam.id}
        data-side={tag.side}
        data-mirror={tag.mirror}
      >
        {seam.tag}{#if seam.unequal}&nbsp;Δ {formatLength(seam.difference)}{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .seam-tags {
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
    border: var(--stroke-outline) solid var(--tag-color);
    border-radius: var(--radius-xs);
  }
  li.unequal {
    border-color: var(--status-danger);
  }
  li.selected {
    outline: var(--stroke-outline) solid var(--selection-line);
    outline-offset: 1px;
  }
</style>
