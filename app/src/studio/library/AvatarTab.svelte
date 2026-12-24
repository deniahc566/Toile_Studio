<!--
The Model tab of the library (ticket 44, v2 ticket 02): the avatar's body.

- What the 3D view shows (v2 ticket 22): a person (the default) or the mannequin, and for a person the skin tone and a woman's hair. These are view settings, kept on this device: not in the project, not in undo.

- The kind of body (female or male: v2 ticket 16; a change is one undo step that gives the new kind's body of the same size; the male body has no under-bust).
- Presets: the sizes of the kind's size chart and the bodies the project keeps ("Save as my body").
- The main measurements (height, bust, waist, hip) and, in the "More measurements" fold, the
  details (neck, shoulder width, back length, arm length, upper arm, under-bust, thigh, crotch
  height). The details follow the main measurements (the engine links them: changeBody); a detail
  that the user set has a mark and a button that links it again (resetBodyDetail).
- Each field shows what the generated body measures when it differs (as CLO's difference
  display), and its plausible range for this body (bodyRanges) as its limits.

Each change is one command and one undo step (body.ts): the shown design's body (setDesignSize:
its pieces are drafted again) or, without a design, the project's mannequin (setMannequin). The
3D view makes the avatar of the new body; the placed pieces and the cloth follow it.
-->
<script lang="ts">
  import Link from '@lucide/svelte/icons/link';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import Save from '@lucide/svelte/icons/save';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Badge, Button, ColorSwatch, IconButton, NumberField, Prop, SegmentedControl, TextField } from '@toile/ui';
  import { MAIN, bodyCommand, bodyDesign, detailsOf, kindCommand, measurementCommand, resetCommand, sameBody, sizeCommand, sizeOfBody } from '../../body.js';
  import type { EngineStore } from '../../engine.svelte.js';
  import { bodyRanges, sizeCharts, type BodyKind, type Mannequin, type MeasurementName } from '../../generated/toile_web.js';
  import { num, t, type MessageKey } from '../../i18n/i18n.svelte.js';
  import { HAIR_STYLES, MODELS, SKIN_TONES, type HairStyle, type ModelChoice, type SkinTone } from '../../person/choice.js';
  import { sampleMannequin } from '../../viewport/avatar.js';
  import type { ViewSettings } from '../../viewport/view-settings.svelte.js';
  import type { PersonStatus } from '../../viewport/viewport-view.svelte.js';

  interface Props {
    engine: EngineStore;
    /** The body of the avatar that the 3D view shows, and what that body measures (null before one shows). */
    shown?: Mannequin | null;
    measured?: Mannequin | null;
    /** The view settings: a person or the mannequin, the skin tone and the hair (v2 ticket 22). */
    settings: ViewSettings;
    /** Whether the 3D view shows the chosen person yet. */
    person?: PersonStatus;
  }
  let { engine, shown = null, measured = null, settings, person = 'off' }: Props = $props();

  const MODEL_NAMES: Record<ModelChoice, MessageKey> = { person: 'person.person', mannequin: 'person.mannequin' };
  const TONE_NAMES: Record<SkinTone, MessageKey> = { light: 'person.toneLight', medium: 'person.toneMedium', tan: 'person.toneTan', deep: 'person.toneDeep' };
  /** About how each tone looks on the body in the view (skin, not a theme color). */
  const TONE_COLORS: Record<SkinTone, string> = { light: '#d9ab8e', medium: '#bd8a6c', tan: '#97664a', deep: '#6a4434' };
  const HAIR_NAMES: Record<HairStyle, MessageKey> = { bun: 'person.hairBun', ponytail: 'person.hairPonytail' };

  const project = $derived(engine.snapshot?.project ?? null);
  const body = $derived(project?.mannequin ?? null);
  const ranges = $derived(body ? bodyRanges(body) : null);
  const chart = $derived(sizeCharts().find((c) => c.kind === (body?.kind ?? 'female')) ?? null);
  const design = $derived(project ? bodyDesign(project) : null);
  /** The preset the body is: the design's chart size, or the chart size or saved body with its values. */
  const preset = $derived.by(() => {
    if (!body || !chart) return '';
    if (design?.size?.type === 'chart' && design.size.chart === chart.id) return `size:${design.size.size}`;
    const size = sizeOfBody(body, chart.id, chart.sizes);
    if (size) return `size:${size}`;
    const saved = project?.bodies.find((b) => sameBody(b.measurements, body));
    return saved ? `body:${saved.name}` : '';
  });
  const atDefault = $derived(body ? sameBody(body, sampleMannequin(body.kind)) && !body.set?.length : true);

  let more = $state(false);
  let name = $state('');

  /** The name of each measurement, and its field's name (with "avatar"). */
  const NAMES: Record<MeasurementName, [MessageKey, MessageKey]> = {
    height: ['body.height', 'body.heightLabel'],
    bust: ['body.bust', 'body.bustLabel'],
    waist: ['body.waist', 'body.waistLabel'],
    hip: ['body.hip', 'body.hipLabel'],
    neck: ['body.neck', 'body.neckLabel'],
    shoulder: ['body.shoulder', 'body.shoulderLabel'],
    backLength: ['body.backLength', 'body.backLengthLabel'],
    armLength: ['body.armLength', 'body.armLengthLabel'],
    upperArm: ['body.upperArm', 'body.upperArmLabel'],
    underBust: ['body.underBust', 'body.underBustLabel'],
    thigh: ['body.thigh', 'body.thighLabel'],
    crotchHeight: ['body.crotchHeight', 'body.crotchHeightLabel'],
  };
  /** A man's bust is his chest. */
  const male = $derived(body?.kind === 'male');
  const label = (m: MeasurementName) => t(male && m === 'bust' ? 'body.chest' : NAMES[m][0]);
  const fieldLabel = (m: MeasurementName) => t(male && m === 'bust' ? 'body.chestLabel' : NAMES[m][1]);
  /** What the shown avatar's body measures, if it is this body's avatar and differs by 0.1 cm or more. */
  function onBody(m: MeasurementName): string | null {
    if (!body || !measured || !shown || !sameBody(shown, body)) return null;
    return Math.abs(measured[m] - body[m]) >= 0.1 ? t('body.measured', { value: num(measured[m], 1) }) : null;
  }

  function dispatch(command: ReturnType<typeof bodyCommand> | null) {
    if (command) engine.dispatch(command);
  }
  function set(m: MeasurementName, value: number) {
    if (project) dispatch(measurementCommand(project, m, value));
  }
  function choose(value: string) {
    if (!project || !chart || value === preset) return;
    if (value.startsWith('size:')) dispatch(sizeCommand(project, chart.id, value.slice(5)));
    else {
      const saved = project.bodies.find((b) => `body:${b.name}` === value);
      if (saved) dispatch(bodyCommand(project, saved.measurements));
    }
  }
  function chooseKind(value: string) {
    if (project) dispatch(kindCommand(project, value as BodyKind, sizeCharts()));
  }
  function save() {
    if (!body) return;
    engine.dispatch({ type: 'saveBody', name: name.trim() || t('body.defaultName'), measurements: body });
    name = '';
  }
  function reset() {
    if (project && !atDefault) dispatch(bodyCommand(project, { ...sampleMannequin(body?.kind) }));
  }
