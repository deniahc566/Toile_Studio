<!--
The sizes of a pattern (v2 ticket 33) in the inspector. A design that follows its template has one
button, Grade by hand. A detached design or a drawn pattern has its size table: the size on the
avatar, the nest view, the list of sizes (names, order, base size) and, for the selected points,
their step from each size to the next. A step is typed here or dragged on the nest, and copied
from a point or a piece to another, mirrored if wanted. Each change is one command and one undo
step.
-->
<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste';
  import Copy from '@lucide/svelte/icons/copy';
  import Plus from '@lucide/svelte/icons/plus';
  import Star from '@lucide/svelte/icons/star';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, IconButton, InspectorSection, NumberField, Prop, SegmentedControl, Select, TextField, Toggle } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import { Engine, type Point } from '../generated/toile_web.js';
  import { shownDesign } from '../design/design.js';
  import { t } from '../i18n/i18n.svelte.js';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';
  import { evenSteps, gradingUi, nextSizeName, rowStep, sameRow } from './grading.svelte.js';

  let { editor, engine, view }: { editor: Editor; engine: EngineStore; view: PatternView } = $props();

  const project = $derived(engine.snapshot?.project ?? null);
  const grading = $derived(project?.grading ?? null);
  const names = $derived(grading?.sizes ?? []);
  const live = $derived(shownDesign(project?.designs ?? [])?.live ?? false);
  const points = $derived(editor.selectedPointInfo);
  const piece = $derived(editor.selectedPieces.length === 1 && points.length === 0 ? editor.selectedPieces[0].id : null);
  /** The steps of each selected point. */
  const steps: Point[][] = $derived.by(() => {
    void engine.snapshot;
    const core = engine.core;
    if (!(core instanceof Engine) || names.length < 2) return [];
    return points.map((point) => core.stepsOf(point.id)).filter((s) => s != null);
  });
  const key = $derived(points.map((point) => point.id).join(' '));

  let editing = $state(false);
  let perSize = $state(false);

  const rows = $derived(names.slice(1).map((to, i) => ({ row: i, label: t('grade.stepRow', { from: names[i], to }) })));
  /** The step that the one field shows: from the base size to the next one (or the last step). */
  const stepRow = $derived(Math.max(0, Math.min(grading?.base ?? 0, names.length - 2)));

  function add() {
    if (engine.dispatch({ type: 'setSizes', sizes: ['S', 'M', 'L'].map((name) => ({ name })), base: 1 })) view.setNest(true);
  }

  function byHand() {
    engine.dispatch({ type: 'gradeByHand' }, () => view.setNest(true));
  }

  /** The table as it is, each size with its place, for a change of one thing. */
  const entries = () => names.map((name, from) => ({ name, from }));

  function setSizes(sizes: { name: string; from?: number }[], base: number): boolean {
    return engine.dispatch({ type: 'setSizes', sizes, base });
  }

  function rename(index: number, field: HTMLInputElement) {
    const name = field.value.trim();
    if (!grading || name === names[index]) return;
    const sizes = entries();
    sizes[index].name = name;
    if (!setSizes(sizes, grading.base)) field.value = names[index];
  }

  function move(index: number, by: -1 | 1) {
    if (!grading) return;
    const sizes = entries();
    const [size] = sizes.splice(index, 1);
    sizes.splice(index + by, 0, size);
    setSizes(sizes, sizes.findIndex((s) => s.from === grading.base));
  }

  function remove(index: number) {
    if (!grading) return;
    const sizes = entries().filter((s) => s.from !== index);
    const base = sizes.findIndex((s) => s.from === grading.base);
    setSizes(sizes, base < 0 ? Math.min(index, sizes.length - 1) : base);
  }

  function addSize() {
    if (grading) setSizes([...entries(), { name: nextSizeName(names) }], grading.base);
  }

  /** `row` null: the same step for each size. Only the typed axis: each point keeps its other. */
  function setStep(row: number | null, axis: { x: number } | { y: number }) {
    engine.dispatch({ type: 'setSteps', points: points.map((p) => p.id), ...axis, row });
  }

  function paste() {
    const { flipX, flipY } = gradingUi;
    if (points.length > 0 && gradingUi.point !== null) {
      engine.dispatch({ type: 'copySteps', from: gradingUi.point, to: points.map((p) => p.id), flipX, flipY });
    } else if (piece !== null && gradingUi.piece !== null) {
      engine.dispatch({ type: 'copyPieceSteps', from: gradingUi.piece, to: piece, flipX, flipY });
    }
  }

  /** Point and piece IDs of another project or design name other things here. */
  const scope = $derived(`${engine.opened} ${shownDesign(project?.designs ?? [])?.id ?? ''}`);

  function copy(source: { point: number } | { piece: number | null }) {
    if (gradingUi.scope !== scope) Object.assign(gradingUi, { scope, point: null, piece: null });
    Object.assign(gradingUi, source);
  }

  const canPaste = $derived(
    gradingUi.scope === scope && (points.length > 0
      ? gradingUi.point !== null && editor.point(gradingUi.point) !== undefined
      : piece !== null && gradingUi.piece !== null && editor.pieces.some((p) => p.id === gradingUi.piece)),
  );
