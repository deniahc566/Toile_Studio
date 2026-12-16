<!--
The fold line items of the canvas context menu (ticket 09): Fold line (on or off) for one selected
straight outline segment, and Unfold for one selected folded piece.
-->
<script lang="ts">
  import { FoldLineIcon, MenuItem } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import { segmentFold } from './fold.js';

  let { editor }: { editor: Editor } = $props();

  const segment = $derived(
    editor.selectedSegments.length === 1 && editor.selectedPoints.length === 0 ? editor.selectedSegments[0] : null,
  );
  const fold = $derived(segment === null ? null : segmentFold(editor, segment));
  const piece = $derived(editor.selectedPieces.length === 1 ? editor.selectedPieces[0] : null);
</script>

{#if segment !== null && fold && (fold.on || fold.straight)}
  <MenuItem label="Fold line" checked={fold.on} onSelect={() => editor.setFold(segment, !fold.on)} />
{/if}
{#if piece && piece.fold != null}
  <MenuItem label="Unfold" icon={FoldLineIcon} onSelect={() => editor.unfold(piece.id)} />
{/if}
