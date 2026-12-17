<!--
Measure a fabric (ticket 26): a short guide with a picture for each test, the fields for what the
person measured, and the physical values that the engine computes from them (`measureFabric()`,
toile_engine::measure: the conversions of the library presets). "Add fabric" sends
`addMeasuredFabric`: a project fabric that keeps the measurements and the date, on the selected
pieces. Thickness and friction take the typical values of the fabric type; the person can change
them. A measurement that is not valid shows the engine's message at its field; a missing one shows
after "Add fabric". "Add fabric" also keeps a copy in My fabrics (ticket 35) when the device can. The printable 41.5° guide (BendingGuide) is mounted while the dialog is open.
-->
<script lang="ts">
  import Printer from '@lucide/svelte/icons/printer';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import { Button, Dialog, NumberField, Prop, Select, TextField } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import {
    fabricTypes,
    measureFabric,
    type FabricType,
    type MeasuredValues,
    type MeasurementField,
    type PieceId,
  } from '../generated/toile_web.js';
  import BendingGuide from './BendingGuide.svelte';
  import { RANGES, fabricTypeName } from './fabric.js';
  import { engineText, t, type MessageKey } from '../i18n/i18n.svelte.js';
  import MeasurePicture from './MeasurePicture.svelte';
  import type { MyFabrics } from './my-fabrics.svelte.js';
  import { FIELDS, fixed, formatDate, gfPerCm, isoDate, newMeasurements, percent } from './measure.js';

  interface Props {
    open?: boolean;
    engine: EngineStore;
    /** The pieces that get the new fabric. */
    pieces: PieceId[];
    /** My fabrics: the new fabric goes there too. Without it, only into the project. */
    myFabrics?: MyFabrics;
    /** Today, YYYY-MM-DD (tests give their own). */
    today?: () => string;
  }
  let { open = $bindable(false), engine, pieces, myFabrics, today = () => isoDate(new Date()) }: Props = $props();

  const uid = $props.id();
  const fieldId = (field: MeasurementField) => `${uid}-${field}`;
  const errorId = (section: string) => `${uid}-${section}-errors`;

  let types: FabricType[] = [];
  function typeList(): FabricType[] {
    if (types.length === 0) types = fabricTypes();
    return types;
  }
  const typeItems = $derived(open ? typeList().map((type) => ({ value: type.key, label: fabricTypeName(type.key) })) : []);

  let name = $state(t('measure.defaultName'));
  let nameError: MessageKey | '' = $state('');
  let measurements = $state(newMeasurements(''));
  let thickness = $state(0.25);
  let friction = $state(0.3);
  /** After "Add fabric": also show the measurements that are missing. */
  let submitted = $state(false);

  /** A new form when the dialog opens with no measurement typed (the last one stays until added). */
  $effect(() => {
    if (open && !measurements.date) reset();
  });

  function reset() {
    name = t('measure.defaultName');
    nameError = '';
    measurements = newMeasurements(today());
    setType(measurements.fabricType);
    submitted = false;
  }

  function setType(key: string) {
    measurements.fabricType = key;
    const type = typeList().find((t) => t.key === key);
    if (type) {
      thickness = type.thickness;
      friction = type.friction;
    }
  }

  const values: MeasuredValues | null = $derived(open && measurements.date ? measureFabric($state.snapshot(measurements)) : null);
  const problems = $derived((values?.problems ?? []).filter((p) => submitted || !p.missing));
  const problemOf = (field: MeasurementField) => problems.find((p) => p.field === field);
  /** The messages of a section's fields, in field order. */
  const messages = (fields: MeasurementField[]) => problems.filter((p) => fields.includes(p.field)).map((p) => engineText(p.message));

  /** The attributes of a measurement field: its id, and its error. */
  function field(name: MeasurementField, section: string) {
    const invalid = problemOf(name) !== undefined;
    return {
      id: fieldId(name),
      'aria-invalid': invalid || undefined,
      'aria-describedby': invalid ? errorId(section) : undefined,
    };
  }

  const SECTIONS = {
    weight: ['square'],
    bending: ['overhangWarp', 'overhangWeft'],
    stretch: ['stretchWarpMass', 'stretchWeftMass', 'stretchWarpLength', 'stretchWeftLength'],
    bias: ['biasMass', 'biasLength'],
  } satisfies Record<string, MeasurementField[]>;

  function add() {
    submitted = true;
    if (!name.trim()) {
      nameError = 'error.emptyName';
      document.getElementById(`${uid}-name`)?.focus();
      return;
    }
    nameError = '';
    const first = (values?.problems ?? []).map((p) => p.field).sort((a, b) => FIELDS.indexOf(a) - FIELDS.indexOf(b))[0];
    if (first) {
      document.getElementById(fieldId(first))?.focus();
      return;
    }
    const known = new Set(engine.snapshot?.project?.fabrics.map((f) => f.id));
    const added = engine.dispatch({
      type: 'addMeasuredFabric',
      name,
      measurements: $state.snapshot(measurements),
      thickness,
      friction,
      pieces,
    });
    if (added) {
      const fabric = engine.snapshot?.project?.fabrics.find((f) => !known.has(f.id));
      if (fabric && myFabrics?.available) void myFabrics.save(fabric);
      open = false;
      measurements = newMeasurements('');
    }
  }

  function printGuide() {
    window.print();
  }
