<!--
The avatar's measurements in the inspector (ticket 44): height, bust, waist and hip in cm, and
Reset measurements (back to the default mannequin). Each change is a command (setMannequin, one
undo step "Change avatar measurements"); the fields show the engine snapshot. The 3D view makes
the avatar of the new measurements (in a worker) and the placement points, the placed pieces and
the cloth follow it.

It shows when no piece is selected: the measurements belong to the project, not to a piece, and
the inspector then has room (the piece sections show only with a selection). The 3D pane header
has only icon buttons, and four number fields do not fit there on an iPad in portrait.

"Avatar" is the UI word (design-system/project/01-writing.md); the code says mannequin.
-->
<script lang="ts">
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import { Button, InspectorSection, NumberField, Prop } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import { bodyCommand, measurementCommand, sameBody } from './body.js';
  import { mannequinRanges, type MannequinRanges, type MeasurementName } from './generated/toile_web.js';
  import { sampleMannequin } from './viewport/avatar.js';
  import { t, type MessageKey } from './i18n/i18n.svelte.js';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();

  type Measure = MeasurementName;
  const MEASURES: { key: Measure; label: MessageKey; field: MessageKey }[] = [
    { key: 'height', label: 'mannequin.height', field: 'mannequin.heightLabel' },
    { key: 'bust', label: 'mannequin.bust', field: 'mannequin.bustLabel' },
    { key: 'waist', label: 'mannequin.waist', field: 'mannequin.waistLabel' },
    { key: 'hip', label: 'mannequin.hip', field: 'mannequin.hipLabel' },
  ];

  const shown = $derived(editor.canEdit && editor.selectedPieces.length === 0);
  const mannequin = $derived(engine.snapshot?.project?.mannequin ?? null);

  let ranges: MannequinRanges | null = null;
  /** The engine's ranges (toile_avatar::Measurement::range), read once. */
  function range(key: Measure): [number, number] {
    ranges ??= mannequinRanges();
    return ranges[key];
  }

  const atDefault = $derived(mannequin ? sameBody(mannequin, sampleMannequin(mannequin.kind)) && !mannequin.set?.length : true);

  /** One measurement: the details follow it (v2 ticket 02, body.ts); the design's body if one is shown. */
  function set(key: Measure, value: number) {
    const project = engine.snapshot?.project;
    const command = project ? measurementCommand(project, key, value) : null;
    if (command) engine.dispatch(command);
  }

  function reset() {
    const project = engine.snapshot?.project;
    if (project && !atDefault) engine.dispatch(bodyCommand(project, { ...sampleMannequin(project.mannequin.kind) }));
  }
</script>

{#if shown && mannequin}
  <InspectorSection title={t('mannequin.title')}>
    {#each MEASURES as measure (measure.key)}
      {@const [min, max] = range(measure.key)}
      {@const chest = measure.key === 'bust' && mannequin.kind === 'male'}
      <Prop label={t(chest ? 'mannequin.chest' : measure.label)}>
        <NumberField
          aria-label={t(chest ? 'mannequin.chestLabel' : measure.field)}
          unit="cm"
          {min}
          {max}
          step={1}
          precision={1}
          bind:value={() => mannequin[measure.key], (value) => set(measure.key, value)}
        />
      </Prop>
    {/each}
    <p class="note">{t('mannequin.note')}</p>
    <div class="tl-section__actions">
      <Button icon={RotateCcw} disabled={atDefault} onclick={reset}>{t('mannequin.reset')}</Button>
    </div>
  </InspectorSection>
{/if}

<style>
  .note {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
</style>
