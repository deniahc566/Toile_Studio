<!--
The fold line of the selected piece (ticket 09), in the Piece section of the inspector: Unfold
makes it a normal piece with the full outline (the mirrored half gets its own points).
-->
<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import { Button, FoldLineIcon } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { PieceSnapshot } from '../generated/toile_web.js';

  let { editor, piece }: { editor: Editor; piece: PieceSnapshot } = $props();
</script>

{#if piece.fold != null}
  <div class="fold">
    <span class="tl-muted">{t('fold.mirrored')}</span>
    <Button icon={FoldLineIcon} onclick={() => editor.unfold(piece.id)}>{t('undo.unfold')}</Button>
  </div>
{/if}

<style>
  .fold {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding-top: var(--space-2);
  }
</style>
