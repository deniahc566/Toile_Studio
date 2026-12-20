<!--
The Avatar tab of the library: the avatar's measurements (ticket 44: height, bust, waist and hip in
cm) and Reset measurements. Each change is one command (setMannequin, one undo step); the 3D view
makes the avatar of the new measurements, and the placed pieces and the cloth follow it. Ticket 02
adds a body from a size (S–XL) and more measurements.
-->
<script lang="ts">
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import { Button, NumberField, Prop } from '@toile/ui';
  import type { EngineStore } from '../../engine.svelte.js';
  import { mannequinRanges, type Mannequin, type MannequinRanges } from '../../generated/toile_web.js';
  import { t, type MessageKey } from '../../i18n/i18n.svelte.js';
  import { sampleMannequin } from '../../viewport/avatar.js';

  let { engine }: { engine: EngineStore } = $props();

  type Measure = keyof Mannequin;
  const MEASURES: { key: Measure; label: MessageKey; field: MessageKey }[] = [
    { key: 'height', label: 'mannequin.height', field: 'mannequin.heightLabel' },
    { key: 'bust', label: 'mannequin.bust', field: 'mannequin.bustLabel' },
    { key: 'waist', label: 'mannequin.waist', field: 'mannequin.waistLabel' },
    { key: 'hip', label: 'mannequin.hip', field: 'mannequin.hipLabel' },
  ];

  const mannequin = $derived(engine.snapshot?.project?.mannequin ?? null);

  let ranges: MannequinRanges | null = null;
  /** The engine's ranges (toile_avatar::Measurement::range), read once. */
  function range(key: Measure): [number, number] {
    ranges ??= mannequinRanges();
    return ranges[key];
  }

  const atDefault = $derived.by(() => {
    if (!mannequin) return true;
    const d = sampleMannequin();
    return MEASURES.every(({ key }) => mannequin[key] === d[key]);
  });

  function set(key: Measure, value: number) {
    if (!mannequin || mannequin[key] === value) return;
    engine.dispatch({ type: 'setMannequin', mannequin: { ...mannequin, [key]: value } });
  }

  function reset() {
    if (!atDefault) engine.dispatch({ type: 'setMannequin', mannequin: { ...sampleMannequin() } });
  }
</script>

{#if mannequin}
  <div class="fields">
    {#each MEASURES as measure (measure.key)}
      {@const [min, max] = range(measure.key)}
      <Prop label={t(measure.label)}>
        <NumberField
          aria-label={t(measure.field)}
          unit="cm"
          {min}
          {max}
          step={1}
          precision={1}
          bind:value={() => mannequin[measure.key], (value) => set(measure.key, value)}
        />
      </Prop>
    {/each}
  </div>
  <p class="note">{t('mannequin.note')}</p>
  <Button icon={RotateCcw} disabled={atDefault} onclick={reset}>{t('mannequin.reset')}</Button>
{/if}

<style>
  .fields {
    display: grid;
    grid-template-columns: fit-content(45%) minmax(0, 1fr);
    gap: var(--tl-gap-row) var(--space-2);
  }
  .fields > :global(.tl-prop) {
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
  }
  .note {
    margin: var(--space-3) 0;
    color: var(--ink-muted);
  }
</style>
