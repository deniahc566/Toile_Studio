<!--
The placement of the selected pieces on the avatar in the inspector (ticket 14): the placement
point, the offset from the body, the rotation, Mirror, the layer (ticket 46), Place on avatar
(each piece at the point for its name, for example "Sleeve" on an arm) and Remove from avatar.
Every value is a command (one undo step); the fields show the engine snapshot. With more than one
piece selected, a placement point puts all of them there (each keeps its offset, rotation and
Mirror), and the layer puts all of them on it (the field shows the first one's). While the
project's cloth collision is off (the default), a note says that the layers have no effect.

"Placement point" is the UI word for an arrangement point (design-system/project/01-writing.md).
-->
<script lang="ts">
  import MapPin from '@lucide/svelte/icons/map-pin';
  import MapPinOff from '@lucide/svelte/icons/map-pin-off';
  import { Button, InspectorSection, NumberField, Prop, Select, Toggle } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import { arrangementPoints, maxLayer, type PieceId, type Placement } from './generated/toile_web.js';
  import { placementPointName, t } from './i18n/i18n.svelte.js';

  /** The engine's range of the offset, mm (toile_engine::MIN_OFFSET_MM and MAX_OFFSET_MM). */
  const MIN_OFFSET = 0;
  const MAX_OFFSET = 500;

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();

  const pieces = $derived(editor.selectedPieces);
  const placed = $derived(pieces.filter((piece) => piece.placement));
  const piece = $derived(pieces.length === 1 ? pieces[0] : null);
  /** The same point for all the selected pieces, or ''. */
  const point = $derived.by(() => {
    const keys = new Set(pieces.map((p) => p.placement?.point ?? ''));
    return keys.size === 1 ? [...keys][0] : '';
  });

  let keys: string[] = [];
  function pointItems() {
    if (keys.length === 0) keys = arrangementPoints().map((p) => p.key);
    return keys.map((key) => ({ value: key, label: placementPointName(key) }));
  }

  function placementOf(id: PieceId): Placement | null {
    return editor.pieces.find((p) => p.id === id)?.placement ?? null;
  }

  function change(id: PieceId, edit: Partial<Placement>) {
    const placement = placementOf(id);
    if (placement) engine.dispatch({ type: 'setPlacement', piece: id, placement: { ...placement, ...edit } });
  }

  /** Puts the pieces at `point`, or each piece at the point for its name (null). */
  function place(ids: PieceId[], point: string | null) {
    if (ids.length > 0) engine.dispatch({ type: 'placePieces', pieces: ids, point });
  }

  function remove() {
    const ids = placed.map((p) => p.id);
    if (ids.length > 0) engine.dispatch({ type: 'unplacePieces', pieces: ids });
  }
</script>

{#if editor.canEdit && pieces.length > 0}
  <InspectorSection title={t('placement.title')}>
    <Prop label={t('point.title')}>
      <Select
        items={pointItems()}
        value={point}
        placeholder={t(placed.length === 0 ? 'placement.notPlaced' : 'placement.differentPoints')}
        onchange={(key) => place(editor.selected, key)}
      />
    </Prop>
    {#if piece?.placement}
      {#each [piece.id] as id (id)}
        <Prop label={t('placement.offset')}>
          <NumberField
            aria-label={t('placement.offsetLabel')}
            unit="mm"
            min={MIN_OFFSET}
            max={MAX_OFFSET}
            step={1}
            precision={1}
            bind:value={() => placementOf(id)?.offset ?? 0, (offset) => change(id, { offset })}
          />
        </Prop>
        <Prop label={t('placement.rotation')}>
          <NumberField
            aria-label={t('placement.rotationLabel')}
            unit="°"
            min={-180}
            max={180}
            step={1}
            precision={1}
            bind:value={() => placementOf(id)?.rotation ?? 0, (rotation) => change(id, { rotation })}
          />
        </Prop>
        <Toggle
          label={t('placement.mirror')}
          checked={placementOf(id)?.flip ?? false}
          onchange={(flip) => change(id, { flip })}
        />
      {/each}
    {:else if placed.length > 0}
      <p class="note">{t('placement.someOn', { placed: placed.length, count: pieces.length })}</p>
    {/if}
    <Prop label={t('layer.title')}>
      <NumberField
        aria-label={t('layer.label')}
        min={0}
        max={maxLayer()}
        step={1}
        precision={0}
        bind:value={() => pieces[0]?.layer ?? 0, (layer) => editor.setLayer(editor.selected, Math.round(layer))}
      />
    </Prop>
    {#if pieces.some((p) => p.tracedFrom && !p.placement)}
      <p class="note">{t('placement.traced')}</p>
    {/if}
    {#if !engine.snapshot?.project?.clothCollision}
      <p class="note">{t('layer.offNote')}</p>
    {/if}
    <div class="tl-section__actions">
      {#if placed.length < pieces.length}
        <Button
          icon={MapPin}
          onclick={() => place(pieces.filter((p) => !p.placement).map((p) => p.id), null)}
        >
          {t('placement.place')}
        </Button>
      {/if}
      {#if placed.length > 0}
        <Button icon={MapPinOff} onclick={remove}>{t('undo.removeFromAvatar')}</Button>
      {/if}
    </div>
  </InspectorSection>
{/if}

<style>
  .note {
    margin: 0;
  }
</style>
