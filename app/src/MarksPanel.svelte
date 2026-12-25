<!--
The marks of the selected piece in the inspector (ticket 08): its grainline (angle, presets,
Center), its internal lines and notches (how many, Delete), and the selected notch (its distance
from the start of its segment). Every value is a command; the fields show the engine snapshot.

Fold angle (v2 ticket 23): with internal lines selected, how far the cloth folds at them, 0 to
180 degrees, and toward which side of the fabric. The engine keeps one signed angle per line.

Grain angle: degrees, 0 is along the pattern's y axis (the warp vertical), 90 horizontal, 45 is
bias "/" (a positive angle turns clockwise on the screen). The engine keeps it in (-90, 90].
-->
<script lang="ts">
  import Crosshair from '@lucide/svelte/icons/crosshair';
  import Scissors from '@lucide/svelte/icons/scissors';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, InspectorSection, NumberField, Prop } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import { flatFoldDegrees, type NotchId, type PieceId } from './generated/toile_web.js';
  import { t, type MessageKey } from './i18n/i18n.svelte.js';

  let { editor }: { editor: Editor } = $props();

  const piece = $derived(editor.selectedPieces.length === 1 ? editor.selectedPieces[0] : null);
  const notches = $derived(editor.selectedNotchInfo);
  const notch = $derived(notches.length === 1 ? notches[0].id : null);
  const lines = $derived(editor.selectedLines);
  const angles = $derived((piece?.internalLines ?? []).filter((line) => lines.includes(line.id)).map((line) => line.foldAngle));
  /** The first selected line's angle; the field and the side buttons set all of them. */
  const fold = $derived(angles[0] ?? 0);
  const mixed = $derived(angles.some((angle) => angle !== fold));
  /** The side for a line that is flat: it gets the side when it gets an angle. */
  let flatSide = $state(1);
  const side = $derived(fold === 0 ? flatSide : Math.sign(fold));

  const SIDES: { label: MessageKey; sign: number }[] = [
    { label: 'foldAngle.right', sign: 1 },
    { label: 'foldAngle.wrong', sign: -1 },
  ];

  function foldToward(sign: number) {
    flatSide = sign;
    if (fold !== 0) editor.setFoldAngle(sign * Math.abs(fold));
  }

  const PRESETS: { label: MessageKey; angle: number }[] = [
    { label: 'grain.vertical', angle: 0 },
    { label: 'grain.horizontal', angle: 90 },
    { label: 'grain.bias', angle: 45 },
  ];

  function angleOf(id: PieceId): number {
    return editor.pieces.find((p) => p.id === id)?.grainline.angle ?? 0;
  }

  function segmentLength(id: NotchId): number {
    const n = editor.notch(id);
    return (n && editor.segment(n.segment)?.length) ?? 0;
  }
</script>

{#if editor.canEdit && piece}
  {#if angles.length > 0}
    <InspectorSection title={t('foldAngle.title')}>
      <Prop label={t('foldAngle.label')}>
        <NumberField
          unit="°"
          step={5}
          precision={1}
          min={0}
          max={180}
          aria-label={t('foldAngle.label')}
          bind:value={() => Math.abs(fold), (angle) => editor.setFoldAngle(side * angle)}
        />
      </Prop>
      <p class="caption" id="fold-side">{t('foldAngle.side')}</p>
      <div class="presets" role="group" aria-labelledby="fold-side">
        {#each SIDES as option (option.sign)}
          <Button pressed={side === option.sign} onclick={() => foldToward(option.sign)}>{t(option.label)}</Button>
        {/each}
      </div>
      {#if Math.abs(fold) > flatFoldDegrees()}
        <p class="caption">{t('foldAngle.flatHint')}</p>
      {/if}
      {#if mixed}
        <p class="caption" data-testid="fold-mixed">{t('foldAngle.mixed')}</p>
      {/if}
    </InspectorSection>
  {/if}

  {#each [piece.id] as id (id)}
    <InspectorSection title={t('tool.grain')}>
      <Prop label={t('grain.angle')}>
        <NumberField
          axis="warp"
          unit="°"
          step={1}
          precision={1}
          aria-label={t('grain.angleLabel')}
          bind:value={() => angleOf(id), (angle) => editor.setGrainAngle(id, angle)}
        />
      </Prop>
      <div class="presets" role="group" aria-label={t('grain.presets')}>
        {#each PRESETS as preset (preset.angle)}
          <Button pressed={angleOf(id) === preset.angle} onclick={() => editor.setGrainAngle(id, preset.angle)}>
            {t(preset.label)}
          </Button>
        {/each}
      </div>
      {#if !piece.grainline.automatic}
        <div class="tl-section__actions">
          <Button icon={Crosshair} onclick={() => editor.centerGrainline(id)}>{t('undo.centerGrainline')}</Button>
        </div>
      {/if}
    </InspectorSection>
  {/each}

  <InspectorSection title={t('marks.title')}>
    <Prop label={t('marks.lines')}><span class="value tl-mono" data-testid="line-count">{piece.internalLines.length}</span></Prop>
    <Prop label={t('marks.notches')}><span class="value tl-mono" data-testid="notch-count">{piece.notches.length}</span></Prop>
    {#if lines.length > 0}
      <div class="tl-section__actions">
        {#if lines.length === 1}
          <Button icon={Scissors} onclick={() => editor.cutAlongLine(lines[0])}>{t('reshape.cutAlongLine')}</Button>
        {/if}
        <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteLines()}>
          {t(lines.length > 1 ? 'undo.deleteInternalLines' : 'undo.deleteInternalLine')}
        </Button>
      </div>
    {/if}
  </InspectorSection>

  {#if notch !== null}
    {#each [notch] as id (id)}
      <InspectorSection title={t('tool.notch')}>
        <Prop label={t('notch.distance')}>
          <NumberField
            unit="mm"
            step={0.1}
            min={0}
            max={segmentLength(id)}
            aria-label={t('notch.distanceLabel')}
            bind:value={() => editor.notch(id)?.distance ?? 0, (distance) => editor.moveNotchTo(id, distance)}
          />
        </Prop>
        <div class="tl-section__actions">
          <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteNotches()}>{t('undo.deleteNotch')}</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if notches.length > 1}
    <InspectorSection title={t('marks.notches')}>
      <p class="empty">{t('notches.selected', { count: notches.length })}</p>
      <div class="tl-section__actions">
        <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deleteNotches()}>{t('undo.deleteNotches')}</Button>
      </div>
    </InspectorSection>
  {/if}
{/if}

<style>
  .empty {
    margin: 0;
  }
  .caption {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
  .value {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
    padding-top: var(--space-1);
  }
</style>
