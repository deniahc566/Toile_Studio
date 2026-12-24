<!--
The tags of the internal lines with a fold angle on the 2D canvas (v2 ticket 23): a chip at the
line ("Fold 90°, right side"), so the dashed line says how far it folds and which
way. A folded piece has a tag on each half (a quarter along the line, clear of the length label of a
selected segment). Rust gives the positions in CSS px
(PatternCanvas.foldTags, after each frame). The tags take no pointer input.
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import type { FoldTag } from '../generated/toile_web.js';
  import { foldDegrees } from './fold-degrees.js';

  let { tags }: { tags: FoldTag[] } = $props();
</script>

{#if tags.length > 0}
  <ul class="fold-tags" aria-label={t('foldAngle.tags')}>
    {#each tags as tag (`${tag.line}-${tag.mirrored}`)}
      <li class="tl-text-data-strong" style:transform="translate({tag.x}px, {tag.y}px) translate(-50%, -50%)" data-testid="fold-tag">
        {t(tag.angle > 0 ? 'foldAngle.tagRight' : 'foldAngle.tagWrong', { angle: foldDegrees(tag.angle) })}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .fold-tags {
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
    border: var(--stroke-detail) solid var(--canvas-internal);
    border-radius: var(--radius-xs);
  }
</style>