</script>

<Dialog
  bind:open
  class="measure-dialog"
  title={t('fabric.measure')}
  description={t('measure.description')}
>
  {#if open}
    <BendingGuide />
  {/if}
  <div class="measure">
    <section aria-labelledby="{uid}-fabric">
      <h3 id="{uid}-fabric">{t('fabric.title')}</h3>
      <div class="fields">
        <Prop label={t('project.name')}>
          <TextField id="{uid}-name" bind:value={name} error={nameError ? t(nameError) : undefined} />
        </Prop>
        <Prop label={t('measure.fabricType')}>
          <Select items={typeItems} value={measurements.fabricType} onchange={setType} />
        </Prop>
        <Prop label={t('fabric.thickness')}>
          <NumberField unit="mm" min={RANGES.thickness[0]} max={RANGES.thickness[1]} step={0.01} precision={2} bind:value={thickness} />
        </Prop>
        <Prop label={t('fabric.friction')}>
          <NumberField min={RANGES.friction[0]} max={RANGES.friction[1]} step={0.05} precision={2} bind:value={friction} />
        </Prop>
      </div>
      <p class="note">{t('measure.typicalNote')}</p>
      <p class="note">{t('measure.keepNote', { date: formatDate(measurements.date) })}</p>
      {#if myFabrics?.available}
        <p class="note">{t('measure.mineNote')}</p>
      {/if}
    </section>

    <section aria-labelledby="{uid}-weight">
      <h3 id="{uid}-weight">{t('measure.weightTitle')}</h3>
      <div class="guide">
        <MeasurePicture kind="weight" label={t('measure.weightPicture')} />
        <ol>
          <li>{t('measure.weightStep1')}</li>
          <li>{t('measure.weightStep2')}</li>
          <li>{t('measure.weightStep3')}</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label={t('measure.squareLabel')}>
          <NumberField unit="g" step={0.1} precision={2} bind:value={measurements.square} {...field('square', 'weight')} />
        </Prop>
      </div>
      {@render errors('weight', SECTIONS.weight)}
      <p class="result" aria-live="polite">{t('measure.weightResult')} <span class="data">{fixed(values?.density, 1)} g/m²</span></p>
    </section>

    <section aria-labelledby="{uid}-bending">
      <h3 id="{uid}-bending">{t('measure.bendingTitle')}</h3>
      <div class="guide">
        <MeasurePicture kind="bending" label={t('measure.bendingPicture')} />
        <ol>
          <li>
            {t('measure.bendingStep1')}
            <Button icon={Printer} onclick={printGuide}>{t('measure.printGuide')}</Button>
          </li>
          <li>{t('measure.bendingStep2')}</li>
          <li>{t('measure.bendingStep3')}</li>
          <li>{t('measure.bendingStep4')}</li>
          <li>{t('measure.bendingStep5')}</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label={t('measure.overhang')} pair>
          <NumberField aria-label={t('measure.overhangWarp')} axis="warp" unit="mm" step={0.5} precision={1} bind:value={measurements.overhangWarp} {...field('overhangWarp', 'bending')} />
          <NumberField aria-label={t('measure.overhangWeft')} axis="weft" unit="mm" step={0.5} precision={1} bind:value={measurements.overhangWeft} {...field('overhangWeft', 'bending')} />
        </Prop>
      </div>
      {@render errors('bending', SECTIONS.bending)}
      <p class="result" aria-live="polite">
        {t('measure.bendingLength')} <span class="data">{fixed(values?.bendingLengthWarp, 1)} mm</span> {t('measure.warpComma')}
        <span class="data">{fixed(values?.bendingLengthWeft, 1)} mm</span> {t('measure.weftStop')}
        {t('measure.bendingLabel')} <span class="data">{fixed(values?.bendWarp, 2)} µN·m</span> {t('measure.warpComma')}
        <span class="data">{fixed(values?.bendWeft, 2)} µN·m</span> {t('measure.weftStop')}
      </p>
    </section>

    <section aria-labelledby="{uid}-stretch">
      <h3 id="{uid}-stretch">{t('measure.stretchTitle')}</h3>
      <div class="guide">
        <MeasurePicture kind="stretch" label={t('measure.stretchPicture')} />
        <ol>
          <li>{t('measure.stretchStep1')}</li>
          <li>{t('measure.marksStep')}</li>
          <li>{t('measure.stretchStep3')}</li>
          <li>{t('measure.stretchStep4')}</li>
          <li>{t('measure.distanceStep')}</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label={t('measure.massGrams')} pair>
          <NumberField aria-label={t('measure.massWarp')} axis="warp" unit="g" step={1} precision={1} bind:value={measurements.stretchWarp.mass} {...field('stretchWarpMass', 'stretch')} />
          <NumberField aria-label={t('measure.massWeft')} axis="weft" unit="g" step={1} precision={1} bind:value={measurements.stretchWeft.mass} {...field('stretchWeftMass', 'stretch')} />
        </Prop>
        <Prop label={t('measure.distanceMm')} pair>
          <NumberField aria-label={t('measure.distanceWarp')} axis="warp" unit="mm" step={0.5} precision={1} bind:value={measurements.stretchWarp.length} {...field('stretchWarpLength', 'stretch')} />
          <NumberField aria-label={t('measure.distanceWeft')} axis="weft" unit="mm" step={0.5} precision={1} bind:value={measurements.stretchWeft.length} {...field('stretchWeftLength', 'stretch')} />
        </Prop>
      </div>
      {@render errors('stretch', SECTIONS.stretch)}
      <p class="result" aria-live="polite">
        {t('measure.stretchLabel')} <span class="data">{percent(values?.strainWarp)} %</span> {t('measure.warpComma')}
        <span class="data">{percent(values?.strainWeft)} %</span> {t('measure.weftAt')}
        <span class="data">{fixed(values?.loadWarp == null ? null : gfPerCm(values.loadWarp), 0)}</span> {t('measure.and')}
        <span class="data">{fixed(values?.loadWeft == null ? null : gfPerCm(values.loadWeft), 0)} gf/cm</span>.
        {t('measure.stiffnessLabel')} <span class="data">{fixed(values?.stretchWarp, 0)} N/m</span> {t('measure.warpComma')}
        <span class="data">{fixed(values?.stretchWeft, 0)} N/m</span> {t('measure.weftStop')}
      </p>
    </section>

    <section aria-labelledby="{uid}-bias">
      <h3 id="{uid}-bias">{t('measure.biasTitle')}</h3>
      <div class="guide">
        <MeasurePicture kind="bias" label={t('measure.biasPicture')} />
        <ol>
          <li>{t('measure.biasStep1')}</li>
          <li>{t('measure.marksStep')}</li>
          <li>{t('measure.biasStep3')}</li>
          <li>{t('measure.distanceStep')}</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label={t('measure.mass')}>
          <NumberField axis="bias" unit="g" step={1} precision={1} bind:value={measurements.bias.mass} {...field('biasMass', 'bias')} />
        </Prop>
        <Prop label={t('notch.distance')}>
          <NumberField axis="bias" unit="mm" step={0.5} precision={1} bind:value={measurements.bias.length} {...field('biasLength', 'bias')} />
        </Prop>
      </div>
      {@render errors('bias', SECTIONS.bias)}
      <p class="result" aria-live="polite">
        {t('measure.biasStretch')} <span class="data">{percent(values?.strainBias)} %</span> {t('measure.at')}
        <span class="data">{fixed(values?.loadBias == null ? null : gfPerCm(values.loadBias), 0)} gf/cm</span>.
        {t('measure.shearLabel')} <span class="data">{fixed(values?.shear, 1)} N/m</span> {t('measure.shearNote')}
      </p>
    </section>
  </div>

  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" onclick={add}>{t('undo.addFabric')}</Button>
  {/snippet}
</Dialog>

{#snippet errors(section: string, fields: MeasurementField[])}
  {@const list = messages(fields)}
  {#if list.length > 0}
    <div class="errors" id={errorId(section)}>
      {#each list as message (message)}
        <p class="tl-help tl-help--danger"><TriangleAlert class="tl-icon" aria-hidden="true" />{message}</p>
      {/each}
    </div>
  {/if}
{/snippet}

<style>
  :global(.measure-dialog) {
    width: min(620px, calc(100% - 32px));
  }
  .measure {
    max-height: calc(100dvh - 220px);
    overflow-y: auto;
    overscroll-behavior: contain;
    margin: 0 calc(-1 * var(--space-4));
    padding: 0 var(--space-4);
  }
  section {
    padding: var(--space-3) 0;
    border-top: 1px solid var(--line);
  }
  section:first-child {
    border-top: none;
    padding-top: 0;
  }
  h3 {
    margin: 0 0 var(--space-2);
    font-size: 15px;
    line-height: 20px;
    font-weight: 600;
  }
  .guide {
    display: grid;
    grid-template-columns: minmax(120px, 200px) 1fr;
    gap: var(--space-3);
    align-items: start;
  }
  @media (max-width: 480px) {
    .guide {
      grid-template-columns: 1fr;
    }
  }
  ol {
    margin: 0;
    padding-left: var(--space-4);
    display: grid;
    gap: var(--space-1);
  }
  ol :global(.tl-btn) {
    margin-top: var(--space-1);
  }
  .fields {
    display: grid;
    gap: var(--space-1);
    padding-top: var(--space-2);
  }
  .fields :global(.tl-prop) {
    grid-template-columns: 160px 1fr;
  }
  .note,
  .result {
    margin: var(--space-1) 0 0;
    color: var(--ink-muted);
  }
  .result {
    color: var(--ink);
  }
  .data {
    font-family: var(--font-mono);
    font-feature-settings: 'tnum' 1, 'zero' 1;
  }
  .errors {
    display: grid;
    gap: var(--space-1);
    padding-top: var(--space-1);
  }
</style>
