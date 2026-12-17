<!--
The seam allowance of one selected outline segment (ticket 07), in the Segment section of the
inspector: the piece's width, or a width of its own for this segment (mm). "Use piece value" gives
it the piece's width again. A segment of an internal line, and the fold line of a folded piece,
have no allowance: no field.
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import { Button, NumberField, Prop } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { PointId } from '../generated/toile_web.js';
  import { MAX_ALLOWANCE, segmentAllowance } from './allowance.js';

  let { editor, segment }: { editor: Editor; segment: PointId } = $props();

  const allowance = $derived(segmentAllowance(editor, segment));
</script>

{#if allowance}
  <Prop label={t('allowance.title')}>
    <NumberField
      aria-label={t('allowance.segmentLabel')}
      unit="mm"
      min={0}
      max={MAX_ALLOWANCE}
      step={1}
      precision={1}
      bind:value={() => allowance?.width ?? 0, (width) => editor.setSegmentAllowance([segment], width)}
    />
  </Prop>
  <div class="source">
    {#if allowance.own}
      <span class="tl-muted">{t('allowance.own')}</span>
      <Button variant="ghost" onclick={() => editor.setSegmentAllowance([segment], null)}>{t('allowance.usePiece')}</Button>
    {:else}
      <span class="tl-muted">{t('allowance.piece')}</span>
    {/if}
  </div>
{/if}

<style>
  .source {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
</style>
