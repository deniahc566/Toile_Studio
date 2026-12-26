<!--
The selected points and segments in the inspector (ticket 05). One point: its position. One
segment: its length (a typed length moves the end point along the segment), its type (line or
curve), the curve handles, and Add point. More: how many are selected. Every value is a command;
the fields show the engine snapshot, so a refused value goes back. NumberField reads mm, cm and in.

The fields of one point or segment are in a keyed {#each} of its ID: a field reads and writes that
ID, not "the selection". A NumberField applies its text on blur, and a click on the canvas changes
the selection before the field loses the focus: the text must go to the point that it was typed for.
-->
<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, InspectorSection, NumberField, Prop, SegmentedControl, Toggle } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import ElasticField from './allowance/ElasticField.svelte';
  import SegmentAllowanceField from './allowance/SegmentAllowanceField.svelte';
  import InterfacingField from './interfacing/InterfacingField.svelte';
  import { segmentAllowance } from './allowance/allowance.js';
  import FoldToggle from './fold/FoldToggle.svelte';
  import type { HandleEnd, PointId, SegmentKind } from './generated/toile_web.js';
  import { t } from './i18n/i18n.svelte.js';

  let { editor }: { editor: Editor } = $props();

  const points = $derived(editor.selectedPointInfo);
  const segments = $derived(editor.selectedSegmentInfo);
  const point = $derived(points.length === 1 && segments.length === 0 ? points[0].id : null);
  const segment = $derived(segments.length === 1 && points.length === 0 ? segments[0].start : null);
  const count = $derived(points.length + segments.length);

  /** Also round the corner that a seam sews to this one. */
  let sewn = $state(true);
  /** True if a seam ends at the point. */
  const sewnAt = (id: PointId) => editor.seamEndsAt(id);

  /** The radius that rounds a corner, mm (v2 ticket 30). */
  let radius = $state(20);

  /** 0.1 mm: the precision of the fields. */
  const STEP = 0.1;

  function moveTo(id: PointId, axis: 'x' | 'y', value: number) {
    const now = editor.point(id);
    if (now) editor.movePoint(id, axis === 'x' ? value : now.x, axis === 'y' ? value : now.y);
  }

  function handle(id: PointId, end: HandleEnd) {
    const s = editor.segment(id);
    return (end === 'start' ? s?.ctrl1 : s?.ctrl2) ?? { x: 0, y: 0 };
  }

  function moveHandle(id: PointId, end: HandleEnd, axis: 'x' | 'y', value: number) {
    const now = handle(id, end);
    editor.moveHandle(id, end, axis === 'x' ? value : now.x, axis === 'y' ? value : now.y);
  }
</script>

{#snippet handleFields(id: PointId, end: HandleEnd)}
  <Prop label={t(end === 'start' ? 'point.startHandle' : 'point.endHandle')} pair>
    <NumberField
      axis="weft"
      label="X"
      aria-label={t(end === 'start' ? 'point.startHandleX' : 'point.endHandleX')}
      unit="mm"
      step={STEP}
      bind:value={() => handle(id, end).x, (x) => moveHandle(id, end, 'x', x)}
    />
    <NumberField
      axis="warp"
      label="Y"
      aria-label={t(end === 'start' ? 'point.startHandleY' : 'point.endHandleY')}
      unit="mm"
      step={STEP}
      bind:value={() => handle(id, end).y, (y) => moveHandle(id, end, 'y', y)}
    />
  </Prop>
{/snippet}

{#if editor.canEdit}
  {#if point !== null}
    {#each [point] as id (id)}
      <InspectorSection title={t('point.title')}>
        <Prop label={t('point.position')} pair>
          <NumberField
            axis="weft"
            label="X"
            aria-label="X"
            unit="mm"
            step={STEP}
            bind:value={() => editor.point(id)?.x ?? 0, (x) => moveTo(id, 'x', x)}
          />
          <NumberField
            axis="warp"
            label="Y"
            aria-label="Y"
            unit="mm"
            step={STEP}
            bind:value={() => editor.point(id)?.y ?? 0, (y) => moveTo(id, 'y', y)}
          />
        </Prop>
        {#if editor.point(id)?.line === undefined}
          <Prop label={t('point.radius')}>
            <NumberField unit="mm" step={1} precision={1} min={1} max={1000} aria-label={t('point.radius')} bind:value={radius} />
          </Prop>
        {/if}
        {#if editor.point(id)?.line === undefined && sewnAt(id)}
          <Toggle label={t('point.roundSewn')} bind:checked={sewn} />
        {/if}
        <div class="tl-section__actions">
          {#if editor.point(id)?.line === undefined}
            <Button onclick={() => editor.roundCorner(id, radius, sewn)}>{t('point.round')}</Button>
          {/if}
          <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deletePoints()}>{t('undo.deletePoint')}</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if segment !== null}
    {#each [segment] as id (id)}
      <InspectorSection title={t('segment.title')}>
        <Prop label={t('segment.length')}>
          <NumberField
            unit="mm"
            step={STEP}
            min={STEP}
            bind:value={() => editor.segment(id)?.length ?? 0, (length) => editor.setSegmentLength(id, length)}
          />
        </Prop>
        <Prop label={t('segment.type')}>
          <SegmentedControl
            label={t('segment.typeLabel')}
            items={[
              { value: 'line', label: t('segment.line') },
              { value: 'cubic', label: t('segment.curve') },
            ]}
            bind:value={() => editor.segment(id)?.kind ?? 'line', (kind) => editor.convertSegment(id, kind as SegmentKind)}
          />
        </Prop>
        {#if editor.segment(id)?.kind === 'cubic'}
          {@render handleFields(id, 'start')}
          {@render handleFields(id, 'end')}
        {/if}
        <SegmentAllowanceField {editor} segment={id} />
        <ElasticField {editor} segment={id} />
        <!-- An outline edge with an allowance of its own field: not a line, not the fold. -->
        {#if segmentAllowance(editor, id)}
          {@const of = editor.pieces.find((p) => p.points.some((q) => q.id === id))}
          {#if of}<InterfacingField {editor} pieces={[of]} segment={id} />{/if}
        {/if}
        <FoldToggle {editor} segment={id} />
        <div class="tl-section__actions">
          <Button icon={Plus} onclick={() => editor.insertPoint(id, 0.5)}>{t('undo.addPoint')}</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if count > 0}
    <InspectorSection title={t('points.title')}>
      <p class="empty">
        {#if points.length > 0}{t('points.selected', { count: points.length })}{/if}
        {#if segments.length > 0}{t('segments.selected', { count: segments.length })}{/if}
      </p>
      {#if points.length > 0}
        <div class="tl-section__actions">
          <Button variant="quiet-danger" icon={Trash2} onclick={() => editor.deletePoints()}>
            {t(points.length > 1 ? 'undo.deletePoints' : 'undo.deletePoint')}
          </Button>
        </div>
      {/if}
    </InspectorSection>
  {/if}
{/if}

<style>
  .empty {
    margin: 0;
  }
</style>