</script>

{#snippet field(m: MeasurementName)}
  {#if body && ranges}
    {@const [min, max] = ranges[m]}
    {@const isSet = body.set?.includes(m) ?? false}
    {@const onTheBody = onBody(m)}
    <Prop label={label(m)}>
      <div class="value">
        <NumberField
          aria-label={fieldLabel(m)}
          unit="cm"
          {min}
          {max}
          step={0.5}
          precision={1}
          bind:value={() => body[m], (value) => set(m, value)}
        />
        {#if isSet}
          <IconButton icon={Link} label={t('body.reset', { name: label(m) })} onclick={() => project && dispatch(resetCommand(project, m))} />
        {/if}
      </div>
      {#if isSet || onTheBody}
        <p class="hint" data-measurement={m}>
          {#if isSet}<Badge>{t('body.setMark')}</Badge>{/if}
          {#if onTheBody}<span>{onTheBody}</span>{/if}
        </p>
      {/if}
    </Prop>
  {/if}
{/snippet}

<div class="fields look">
  <Prop label={t('person.show')}>
    <SegmentedControl
      label={t('person.show')}
      items={MODELS.map((value) => ({ value, label: t(MODEL_NAMES[value]) }))}
      value={settings.model}
      onchange={(value) => settings.setModel(value as ModelChoice)}
    />
  </Prop>
  {#if settings.model === 'person'}
    <Prop label={t('person.tone')}>
      <div class="tl-row" role="group" aria-label={t('person.tone')}>
        {#each SKIN_TONES as tone (tone)}
          <ColorSwatch color={TONE_COLORS[tone]} name={t(TONE_NAMES[tone])} pressed={settings.tone === tone} onclick={() => settings.setTone(tone)} />
        {/each}
      </div>
    </Prop>
    {#if body?.kind !== 'male'}
      <Prop label={t('person.hair')}>
        <SegmentedControl
          label={t('person.hair')}
          items={HAIR_STYLES.map((value) => ({ value, label: t(HAIR_NAMES[value]) }))}
          value={settings.hair}
          onchange={(value) => settings.setHair(value as HairStyle)}
        />
      </Prop>
    {/if}
  {/if}
</div>
<p class="note status" role="status" data-person={person}>{#if person === 'loading'}{t('person.loading')}{:else if person === 'failed'}{t('person.failed')}{/if}</p>

{#if body && project}
  <div class="fields">
    <Prop label={t('body.kind')}>
      <SegmentedControl
        label={t('body.kind')}
        items={[
          { value: 'female', label: t('body.female') },
          { value: 'male', label: t('body.male') },
        ]}
        value={body.kind ?? 'female'}
        onchange={chooseKind}
      />
    </Prop>
    {#if chart}
      <Prop label={t('body.sizes')}>
        <SegmentedControl
          label={t('body.sizes')}
          items={chart.sizes.map((s) => ({ value: `size:${s}`, label: s }))}
          value={preset.startsWith('size:') ? preset : ''}
          onchange={choose}
        />
      </Prop>
    {/if}
    {#each MAIN as m (m)}
      {@render field(m)}
    {/each}
  </div>
  <details class="more" bind:open={more}>
    <summary>{t('body.more')}</summary>
    <div class="fields">
      {#each detailsOf(body.kind) as m (m)}
        {@render field(m)}
      {/each}
    </div>
  </details>
  <p class="note">{t('body.note')}</p>

  <h3 class="heading">{t('body.myBodies')}</h3>
  {#if project.bodies.length > 0}
    <ul class="bodies">
      {#each project.bodies as saved (saved.name)}
        <li>
          <Button variant={preset === `body:${saved.name}` ? 'primary' : 'default'} aria-pressed={preset === `body:${saved.name}`} onclick={() => choose(`body:${saved.name}`)}>{saved.name}</Button>
          <IconButton icon={Trash2} label={t('body.delete', { name: saved.name })} onclick={() => engine.dispatch({ type: 'deleteBody', name: saved.name })} />
        </li>
      {/each}
    </ul>
  {/if}
  <div class="save">
    <TextField aria-label={t('body.name')} placeholder={t('body.defaultName')} bind:value={name} maxlength={80} />
    <Button icon={Save} onclick={save}>{t('body.save')}</Button>
  </div>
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
  .value {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    min-width: 0;
  }
  .value > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }
  .hint {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
    margin: var(--space-1) 0 0;
    color: var(--ink-muted);
  }
  .more {
    margin-top: var(--space-3);
  }
  .more > summary {
    cursor: pointer;
    min-height: var(--tl-h);
    display: flex;
    align-items: center;
    font-weight: 600;
  }
  .note {
    margin: var(--space-3) 0;
    color: var(--ink-muted);
  }
  .look {
    margin-bottom: var(--space-3);
  }
  .status:empty {
    margin: 0;
  }
  .heading {
    margin: var(--space-3) 0 var(--space-2);
    font-size: var(--tl-font);
    font-weight: 600;
  }
  .bodies {
    display: grid;
    gap: var(--space-1);
    margin: 0 0 var(--space-2);
    padding: 0;
    list-style: none;
  }
  .bodies li {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .save {
    display: flex;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }
  .save > :global(:first-child) {
    flex: 1;
    min-width: 0;
  }
</style>
