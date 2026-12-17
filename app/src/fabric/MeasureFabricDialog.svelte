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
  import { RANGES } from './fabric.js';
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
  const typeItems = $derived(open ? typeList().map((t) => ({ value: t.key, label: t.name })) : []);

  let name = $state('My fabric');
  let nameError = $state('');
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
    name = 'My fabric';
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
  const messages = (fields: MeasurementField[]) => problems.filter((p) => fields.includes(p.field)).map((p) => p.message);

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
      nameError = 'The name is empty. Type a name.';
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
  title="Measure a fabric"
  description="Measure the fabric with a kitchen scale, a ruler and two weights. Then type the results."
>
  {#if open}
    <BendingGuide />
  {/if}
  <div class="measure">
    <section aria-labelledby="{uid}-fabric">
      <h3 id="{uid}-fabric">Fabric</h3>
      <div class="fields">
        <Prop label="Name">
          <TextField id="{uid}-name" bind:value={name} error={nameError || undefined} />
        </Prop>
        <Prop label="Fabric type">
          <Select items={typeItems} value={measurements.fabricType} onchange={setType} />
        </Prop>
        <Prop label="Thickness">
          <NumberField unit="mm" min={RANGES.thickness[0]} max={RANGES.thickness[1]} step={0.01} precision={2} bind:value={thickness} />
        </Prop>
        <Prop label="Friction">
          <NumberField min={RANGES.friction[0]} max={RANGES.friction[1]} step={0.05} precision={2} bind:value={friction} />
        </Prop>
      </div>
      <p class="note">Toile uses typical values of the fabric type for the thickness and the friction. You can change them.</p>
      <p class="note">Toile keeps your measurements with the fabric, with the date: {formatDate(measurements.date)}.</p>
      {#if myFabrics?.available}
        <p class="note">Toile also saves the fabric to My fabrics. You can add it to other projects.</p>
      {/if}
    </section>

    <section aria-labelledby="{uid}-weight">
      <h3 id="{uid}-weight">1. Weight</h3>
      <div class="guide">
        <MeasurePicture kind="weight" label="A square of fabric on a kitchen scale" />
        <ol>
          <li>Cut a square of 10 × 10 cm.</li>
          <li>Weigh the square on a kitchen scale.</li>
          <li>Type the weight in grams.</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label="Weight of the square">
          <NumberField unit="g" step={0.1} precision={2} bind:value={measurements.square} {...field('square', 'weight')} />
        </Prop>
      </div>
      {@render errors('weight', SECTIONS.weight)}
      <p class="result" aria-live="polite">Weight: <span class="data">{fixed(values?.density, 1)} g/m²</span></p>
    </section>

    <section aria-labelledby="{uid}-bending">
      <h3 id="{uid}-bending">2. Bending</h3>
      <div class="guide">
        <MeasurePicture kind="bending" label="A strip of fabric over the edge of a box. Its tip touches the 41.5° line." />
        <ol>
          <li>
            Print the 41.5° guide at 100 %.
            <Button icon={Printer} onclick={printGuide}>Print the guide</Button>
          </li>
          <li>Cut a strip of 2.5 × 20 cm along the warp. Cut one more along the weft.</li>
          <li>Put the strip on a box, next to the guide. Slowly push it over the edge.</li>
          <li>Stop when the tip of the strip touches the 41.5° line.</li>
          <li>Measure the overhang: the length of the strip past the edge.</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label="Overhang (mm)" pair>
          <NumberField aria-label="Overhang, warp" axis="warp" unit="mm" step={0.5} precision={1} bind:value={measurements.overhangWarp} {...field('overhangWarp', 'bending')} />
          <NumberField aria-label="Overhang, weft" axis="weft" unit="mm" step={0.5} precision={1} bind:value={measurements.overhangWeft} {...field('overhangWeft', 'bending')} />
        </Prop>
      </div>
      {@render errors('bending', SECTIONS.bending)}
      <p class="result" aria-live="polite">
        Bending length: <span class="data">{fixed(values?.bendingLengthWarp, 1)} mm</span> (warp),
        <span class="data">{fixed(values?.bendingLengthWeft, 1)} mm</span> (weft).
        Bending: <span class="data">{fixed(values?.bendWarp, 2)} µN·m</span> (warp),
        <span class="data">{fixed(values?.bendWeft, 2)} µN·m</span> (weft).
      </p>
    </section>

    <section aria-labelledby="{uid}-stretch">
      <h3 id="{uid}-stretch">3. Stretch</h3>
      <div class="guide">
        <MeasurePicture kind="stretch" label="A strip of fabric hangs from a clip, with two marks and a weight" />
        <ol>
          <li>Cut a strip of 5 × 30 cm along the warp. Cut one more along the weft.</li>
          <li>Draw two marks across the strip, 10 cm apart.</li>
          <li>Hang the strip from a clip at its top end.</li>
          <li>Hang a weight of 500 g from a clip at its bottom end. Weigh the weight and the clip together.</li>
          <li>Measure the distance between the marks.</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label="Weight (g)" pair>
          <NumberField aria-label="Weight, warp" axis="warp" unit="g" step={1} precision={1} bind:value={measurements.stretchWarp.mass} {...field('stretchWarpMass', 'stretch')} />
          <NumberField aria-label="Weight, weft" axis="weft" unit="g" step={1} precision={1} bind:value={measurements.stretchWeft.mass} {...field('stretchWeftMass', 'stretch')} />
        </Prop>
        <Prop label="Distance (mm)" pair>
          <NumberField aria-label="Distance, warp" axis="warp" unit="mm" step={0.5} precision={1} bind:value={measurements.stretchWarp.length} {...field('stretchWarpLength', 'stretch')} />
          <NumberField aria-label="Distance, weft" axis="weft" unit="mm" step={0.5} precision={1} bind:value={measurements.stretchWeft.length} {...field('stretchWeftLength', 'stretch')} />
        </Prop>
      </div>
      {@render errors('stretch', SECTIONS.stretch)}
      <p class="result" aria-live="polite">
        Stretch: <span class="data">{percent(values?.strainWarp)} %</span> (warp),
        <span class="data">{percent(values?.strainWeft)} %</span> (weft), at
        <span class="data">{fixed(values?.loadWarp == null ? null : gfPerCm(values.loadWarp), 0)}</span> and
        <span class="data">{fixed(values?.loadWeft == null ? null : gfPerCm(values.loadWeft), 0)} gf/cm</span>.
        Stretch stiffness: <span class="data">{fixed(values?.stretchWarp, 0)} N/m</span> (warp),
        <span class="data">{fixed(values?.stretchWeft, 0)} N/m</span> (weft).
      </p>
    </section>

    <section aria-labelledby="{uid}-bias">
      <h3 id="{uid}-bias">4. Bias</h3>
      <div class="guide">
        <MeasurePicture kind="bias" label="A strip cut on the bias hangs from a clip, with two marks and a small weight" />
        <ol>
          <li>Cut a strip of 5 × 30 cm at 45° to the warp (on the bias).</li>
          <li>Draw two marks across the strip, 10 cm apart.</li>
          <li>Hang the strip as before. Hang a weight of 25 g from its bottom clip.</li>
          <li>Measure the distance between the marks.</li>
        </ol>
      </div>
      <div class="fields">
        <Prop label="Weight">
          <NumberField axis="bias" unit="g" step={1} precision={1} bind:value={measurements.bias.mass} {...field('biasMass', 'bias')} />
        </Prop>
        <Prop label="Distance">
          <NumberField axis="bias" unit="mm" step={0.5} precision={1} bind:value={measurements.bias.length} {...field('biasLength', 'bias')} />
        </Prop>
      </div>
      {@render errors('bias', SECTIONS.bias)}
      <p class="result" aria-live="polite">
        Bias stretch: <span class="data">{percent(values?.strainBias)} %</span> at
        <span class="data">{fixed(values?.loadBias == null ? null : gfPerCm(values.loadBias), 0)} gf/cm</span>.
        Shear: <span class="data">{fixed(values?.shear, 1)} N/m</span> (G = 123 / EB5 at 5 gf/cm).
      </p>
    </section>
  </div>

  {#snippet footer()}
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant="primary" onclick={add}>Add fabric</Button>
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
