<!--
The pieces of the project in the inspector: the pieces list, and the properties of the selected
piece. The name is a command (renamePiece); the sizes come from the engine snapshot (read-only).
-->
<script lang="ts">
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Shirt from '@lucide/svelte/icons/shirt';
  import {
    Button,
    InspectorSection,
    MenuGroup,
    MenuItem,
    MenuSeparator,
    MenuSub,
    PieceIcon,
    Prop,
    TextField,
    TreeList,
    type TreeNode,
  } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import AllowanceField from './allowance/AllowanceField.svelte';
  import FoldPiece from './fold/FoldPiece.svelte';
  import { commonFabric, pieceFabricLook } from './fabric/fabric.js';
  import { defaultFabricPreset, fabricPresets, type FabricPreset } from './generated/toile_web.js';
  import { formatArea, formatLength } from './format.js';
  import type { MyFabrics } from './fabric/my-fabrics.svelte.js';

  let { editor, myFabrics }: { editor: Editor; myFabrics?: MyFabrics } = $props();

  let presets: FabricPreset[] = [];
  function library(): FabricPreset[] {
    if (presets.length === 0) presets = fabricPresets();
    return presets;
  }
  const defaultPreset = $derived(editor.canEdit ? library().find((p) => p.key === defaultFabricPreset()) : undefined);

  const items: TreeNode[] = $derived(
    editor.pieces.map((piece) => ({
      id: String(piece.id),
      label: piece.name,
      icon: PieceIcon,
      swatch: pieceFabricLook(piece.fabric, editor.fabrics, defaultPreset) ?? undefined,
    })),
  );

  /** The fabric of the rows that the Fabric menu acts on: an ID, null (default), or undefined (different). */
  const menuFabric = (ids: string[]) => commonFabric(editor.pieces.filter((p) => ids.includes(String(p.id))));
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
      >
        {#snippet menu(ids)}
          {@const pieces = ids.map(Number)}
          {@const current = menuFabric(ids)}
          <MenuSub label="Fabric" icon={Shirt}>
            {#if editor.fabrics.length > 0}
              <MenuGroup label="In this project">
                {#each editor.fabrics as fabric (fabric.id)}
                  <MenuItem
                    label={fabric.name}
                    swatch={fabric.color}
                    checked={current === fabric.id}
                    onSelect={() => editor.setFabric(pieces, fabric.id)}
                  />
                {/each}
              </MenuGroup>
            {/if}
            <MenuItem
              label={`Default fabric (${defaultPreset?.name ?? 'library'})`}
              swatch={defaultPreset?.color}
              checked={current === null}
              onSelect={() => editor.setFabric(pieces, null)}
            />
            <MenuSeparator />
            {#if myFabrics && myFabrics.items.length > 0}
              <MenuGroup label="Add from My fabrics">
                {#each myFabrics.items as mine (mine.id)}
                  <MenuItem label={mine.name} swatch={mine.color} onSelect={() => editor.addMyFabric(mine, pieces)} />
                {/each}
              </MenuGroup>
            {/if}
            <MenuGroup label="Add from the library">
              {#each library() as preset (preset.key)}
                <MenuItem
                  label={preset.name}
                  swatch={preset.color}
                  onSelect={() => editor.addFabric(preset.key, pieces)}
                />
              {/each}
            </MenuGroup>
          </MenuSub>
        {/snippet}
      </TreeList>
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