</script>

{#snippet stepFields(label: string, row: number, all: boolean)}
  {@const value = rowStep(steps[0], row)}
  <!-- The name above the two fields: beside them the numbers do not fit in the inspector. -->
  <div class="step">
    <span>{label}</span>
    <div class="pair">
      <NumberField
        axis="weft"
        label="X"
        aria-label={t('grade.stepX', { row: label })}
        unit="mm"
        step={0.1}
        bind:value={() => value.x, (x) => setStep(all ? null : row, { x })}
      />
      <NumberField
        axis="warp"
        label="Y"
        aria-label={t('grade.stepY', { row: label })}
        unit="mm"
        step={0.1}
        bind:value={() => value.y, (y) => setStep(all ? null : row, { y })}
      />
    </div>
  </div>
{/snippet}

{#if editor.canEdit && project && project.pieceCount > 0}
  <InspectorSection title={t('grade.title')}>
    <div class="grading" data-testid="grading">
      {#if live}
        <p class="note">{t('grade.templateNote')}</p>
        <div class="actions"><Button onclick={byHand}>{t('grade.byHand')}</Button></div>
      {:else if !grading || names.length === 0}
        <p class="note">{t('grade.none')}</p>
        <div class="actions"><Button icon={Plus} onclick={add}>{t('grade.add')}</Button></div>
      {:else}
        <Prop label={t('grade.size')}>
          {#if names.length <= 5}
            <SegmentedControl
              label={t('grade.size')}
              items={names.map((label, i) => ({ value: String(i), label }))}
              value={String(grading.shown)}
              onchange={(size) => engine.dispatch({ type: 'showSize', size: Number(size) })}
            />
          {:else}
            <Select
              label={t('grade.size')}
              items={names.map((label, i) => ({ value: String(i), label }))}
              value={String(grading.shown)}
              onchange={(size) => engine.dispatch({ type: 'showSize', size: Number(size) })}
            />
          {/if}
        </Prop>
        <Toggle label={t('grade.nest')} checked={view.nest} onchange={(on) => view.setNest(on)} />
        <p class="note">{t('grade.baseNote', { size: names[grading.base] })}</p>
        {#if grading.gaps.length > 0}
          <p class="problem" data-testid="grade-gaps">{t('grade.gaps', { count: new Set(grading.gaps.map((g) => g.seam)).size })}</p>
        {/if}

        {#if points.length > 0 && steps.length === points.length}
          <h3 class="subtitle">{points.length === 1 ? t('grade.pointTitle') : t('grade.pointsTitle', { count: points.length })}</h3>
          {#key `${key} ${perSize}`}
            {#if perSize}
              {#each rows as { row, label } (row)}
                {@render stepFields(label, row, false)}
              {/each}
              {#if !rows.every(({ row }) => sameRow(steps, row))}
                <p class="note">{t('grade.differ')}</p>
              {/if}
            {:else}
              {@render stepFields(t('grade.step'), stepRow, true)}
              {#if !evenSteps(steps[0])}
                <p class="note" data-testid="grade-mixed">{t('grade.mixed')}</p>
              {:else if !sameRow(steps, stepRow)}
                <p class="note">{t('grade.differ')}</p>
              {/if}
            {/if}
          {/key}
          {#if names.length > 2}
            <Toggle label={t('grade.perSize')} bind:checked={perSize} />
          {/if}
          <p class="note">{t(grading.shown === grading.base ? 'grade.dragBase' : 'grade.drag', { size: names[grading.base] })}</p>
          {#if view.nest && grading.shown !== grading.base}
            <Toggle label={t('grade.oneSize')} bind:checked={gradingUi.oneSize} />
          {/if}
        {/if}

        {#if points.length > 0 || piece !== null}
          <div class="actions">
            {#if points.length === 1}
              <Button icon={Copy} onclick={() => copy({ point: points[0].id })}>{t('grade.copy')}</Button>
            {:else if points.length === 0}
              <Button icon={Copy} onclick={() => copy({ piece })}>{t('grade.copyPiece')}</Button>
            {/if}
            <Button icon={ClipboardPaste} disabled={!canPaste} onclick={paste}>
              {t(points.length > 0 ? 'grade.paste' : 'grade.pastePiece')}
            </Button>
          </div>
          {#if canPaste}
            <Toggle label={t('reshape.mirrorHorizontal')} bind:checked={gradingUi.flipX} />
            <Toggle label={t('reshape.mirrorVertical')} bind:checked={gradingUi.flipY} />
          {/if}
        {/if}

        <div class="actions">
          <Button aria-expanded={editing} onclick={() => (editing = !editing)}>{t('grade.edit')}</Button>
        </div>
        {#if editing}
          <ol class="sizes">
            {#each names as name, i (i)}
              <li class="size">
                <TextField
                  aria-label={t('grade.name', { number: i + 1 })}
                  value={name}
                  maxlength={12}
                  onkeydown={(event) => event.key === 'Enter' && rename(i, event.currentTarget)}
                  onblur={(event) => rename(i, event.currentTarget)}
                />
                <IconButton
                  icon={Star}
                  label={t('grade.base', { size: name })}
                  pressed={i === grading.base}
                  onclick={() => setSizes(entries(), i)}
                />
                <IconButton icon={ArrowUp} label={t('grade.up', { size: name })} disabled={i === 0} onclick={() => move(i, -1)} />
                <IconButton icon={ArrowDown} label={t('grade.down', { size: name })} disabled={i === names.length - 1} onclick={() => move(i, 1)} />
                <IconButton icon={Trash2} label={t('grade.delete', { size: name })} disabled={names.length === 1} onclick={() => remove(i)} />
              </li>
            {/each}
          </ol>
          <div class="actions">
            <Button icon={Plus} disabled={names.length >= 12} onclick={addSize}>{t('grade.addSize')}</Button>
            <Button variant="quiet-danger" icon={Trash2} onclick={() => setSizes([], 0)}>{t('grade.removeAll')}</Button>
          </div>
        {/if}
      {/if}
    </div>
  </InspectorSection>
{/if}

<style>
  .grading {
    display: grid;
    gap: var(--space-2);
  }
  .note,
  .problem,
  .subtitle {
    margin: 0;
  }
  .note {
    color: var(--ink-muted);
  }
  .problem {
    color: var(--status-danger);
  }
  .subtitle {
    font-size: var(--tl-label);
    font-weight: 600;
  }
  .step {
    display: grid;
    gap: var(--space-1);
  }
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-2);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
  }
  .sizes {
    display: grid;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .size {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .size :global(.tl-control) {
    flex: 1;
    min-width: 0;
  }
</style>
