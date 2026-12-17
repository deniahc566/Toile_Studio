<!--
The seam allowance of the selected pieces (ticket 07), in the Piece section of the inspector: one
width for each piece, mm (0: no allowance). A command, saved in the file, one undo step for all the
pieces. Under it, why a piece has no cutting line (its outline crosses itself).
-->
<script lang="ts">
  import { engineText, t } from '../i18n/i18n.svelte.js';
  import { NumberField, Prop } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { PieceSnapshot } from '../generated/toile_web.js';
  import { MAX_ALLOWANCE } from './allowance.js';

  let { editor, pieces }: { editor: Editor; pieces: PieceSnapshot[] } = $props();

  const first = $derived(pieces[0] ?? null);
  const errors = $derived(pieces.flatMap((p) => (p.allowance.error ? [{ id: p.id, name: p.name, error: p.allowance.error }] : [])));
</script>

{#if first}
  <Prop label={t('allowance.title')}>
    <NumberField
      unit="mm"
      min={0}
      max={MAX_ALLOWANCE}
      step={1}
      precision={1}
      bind:value={
        () => first.allowance.width,
        (width) =>
          editor.setAllowance(
            pieces.map((p) => p.id),
            width,
          )
      }
    />
  </Prop>
  {#each errors as piece (piece.id)}
    <p class="error" role="status">
      {#if pieces.length > 1}<b>{piece.name}:</b>{/if}
      {engineText({ key: piece.error })}
    </p>
  {/each}
{/if}

<style>
  .error {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--status-danger);
  }
  .error b {
    font-weight: 600;
  }
</style>
