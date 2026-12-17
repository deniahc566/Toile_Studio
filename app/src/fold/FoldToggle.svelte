<!--
The Fold line switch of one selected outline segment (ticket 09), in the Segment section of the
inspector. On: the segment is the fold line of its piece, and the piece is its outline and the
mirror of it. Only a straight segment can be a fold line.
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import { Toggle } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { PointId } from '../generated/toile_web.js';
  import { segmentFold } from './fold.js';

  let { editor, segment }: { editor: Editor; segment: PointId } = $props();

  const fold = $derived(segmentFold(editor, segment));
</script>

{#if fold}
  <Toggle
    label={t('fold.line')}
    disabled={!fold.on && !fold.straight}
    bind:checked={() => fold?.on ?? false, (on) => editor.setFold(segment, on)}
  />
  {#if !fold.straight}
    <p class="tl-muted hint">{t('fold.onlyStraight')}</p>
  {/if}
{/if}

<style>
  .hint {
    margin: 0;
  }
</style>
