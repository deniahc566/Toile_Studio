<!--
The pieces of the project in the inspector: the pieces list, and the properties of the selected
piece. The name is a command (renamePiece); the sizes come from the engine snapshot (read-only).
-->
<script lang="ts">
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Shirt from '@lucide/svelte/icons/shirt';
  import Layers from '@lucide/svelte/icons/layers';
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
  import PieceActions from './reshape/PieceActions.svelte';
  import PieceMenuItems from './reshape/PieceMenuItems.svelte';
  import FoldPiece from './fold/FoldPiece.svelte';
  import InterfacingField from './interfacing/InterfacingField.svelte';
  import { commonFabric, fabricTypeHeading, pieceFabricLook, presetFamilies, presetName } from './fabric/fabric.js';
  import { t } from './i18n/i18n.svelte.js';
  import { defaultFabricPreset, fabricPresets, maxLayer, type FabricPreset } from './generated/toile_web.js';
  import { common } from './pieces.js';
  import { formatArea, formatLength } from './format.js';
  import type { MyFabrics } from './fabric/my-fabrics.svelte.js';

  let { editor, myFabrics }: { editor: Editor; myFabrics?: MyFabrics } = $props();

  let presets: FabricPreset[] = [];
  function library(): FabricPreset[] {
    if (presets.length === 0) presets = fabricPresets();
    return presets;
  }
  const defaultPreset = $derived.by(() => {
    const preset = editor.canEdit ? library().find((p) => p.key === defaultFabricPreset()) : undefined;
    return preset && { key: preset.key, color: preset.color, name: presetName(preset.key) };
  });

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
  /** The layer of the rows that the Layer menu acts on, or undefined if they differ (ticket 46). */
  const menuLayer = (ids: string[]) => common(editor.pieces.filter((p) => ids.includes(String(p.id))), (p) => p.layer);
  /** The layers a piece can have: 0 to the engine's highest (toile_engine::MAX_LAYER). */
  const layers = () => Array.from({ length: maxLayer() + 1 }, (_, layer) => layer);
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
  <InspectorSection title={t('pieces.title')}>
    {#if items.length > 0}
      <TreeList
        {items}
        label={t('pieces.title')}
        bind:selected={() => editor.selected.map(String), (ids) => editor.select(ids.map(Number))}
      >
        {#snippet menu(ids)}
          {@const pieces = ids.map(Number)}
          {@const current = menuFabric(ids)}
          <MenuSub label={t('fabric.title')} icon={Shirt}>
            {#if editor.fabrics.length > 0}
              <MenuGroup label={t('fabric.inProject')}>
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
              label={t('fabric.defaultNamed', { name: defaultPreset?.name ?? t('fabric.library') })}
              swatch={defaultPreset?.color}
              checked={current === null}
              onSelect={() => editor.setFabric(pieces, null)}
            />
            <MenuSeparator />
            {#if myFabrics && myFabrics.items.length > 0}
              <MenuGroup label={t('fabric.addFromMine')}>
                {#each myFabrics.items as mine (mine.id)}
                  <MenuItem label={mine.name} swatch={mine.color} onSelect={() => editor.addMyFabric(mine, pieces)} />
                {/each}
              </MenuGroup>
            {/if}
            <MenuGroup label={t('fabric.addFromLibrary')}>
              {#each presetFamilies(library()) as group (group.type)}
                <MenuSub label={fabricTypeHeading(group.type)}>
                  {#each group.presets as preset (preset.key)}
                    <MenuItem
                      label={presetName(preset.key)}
                      swatch={preset.color}
                      onSelect={() => editor.addFabric(preset.key, pieces)}
                    />
                  {/each}
                </MenuSub>
              {/each}
            </MenuGroup>
          </MenuSub>
          {@const layer = menuLayer(ids)}
          <MenuSub label={t('layer.title')} icon={Layers}>
            {#each layers() as value (value)}
              <MenuItem
                label={t('layer.item', { layer: value })}
                checked={layer === value}
                onSelect={() => editor.setLayer(pieces, value)}
              />
            {/each}
          </MenuSub>
          <MenuSeparator />
          <PieceMenuItems {editor} {pieces} />
        {/snippet}
      </TreeList>
    {:else}
      <p class="tl-muted empty">{t('pieces.empty')}</p>
    {/if}
  </InspectorSection>

  {#if piece}
    <InspectorSection title={t('piece.title')}>
      <Prop label={t('project.name')}>
        <TextField bind:value={name} onchange={commitName} onkeydown={onNameKeydown} autocomplete="off" />
      </Prop>
      <Prop label={t('piece.width')}><span class="value tl-mono" data-testid="piece-width">{formatLength(piece.width)}</span></Prop>
      <Prop label={t('piece.height')}><span class="value tl-mono" data-testid="piece-height">{formatLength(piece.height)}</span></Prop>
      <Prop label={t('piece.area')}><span class="value tl-mono" data-testid="piece-area">{formatArea(piece.area)}</span></Prop>
      <Prop label={t('piece.perimeter')}>
        <span class="value tl-mono" data-testid="piece-perimeter">{formatLength(piece.perimeter)}</span>
      </Prop>
      <AllowanceField {editor} pieces={[piece]} />
      <InterfacingField {editor} pieces={[piece]} />
      <FoldPiece {editor} {piece} />
      <PieceActions {editor} />
      <div class="tl-section__actions">
        <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteSelected()}>{t('undo.deletePiece')}</Button>
      </div>
    </InspectorSection>
  {:else if editor.selected.length > 1}
    <InspectorSection title={t('piece.title')}>
      <p class="empty">{t('pieces.selected', { count: editor.selected.length })}</p>
      <AllowanceField {editor} pieces={editor.selectedPieces} />
      <InterfacingField {editor} pieces={editor.selectedPieces} />
      <PieceActions {editor} />
      <div class="tl-section__actions">
        <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteSelected()}>{t('undo.deletePieces')}</Button>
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
</style>
