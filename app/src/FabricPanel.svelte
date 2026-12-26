<!--
The fabric of the selected pieces in the inspector (ticket 18). "Fabric" puts a fabric of the
project on the pieces, or the default fabric; the "Add fabric" button (ticket 62: a button, so it is
not a second select) opens the grouped picker and adds a copy of a library fabric (a preset
measured in a textile lab) or of one of My fabrics, and puts it on the pieces. A fabric of the project has a name, a color
(the swatches or a color code: the 3D view shows its pieces in it) and physical properties in
real units. Each change is a command and one undo step; the project file keeps the fabrics.
"Measure a fabric" (ticket 26) opens MeasureFabricDialog: a fabric from the user's own measurements.
The Fabric list shows the fabrics of the project under "In this project"; the section of a measured
fabric shows the measurements and the date.
My fabrics (ticket 35): the fabrics of the user, kept on the device for all projects (MyFabrics).
"Save to My fabrics" keeps a copy of the project fabric. The Add fabric picker shows "My fabrics" above
the library's fabric types ("Light wovens" … "Heavy wovens", ticket 45): a choice adds a copy to the project and
puts it on the pieces (one undo step).
"Manage My fabrics" opens MyFabricsDialog (rename, delete).
-->
<script lang="ts">
  import { withoutLinings } from './pieces.js';
  import Ruler from '@lucide/svelte/icons/ruler';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import Trash from '@lucide/svelte/icons/trash-2';
  import Bookmark from '@lucide/svelte/icons/bookmark';
  import Library from '@lucide/svelte/icons/library';
  import Plus from '@lucide/svelte/icons/plus';
  import { Button, ColorSwatch, InspectorSection, NumberField, Prop, Select, TextField, toast } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import {
    FABRIC_COLORS,
    RANGES,
    bendingLengths,
    commonFabric,
    fabricById,
    fabricTypeName,
    parseColor,
    fabricTypeHeading,
    presetName,
    presetNotes,
    sameProperties,
    swatchName,
  } from './fabric/fabric.js';
  import { softForLeggings } from './design/design.js';
  import { num, plain, t, type MessageKey } from './i18n/i18n.svelte.js';
  import MeasureFabricDialog from './fabric/MeasureFabricDialog.svelte';
  import { changedSinceMeasured, formatDate } from './fabric/measure.js';
  import MyFabricsDialog from './fabric/MyFabricsDialog.svelte';
  import { MyFabrics } from './fabric/my-fabrics.svelte.js';
  import {
    defaultFabricPreset,
    fabricPresets,
    fabricTypes,
    measureFabric,
    type FabricPreset,
    type FabricProperties,
    type FabricSnapshot,
    type Quilt,
  } from './generated/toile_web.js';

  let {
    editor,
    engine,
    myFabrics = new MyFabrics(null),
  }: { editor: Editor; engine: EngineStore; myFabrics?: MyFabrics } = $props();

  const pieces = $derived(editor.selectedPieces);
  const fabrics = $derived(engine.snapshot?.project?.fabrics ?? []);
  /** The fabric of all the selected pieces: an ID, null (default), or undefined (different). */
  const common = $derived(commonFabric(pieces));
  const fabric = $derived(fabricById(fabrics, common));
  const softLeggings = $derived(softForLeggings(pieces, engine.snapshot!.project!));

  let presets: FabricPreset[] = [];
  function library(): FabricPreset[] {
    if (presets.length === 0) presets = fabricPresets();
    return presets;
  }
  const defaultPreset = $derived(editor.canEdit ? library().find((p) => p.key === defaultFabricPreset()) : undefined);
  /** The values that the selected pieces drape with. */
  const properties = $derived(fabric?.properties ?? (common === null ? defaultPreset?.properties : undefined));
  const lengths = $derived(properties ? bendingLengths(properties) : null);
  /** The engine's edge limit of the selected pieces' fabric (one fabric for all of them). */
  const edgeLimit = $derived(properties && pieces.length > 0 ? pieces[0].meshEdgeLimit : null);
  const longEdge = $derived(edgeLimit != null && pieces.some((piece) => piece.meshEdgeLength > edgeLimit));
  const source = $derived(fabric?.preset ? library().find((p) => p.key === fabric.preset) : common === null ? defaultPreset : undefined);
  /** A project fabric whose values are not its preset's now (ticket 64): edited, or the library changed after it was added. */
  const notLibraryValues = $derived(fabric != null && source != null && !sameProperties({ stretchLimit: 0, ...source.properties }, fabric.properties));

  const fabricItems = $derived([
    { value: 'default', label: t('fabric.defaultNamed', { name: defaultPreset ? presetName(defaultPreset.key) : t('fabric.library') }) },
    ...fabrics.map((f) => ({ value: String(f.id), label: f.name, group: t('fabric.inProject') })),
  ]);
  let measuring = $state(false);
  /** The measurements of a measured fabric (ticket 26), and if its values changed since. */
  const measured = $derived(
    fabric?.measurements
      ? {
          ...fabric.measurements,
          type: fabricTypes().some((type) => type.key === fabric.measurements?.fabricType)
            ? fabricTypeName(fabric.measurements.fabricType)
            : fabric.measurements.fabricType,
          changed: changedSinceMeasured(fabric.properties, measureFabric(fabric.measurements)),
        }
      : null,
  );
  /**
   * My fabrics above the library, the library under the heading of each fabric type (ticket 45; over 12
   * items the Select has a search field). A value of My fabrics starts with "my:" (a library key never
   * has a colon).
   */
  const libraryItems = $derived(
    editor.canEdit
      ? [
          ...myFabrics.items.map((f) => ({ value: `my:${f.id}`, label: f.name, group: t('fabric.mine') })),
          ...library().map((p) => ({ value: p.key, label: presetName(p.key), group: fabricTypeHeading(p.family) })),
        ]
      : [],
  );
  let managing = $state(false);
  let colorError: MessageKey | '' = $state('');

  /** The selected pieces that a choice of fabric goes to (not the linings of a selected part). */
  const toDress = () => withoutLinings(editor.selectedPieces).map((piece) => piece.id);

  function setFabric(value: string) {
    const ids = toDress();
    if (ids.length === 0) return;
    engine.dispatch({ type: 'setPieceFabric', pieces: ids, fabric: value === 'default' ? null : Number(value) });
  }

  function addFabric(key: string) {
    if (key.startsWith('my:')) {
      const mine = myFabrics.items.find((f) => `my:${f.id}` === key);
      if (mine) editor.addMyFabric(mine, toDress());
    } else if (key) {
      engine.dispatch({ type: 'addFabric', preset: key, name: presetName(key), pieces: toDress() });
    }
  }

  async function saveToMine(current: FabricSnapshot) {
    const saved = await myFabrics.save(current);
    if (saved) toast(t('fabric.savedToMine', { name: saved.name }));
  }

  function edit(current: FabricSnapshot, change: { name?: string; color?: string; properties?: Partial<FabricProperties> }) {
    if (change.name !== undefined && change.name === current.name) return;
    engine.dispatch({
      type: 'editFabric',
      fabric: current.id,
      name: change.name ?? current.name,
      color: change.color ?? current.color,
      properties: { ...current.properties, ...change.properties },
    });
  }

  function setColorCode(current: FabricSnapshot, text: string) {
    const color = parseColor(text);
    if (!color) {
      colorError = 'fabric.colorNotValid';
      return;
    }
    colorError = '';
    if (color !== current.color) edit(current, { color });
  }

  const QUILT_PATTERNS = [
    ['diamonds', 'quilt.diamonds'],
    ['squares', 'quilt.squares'],
    ['channels', 'quilt.channels'],
  ] as const;

  function setQuilt(current: FabricSnapshot, quilt: Quilt) {
    engine.dispatch({ type: 'setFabricQuilt', fabric: current.id, quilt });
  }

  function remove(current: FabricSnapshot) {
    engine.dispatch({ type: 'deleteFabric', fabric: current.id });
  }

