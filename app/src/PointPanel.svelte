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
  import { Button, InspectorSection, NumberField, Prop, SegmentedControl } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import SegmentAllowanceField from './allowance/SegmentAllowanceField.svelte';
  import FoldToggle from './fold/FoldToggle.svelte';
  import type { HandleEnd, PointId, SegmentKind } from './generated/toile_web.js';

  let { editor }: { editor: Editor } = $props();

  const points = $derived(editor.selectedPointInfo);
  const segments = $derived(editor.selectedSegmentInfo);
  const point = $derived(points.length === 1 && segments.length === 0 ? points[0].id : null);
  const segment = $derived(segments.length === 1 && points.length === 0 ? segments[0].start : null);
  const count = $derived(points.length + segments.length);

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

{#snippet handleFields(id: PointId, end: HandleEnd, name: string)}
  <Prop label="{name} handle (mm)" pair>
    <NumberField
      axis="weft"
      label="X"
      aria-label="{name} handle X"
      unit="mm"
      step={STEP}
      bind:value={() => handle(id, end).x, (x) => moveHandle(id, end, 'x', x)}
    />
    <NumberField
      axis="warp"
      label="Y"
      aria-label="{name} handle Y"
      unit="mm"
      step={STEP}
      bind:value={() => handle(id, end).y, (y) => moveHandle(id, end, 'y', y)}
    />
  </Prop>
{/snippet}

{#if editor.canEdit}
  {#if point !== null}
    {#each [point] as id (id)}
      <InspectorSection title="Point">
        <Prop label="Position (mm)" pair>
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
        <div class="actions">
          <Button variant="danger" icon={Trash2} onclick={() => editor.deletePoints()}>Delete point</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if segment !== null}
    {#each [segment] as id (id)}
      <InspectorSection title="Segment">
        <Prop label="Length">
          <NumberField
            unit="mm"
            step={STEP}
            min={STEP}
            bind:value={() => editor.segment(id)?.length ?? 0, (length) => editor.setSegmentLength(id, length)}
          />
        </Prop>
        <Prop label="Type">
          <SegmentedControl
            label="Segment type"
            items={[
              { value: 'line', label: 'Line' },
              { value: 'cubic', label: 'Curve' },
            ]}
            bind:value={() => editor.segment(id)?.kind ?? 'line', (kind) => editor.convertSegment(id, kind as SegmentKind)}
          />
        </Prop>
        {#if editor.segment(id)?.kind === 'cubic'}
          {@render handleFields(id, 'start', 'Start')}
          {@render handleFields(id, 'end', 'End')}
        {/if}
        <SegmentAllowanceField {editor} segment={id} />
        <FoldToggle {editor} segment={id} />
        <div class="actions">
          <Button icon={Plus} onclick={() => editor.insertPoint(id, 0.5)}>Add point</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if count > 0}
    <InspectorSection title="Points">
      <p class="empty">
        {#if points.length > 0}{points.length} {points.length === 1 ? 'point is' : 'points are'} selected.{/if}
        {#if segments.length > 0}{segments.length} {segments.length === 1 ? 'segment is' : 'segments are'} selected.{/if}
      </p>
      {#if points.length > 0}
        <div class="actions">
          <Button variant="danger" icon={Trash2} onclick={() => editor.deletePoints()}>
            {points.length > 1 ? 'Delete points' : 'Delete point'}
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
  .actions {
    display: flex;
    padding-top: var(--space-2);
  }
</style>
