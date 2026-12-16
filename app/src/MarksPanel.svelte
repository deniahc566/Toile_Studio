<!--
The marks of the selected piece in the inspector (ticket 08): its grainline (angle, presets,
Center), its internal lines and notches (how many, Delete), and the selected notch (its distance
from the start of its segment). Every value is a command; the fields show the engine snapshot.

Grain angle: degrees, 0 is along the pattern's y axis (the warp vertical), 90 horizontal, 45 is
bias "/" (a positive angle turns clockwise on the screen). The engine keeps it in (-90, 90].
-->
<script lang="ts">
  import Crosshair from '@lucide/svelte/icons/crosshair';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, InspectorSection, NumberField, Prop } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import type { NotchId, PieceId } from './generated/toile_web.js';

  let { editor }: { editor: Editor } = $props();

  const piece = $derived(editor.selectedPieces.length === 1 ? editor.selectedPieces[0] : null);
  const notches = $derived(editor.selectedNotchInfo);
  const notch = $derived(notches.length === 1 ? notches[0].id : null);
  const lines = $derived(editor.selectedLines);

  const PRESETS = [
    { label: 'Vertical', angle: 0 },
    { label: 'Horizontal', angle: 90 },
    { label: 'Bias 45°', angle: 45 },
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
  {#each [piece.id] as id (id)}
    <InspectorSection title="Grainline">
      <Prop label="Angle">
        <NumberField
          axis="warp"
          unit="°"
          step={1}
          precision={1}
          aria-label="Grain angle"
          bind:value={() => angleOf(id), (angle) => editor.setGrainAngle(id, angle)}
        />
      </Prop>
      <div class="presets" role="group" aria-label="Grain angle presets">
        {#each PRESETS as preset (preset.angle)}
          <Button pressed={angleOf(id) === preset.angle} onclick={() => editor.setGrainAngle(id, preset.angle)}>
            {preset.label}
          </Button>
        {/each}
      </div>
      {#if !piece.grainline.automatic}
        <div class="actions">
          <Button icon={Crosshair} onclick={() => editor.centerGrainline(id)}>Center grainline</Button>
        </div>
      {/if}
    </InspectorSection>
  {/each}

  <InspectorSection title="Marks">
    <Prop label="Internal lines"><span class="value tl-mono" data-testid="line-count">{piece.internalLines.length}</span></Prop>
    <Prop label="Notches"><span class="value tl-mono" data-testid="notch-count">{piece.notches.length}</span></Prop>
    {#if lines.length > 0}
      <div class="actions">
        <Button variant="danger" icon={Trash2} onclick={() => editor.deleteLines()}>
          {lines.length > 1 ? 'Delete internal lines' : 'Delete internal line'}
        </Button>
      </div>
    {/if}
  </InspectorSection>

  {#if notch !== null}
    {#each [notch] as id (id)}
      <InspectorSection title="Notch">
        <Prop label="Distance">
          <NumberField
            unit="mm"
            step={0.1}
            min={0}
            max={segmentLength(id)}
            aria-label="Distance from the segment start"
            bind:value={() => editor.notch(id)?.distance ?? 0, (distance) => editor.moveNotchTo(id, distance)}
          />
        </Prop>
        <div class="actions">
          <Button variant="danger" icon={Trash2} onclick={() => editor.deleteNotches()}>Delete notch</Button>
        </div>
      </InspectorSection>
    {/each}
  {:else if notches.length > 1}
    <InspectorSection title="Notches">
      <p class="empty">{notches.length} notches are selected.</p>
      <div class="actions">
        <Button variant="danger" icon={Trash2} onclick={() => editor.deleteNotches()}>Delete notches</Button>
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
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1);
    padding-top: var(--space-1);
  }
  .actions {
    display: flex;
    padding-top: var(--space-2);
  }
</style>