</script>

{#if editor.canEdit && pieces.length > 0}
  <InspectorSection title={t('fabric.title')}>
    <Prop label={t('fabric.title')}>
      <Select
        items={fabricItems}
        value={common === undefined ? '' : common === null ? 'default' : String(common)}
        placeholder={t('fabric.different')}
        onchange={setFabric}
      />
    </Prop>
    <!-- One select for the pieces' fabric; Add fabric is a button that opens the grouped picker
         (ticket 62: two look-alike selects confused). -->
    <div class="tl-section__actions measure">
      <Select action={{ label: t('fabric.add'), icon: Plus }} items={libraryItems} onchange={addFabric} />
      <Button icon={Ruler} onclick={() => (measuring = true)}>{t('fabric.measure')}</Button>
      {#if myFabrics.available}
        <Button icon={Library} onclick={() => (managing = true)}>{t('fabric.manage')}</Button>
      {/if}
    </div>
    {#if softLeggings}
      <p class="note">{t('fabric.softForLeggings')}</p>
    {/if}

    {#if fabric}
      {#each [fabric] as current (current.id)}
        <Prop label={t('project.name')}>
          <TextField
            value={current.name}
            onkeydown={(event) => event.key === 'Enter' && edit(current, { name: event.currentTarget.value })}
            onblur={(event) => edit(current, { name: event.currentTarget.value })}
          />
        </Prop>
        <Prop label={t('fabric.color')}>
          <div class="swatches tl-row" role="group" aria-label={t('fabric.colorLabel')}>
            {#each FABRIC_COLORS as swatch (swatch.color)}
              <ColorSwatch
                color={swatch.color}
                name={swatchName(swatch)}
                pressed={current.color === swatch.color}
                onclick={() => edit(current, { color: swatch.color })}
              />
            {/each}
          </div>
        </Prop>
        <Prop label={t('fabric.colorCode')}>
          <TextField
            value={current.color}
            error={colorError ? t(colorError) : undefined}
            onkeydown={(event) => event.key === 'Enter' && setColorCode(current, event.currentTarget.value)}
            onblur={(event) => setColorCode(current, event.currentTarget.value)}
          />
        </Prop>
        <Prop label={t('fabric.weight')}>
          <NumberField
            aria-label={t('fabric.weight')}
            unit="g/m²"
            min={RANGES.density[0]}
            max={RANGES.density[1]}
            step={1}
            precision={1}
            bind:value={() => current.properties.density, (density) => edit(current, { properties: { density } })}
          />
        </Prop>
        <Prop label={t('fabric.stretch')} pair>
          <NumberField
            aria-label={t('fabric.stretchWarp')}
            axis="warp"
            unit="N/m"
            min={RANGES.stretch[0]}
            max={RANGES.stretch[1]}
            step={10}
            precision={0}
            bind:value={() => current.properties.stretchWarp, (stretchWarp) => edit(current, { properties: { stretchWarp } })}
          />
          <NumberField
            aria-label={t('fabric.stretchWeft')}
            axis="weft"
            unit="N/m"
            min={RANGES.stretch[0]}
            max={RANGES.stretch[1]}
            step={10}
            precision={0}
            bind:value={() => current.properties.stretchWeft, (stretchWeft) => edit(current, { properties: { stretchWeft } })}
          />
        </Prop>
        <Prop label={t('fabric.shear')}>
          <NumberField
            aria-label={t('fabric.shear')}
            axis="bias"
            unit="N/m"
            min={RANGES.shear[0]}
            max={RANGES.shear[1]}
            step={1}
            precision={1}
            bind:value={() => current.properties.shear, (shear) => edit(current, { properties: { shear } })}
          />
        </Prop>
        <Prop label={t('fabric.stretchLimit')}>
          <NumberField
            aria-label={t('fabric.stretchLimit')}
            unit="%"
            min={RANGES.stretchLimit[0]}
            max={RANGES.stretchLimit[1]}
            step={5}
            precision={0}
            bind:value={() => current.properties.stretchLimit ?? 0, (stretchLimit) => edit(current, { properties: { stretchLimit } })}
          />
        </Prop>
        <p class="note">{t('fabric.stretchLimitNote')}</p>
        <Prop label={t('fabric.bending')} pair>
          <NumberField
            aria-label={t('fabric.bendingWarp')}
            axis="warp"
            unit="µN·m"
            min={RANGES.bending[0]}
            max={RANGES.bending[1]}
            step={0.1}
            precision={2}
            bind:value={() => current.properties.bendWarp, (bendWarp) => edit(current, { properties: { bendWarp } })}
          />
          <NumberField
            aria-label={t('fabric.bendingWeft')}
            axis="weft"
            unit="µN·m"
            min={RANGES.bending[0]}
            max={RANGES.bending[1]}
            step={0.1}
            precision={2}
            bind:value={() => current.properties.bendWeft, (bendWeft) => edit(current, { properties: { bendWeft } })}
          />
        </Prop>
        <Prop label={t('fabric.thickness')}>
          <NumberField
            aria-label={t('fabric.thickness')}
            unit="mm"
            min={RANGES.thickness[0]}
            max={RANGES.thickness[1]}
            step={0.01}
            precision={2}
            bind:value={() => current.properties.thickness, (thickness) => edit(current, { properties: { thickness } })}
          />
        </Prop>
        {#if current.quilt}
          <!-- Keyed by the fabric, not by its quilt: a change keeps the controls and their focus. -->
          {#key current.id}
            <Prop label={t('fabric.quiltPattern')}>
              <Select
                items={QUILT_PATTERNS.map(([value, label]) => ({ value, label: t(label) }))}
                value={current.quilt.pattern}
                onchange={(pattern) => setQuilt(current, { ...current.quilt!, pattern: pattern as Quilt['pattern'] })}
              />
            </Prop>
            <Prop label={t('fabric.quiltSize')}>
              <NumberField
                aria-label={t('fabric.quiltSize')}
                unit="mm"
                min={20}
                max={200}
                step={5}
                precision={0}
                bind:value={() => current.quilt!.size, (size) => setQuilt(current, { ...current.quilt!, size })}
              />
            </Prop>
          {/key}
        {/if}
        <Prop label={t('fabric.friction')}>
          <NumberField
            aria-label={t('fabric.friction')}
            min={RANGES.friction[0]}
            max={RANGES.friction[1]}
            step={0.05}
            precision={2}
            bind:value={() => current.properties.friction, (friction) => edit(current, { properties: { friction } })}
          />
        </Prop>
      {/each}
    {:else if common === null && defaultPreset}
      <p class="note">{t('fabric.defaultNote', { name: presetName(defaultPreset.key) })}</p>
    {/if}

    {#if lengths}
      <p class="note" data-testid="bending-length">
        {t('fabric.bendingLength', { warp: num(lengths[0], 1), weft: num(lengths[1], 1) })}
      </p>
    {/if}
    {#if longEdge && edgeLimit != null}
      <p class="note warning" role="status">
        <TriangleAlert class="tl-icon" aria-hidden="true" />
        {t('fabric.coarseEdge', { limit: edgeLimit })}
      </p>
    {/if}
    {#if measured}
      <details class="source" data-testid="measurements">
        <summary>{t('fabric.measurements')}</summary>
        <p>{t('fabric.measuredOn', { date: formatDate(measured.date), type: measured.type })}</p>
        <dl>
          <dt>{t('fabric.square')}</dt>
          <dd>{t('fabric.grams', { value: plain(measured.square) })}</dd>
          <dt>{t('fabric.overhang')}</dt>
          <dd>{t('fabric.overhangValues', { warp: plain(measured.overhangWarp), weft: plain(measured.overhangWeft) })}</dd>
          <dt>{t('fabric.warpStrip')}</dt>
          <dd>{t('fabric.stripValue', { length: plain(measured.stretchWarp.length), mass: plain(measured.stretchWarp.mass) })}</dd>
          <dt>{t('fabric.weftStrip')}</dt>
          <dd>{t('fabric.stripValue', { length: plain(measured.stretchWeft.length), mass: plain(measured.stretchWeft.mass) })}</dd>
          <dt>{t('fabric.biasStrip')}</dt>
          <dd>{t('fabric.stripValue', { length: plain(measured.bias.length), mass: plain(measured.bias.mass) })}</dd>
        </dl>
        {#if measured.changed}
          <p>{t('fabric.changed')}</p>
        {/if}
      </details>
    {/if}
    {#if source}
      <details class="source">
        <summary>{t('fabric.source')}</summary>
        {#if notLibraryValues}
          <p>{t('fabric.notLibraryValues', { name: presetName(source.key) })}</p>
        {/if}
        <p>{presetNotes(source.key).source}</p>
        <p>{presetNotes(source.key).assumed}</p>
      </details>
    {/if}
    {#if fabric}
      {#each [fabric] as current (current.id)}
        <div class="tl-section__actions">
          {#if myFabrics.available}
            <Button icon={Bookmark} onclick={() => saveToMine(current)}>{t('fabric.saveToMine')}</Button>
          {/if}
          <Button icon={Trash} variant="quiet-danger" onclick={() => remove(current)}>{t('undo.deleteFabric')}</Button>
        </div>
      {/each}
    {/if}
  </InspectorSection>
  <MeasureFabricDialog bind:open={measuring} {engine} pieces={toDress()} {myFabrics} />
  <MyFabricsDialog bind:open={managing} {myFabrics} />
{/if}

<style>
  .swatches {
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
  }
  .note {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
  /* ink text: the warning colour is for the icon, it is too light for small text */
  .warning {
    display: flex;
    gap: var(--space-1);
    align-items: flex-start;
    color: var(--ink);
  }
  .warning :global(.tl-icon) {
    flex: none;
    color: var(--status-warning);
  }
  .source {
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
  .source summary {
    cursor: pointer;
    color: var(--ink);
  }
  .source p {
    margin: var(--space-1) 0 0;
  }
  .source dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-2);
    margin: var(--space-1) 0 0;
  }
  .source dd {
    margin: 0;
    color: var(--ink);
  }
  .measure {
    padding-top: var(--space-1);
  }
</style>
