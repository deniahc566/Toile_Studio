<!--
The pieces of the project in the inspector: the pieces list, and the properties of the selected
piece. The name is a command (renamePiece); the sizes come from the engine snapshot (read-only).
-->
<script lang="ts">
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, InspectorSection, PieceIcon, Prop, TextField, TreeList, type TreeNode } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import AllowanceField from './allowance/AllowanceField.svelte';
  import FoldPiece from './fold/FoldPiece.svelte';
  import { formatArea, formatLength } from './format.js';

  let { editor }: { editor: Editor } = $props();

  const items: TreeNode[] = $derived(
    editor.pieces.map((piece) => ({ id: String(piece.id), label: piece.name, icon: PieceIcon })),
  );
  const piece = $derived(editor.selectedPieces.length === 1 ? editor.selectedPieces[0] : null);

  /** The text in the Name field. It follows the piece until the user types. */
  let name = $derived(piece?.name ?? '');

  function commitName() {
    if (!piece) return;
    if (name.trim() === piece.name || !editor.rename(piece.id, name)) name = piece.name;
  }

  function onNameKeydown(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault();
      commitName();
    } else if (event.key === 'Escape' && piece) {
      event.preventDefault();
      name = piece.name;
    }
  }
</script>

{#if editor.canEdit}
  <InspectorSection title="Pieces">
    {#if items.length > 0}
      <TreeList
        {items}
        label="Pieces"
        bind:selected={() => editor.selected.map(String), (ids) => editor.select(ids.map(Number))}
      />
    {:else}
      <p class="tl-muted empty">No pieces. Use Draw piece (P) to add a piece.</p>
    {/if}
  </InspectorSection>

  {#if piece}
    <InspectorSection title="Piece">
      <Prop label="Name">
        <TextField bind:value={name} onchange={commitName} onkeydown={onNameKeydown} autocomplete="off" />
      </Prop>
      <Prop label="Width"><span class="value tl-mono" data-testid="piece-width">{formatLength(piece.width)}</span></Prop>
      <Prop label="Height"><span class="value tl-mono" data-testid="piece-height">{formatLength(piece.height)}</span></Prop>
      <Prop label="Area"><span class="value tl-mono" data-testid="piece-area">{formatArea(piece.area)}</span></Prop>
      <Prop label="Perimeter">
        <span class="value tl-mono" data-testid="piece-perimeter">{formatLength(piece.perimeter)}</span>
      </Prop>
      <AllowanceField {editor} pieces={[piece]} />
      <FoldPiece {editor} {piece} />
      <div class="actions">
        <Button variant="danger" icon={Trash2} onclick={() => editor.deleteSelected()}>Delete piece</Button>
      </div>
    </InspectorSection>
  {:else if editor.selected.length > 1}
    <InspectorSection title="Piece">
      <p class="empty">{editor.selected.length} pieces are selected.</p>
      <AllowanceField {editor} pieces={editor.selectedPieces} />
      <div class="actions">
        <Button variant="danger" icon={Trash2} onclick={() => editor.deleteSelected()}>Delete pieces</Button>
      </div>
    </InspectorSection>
  {/if}
{/if}

<style>
  .empty {
    margin: 0;
  }
  .value {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .actions {
    display: flex;
    padding-top: var(--space-2);
  }
</style>
