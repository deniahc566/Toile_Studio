<!--
The selected dart or pleat in the inspector (ticket 47). A dart: its position along its edge, its
width, its length and its angle; Delete dart. A pleat: its kind (knife or box), its position, its
depth and the length of its fold lines; Flip direction and Delete pleat. Each field is a command
(one undo step); a drag on the canvas changes the same numbers, so every drag has a number. The
fields show the engine snapshot, so a refused value goes back. More than one: how many, and Delete.

As in PointPanel, the fields of one dart or pleat are in a keyed {#each} of its ID: a field writes
the dart that it was typed for, also after a click on the canvas changed the selection.
-->
<script lang="ts">
  import ArrowLeftRight from '@lucide/svelte/icons/arrow-left-right';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, InspectorSection, NumberField, Prop, SegmentedControl } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import { dartRanges, type DartId, type DartRanges, type PleatId, type PleatKind } from './generated/toile_web.js';
  import { t } from './i18n/i18n.svelte.js';

  let { editor }: { editor: Editor } = $props();

  const darts = $derived(editor.selectedDartInfo);
  const pleats = $derived(editor.selectedPleatInfo);
  const dart = $derived(darts.length === 1 && pleats.length === 0 ? darts[0].id : null);
  const pleat = $derived(pleats.length === 1 && darts.length === 0 ? pleats[0].id : null);
  const count = $derived(darts.length + pleats.length);

  /** 0.1 mm and 0.1°: the precision of the fields. */
  const STEP = 0.1;

  let ranges: DartRanges | null = null;
  /** The engine's range of a number (toile_engine::DartValue::range), read once. */
  function range(key: keyof DartRanges): [number, number] {
    ranges ??= dartRanges();
    return ranges[key];
  }

  function dartValue(id: DartId, key: 'position' | 'width' | 'length' | 'angle'): number {
    // Without the noise of the floating point: "2e-14" is not a valid aria-valuenow.
    return Math.round((editor.dart(id)?.[key] ?? 0) * 1e6) / 1e6;
  }

  function pleatValue(id: PleatId, key: 'position' | 'depth' | 'length'): number {
    return editor.pleat(id)?.[key] ?? 0;
  }
</script>

{#if editor.canEdit}
  {#if dart !== null}
    {#each [dart] as id (id)}
      <InspectorSection title={t('dart.title')}>
        <Prop label={t('dart.position')}>
          <NumberField
            unit="mm"
            step={STEP}
            min={0}
            max={editor.dart(id)?.edgeLength}
            aria-label={t('dart.positionLabel')}
            bind:value={() => dartValue(id, 'position'), (position) => editor.setDart(id, { position })}
          />
        </Prop>
        <Prop label={t('dart.width')}>
          <NumberField
            unit="mm"
            step={STEP}
            min={range('width')[0]}
            max={range('width')[1]}
            aria-label={t('dart.widthLabel')}
            bind:value={() => dartValue(id, 'width'), (width) => editor.setDart(id, { width })}
          />
        </Prop>
        <Prop label={t('dart.length')}>
          <NumberField
            unit="mm"
            step={STEP}
            min={range('length')[0]}
            max={range('length')[1]}
            aria-label={t('dart.lengthLabel')}
            bind:value={() => dartValue(id, 'length'), (length) => editor.setDart(id, { length })}
          />
        </Prop>
        <Prop label={t('dart.angle')}>
          <NumberField
            unit="°"
            step={STEP}
            precision={1}
            min={range('angle')[0]}
            max={range('angle')[1]}
            aria-label={t('dart.angleLabel')}
            bind:value={() => dartValue(id, 'angle'), (angle) => editor.setDart(id, { angle })}
          />
        </Prop>
        <div class="tl-section__actions">
          <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteDarts()}>{t('undo.deleteDart')}</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if pleat !== null}
    {#each [pleat] as id (id)}
      <InspectorSection title={t('pleat.title')}>
        <Prop label={t('pleat.kind')}>
          <SegmentedControl
            label={t('pleat.kindLabel')}
            items={[
              { value: 'knife', label: t('pleat.knife') },
              { value: 'box', label: t('pleat.box') },
            ]}
            bind:value={() => editor.pleat(id)?.kind ?? 'knife', (kind) => editor.setPleat(id, { kind: kind as PleatKind })}
          />
        </Prop>
        <Prop label={t('dart.position')}>
          <NumberField
            unit="mm"
            step={STEP}
            min={0}
            max={editor.pleat(id)?.edgeLength}
            aria-label={t('pleat.positionLabel')}
            bind:value={() => pleatValue(id, 'position'), (position) => editor.setPleat(id, { position })}
          />
        </Prop>
        <Prop label={t('pleat.depth')}>
          <NumberField
            unit="mm"
            step={STEP}
            min={range('depth')[0]}
            max={range('depth')[1]}
            aria-label={t('pleat.depthLabel')}
            bind:value={() => pleatValue(id, 'depth'), (depth) => editor.setPleat(id, { depth })}
          />
        </Prop>
        <Prop label={t('pleat.length')}>
          {#if editor.pleat(id)?.pressed}
            <!-- A length would change nothing: the folds are pressed through the piece. -->
            <span>{t('pleat.pressed')}</span>
          {:else}
            <NumberField
              unit="mm"
              step={STEP}
              min={range('foldLength')[0]}
              max={range('foldLength')[1]}
              aria-label={t('pleat.lengthLabel')}
              bind:value={() => pleatValue(id, 'length'), (length) => editor.setPleat(id, { length })}
            />
          {/if}
        </Prop>
        <div class="tl-section__actions">
          <Button icon={ArrowLeftRight} onclick={() => editor.setPleat(id, { reverse: !editor.pleat(id)?.reverse })}>
            {t('pleat.flip')}
          </Button>
          <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteDarts()}>{t('undo.deletePleat')}</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if count > 1}
    <InspectorSection title={t('darts.title')}>
      <p class="empty">{t('darts.selected', { count })}</p>
      <div class="tl-section__actions">
        <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteDarts()}>{editor.deleteLabel}</Button>
      </div>
    </InspectorSection>
  {/if}
{/if}

<style>
  .empty {
    margin: 0;
  }
</style>
