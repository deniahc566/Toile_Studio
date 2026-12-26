<!--
Change a pattern in the inspector (v2 ticket 29): move a dart, slash and spread, princess seam.
While one is open, a press or a drag on the pattern gives its places, and the canvas draws what
the engine would make. Each place also has a number field. Apply is one command: one undo step.
-->
<script lang="ts">
  import { Button, InspectorSection, NumberField, Prop, SegmentedControl, Slider, Toggle } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { Command, DartId, PieceId, Point, PreviewInfo } from '../generated/toile_web.js';
  import { errorText, plain, t } from '../i18n/i18n.svelte.js';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';
  import type { ToolPointer } from '../pattern/tools.svelte.js';

  import TraceForm from './TraceForm.svelte';

  let { editor, view }: { editor: Editor; view: PatternView } = $props();

  type Open = { piece: PieceId } & ({ kind: 'dart'; dart: DartId } | { kind: 'slash' } | { kind: 'princess' } | { kind: 'trace' });

  let open = $state.raw<Open | null>(null);
  /** Where the dart or the princess seam goes: mm along the outline. Null: not chosen yet. */
  let at = $state<number | null>(null);
  let share = $state(100);
  let lines = $state<'even' | 'drawn'>('even');
  let count = $state(3);
  let across = $state(false);
  let flip = $state(false);
  /** The ends of the drawn lines, mm along the outline, two for each line. */
  let ends = $state<number[]>([]);
  let spread = $state<'angle' | 'distance'>('angle');
  let amount = $state(8);
  /** One amount for each line; empty: `amount` for all. */
  let each = $state<number[]>([]);
  let smooth = $state(true);
  /** How near the outline a finger must be for its drag to move a place, CSS px. */
  const GRAB = 24;
  /** The last press gave the end that a drag moves. */
  let dragged = 0;

  const dart = $derived(editor.selectedDartInfo.length === 1 ? editor.selectedDartInfo[0] : null);
  const piece = $derived(editor.selectedPieces.length === 1 ? editor.selectedPieces[0] : null);
  const lineCount = $derived(lines === 'even' ? count : Math.floor(ends.length / 2));
  const most = $derived(spread === 'angle' ? 45 : 200);

  const command = $derived.by((): Command | null => {
    if (!open) return null;
    if (open.kind === 'trace') return null;
    const id = open.piece;
    // The places along the outline are on other points after an edit or an undo.
    void editor.pieces;
    if (open.kind === 'dart') {
      return at === null ? null : { type: 'moveDart', piece: id, dart: open.dart, at, share: share / 100 };
    }
    if (open.kind === 'princess') {
      const name = editor.pieces.find((p) => p.id === id)?.name ?? '';
      return at === null ? null : { type: 'princessSeam', piece: id, at, sideName: t('change.sideName', { name }) };
    }
    if (lineCount === 0) return null;
    const points: Point[] = [];
    if (lines === 'drawn') {
      for (let i = 0; i < lineCount; i++) {
        const [from, to] = [view.pointAlong(id, ends[2 * i]), view.pointAlong(id, ends[2 * i + 1])];
        if (from && to) points.push(from, to);
      }
    }
    const amounts = each.length ? Array.from({ length: lineCount }, (_, i) => each[i] ?? amount) : [amount];
    return { type: 'slashSpread', piece: id, lines: points, count, across, flip, amounts, parallel: spread === 'distance', smooth };
  });

  /** What the canvas draws: the last command that was sent to it. */
  let preview = $state.raw<{ command: Command | null; info: PreviewInfo | null; error: string | null }>({
    command: null,
    info: null,
    error: null,
  });
  let frame = 0;

  /** One preview for each frame at most: a drag gives more places than the engine can follow. */
  function show(): void {
    frame = 0;
    const next = command;
    try {
      preview = { command: next, info: view.preview(next), error: null };
    } catch (error) {
      preview = { command: next, info: null, error: errorText(error, 'change.failed') };
    }
  }

  // Also after a change of the project (an undo): the command is made again.
  $effect(() => {
    void command;
    // The trace form draws its own preview.
    if (open?.kind !== 'trace') frame ||= requestAnimationFrame(show);
  });
  $effect(() => () => cancelAnimationFrame(frame));

  $effect(() => {
    if (!open || open.kind === 'trace') return;
    const tools = view.tools;
    tools.picker = pick;
    tools.pickerGrabs = grabs;
    return () => {
      tools.picker = null;
      tools.pickerGrabs = null;
      view.preview(null);
    };
  });

  $effect(() => {
    if (open && open.kind !== 'trace' && !editor.pieces.some((p) => p.id === open?.piece)) close();
  });

  function grabs(p: ToolPointer): boolean {
    if (!open || (open.kind === 'slash' && lines !== 'drawn')) return false;
    return (view.pick(open.piece, p.x, p.y)?.distance ?? Infinity) <= GRAB;
  }

  function pick(p: ToolPointer, drag: boolean): void {
    if (!open) return;
    const place = view.pick(open.piece, p.x, p.y);
    if (!place) return;
    const along = Math.round(place.at * 10) / 10;
    if (open.kind !== 'slash') at = along;
    else if (lines === 'drawn') {
      if (!drag) {
        dragged = ends.length;
        ends.push(along);
      } else ends[dragged] = along;
    }
  }

  function start(next: Open): void {
    at = null;
    share = 100;
    ends = [];
    each = [];
    open = next;
  }

  function close(): void {
    open = null;
  }

  function apply(): void {
    if (!open || !command || preview.error) return;
    const [change, id] = [command, open.piece];
    // `close` also after the person answers the question to leave the template.
    if (editor.changePattern(change, id, close)) close();
  }

  function chooseSpread(next: string): void {
    amount = next === 'angle' ? 8 : 40;
    each = [];
  }

  function onkeydown(event: KeyboardEvent): void {
    if (open && event.key === 'Escape' && !event.defaultPrevented) close();
  }
</script>

<svelte:window {onkeydown} />

{#if editor.canEdit}
  {#if open?.kind === 'trace'}
    <TraceForm {editor} {view} onclose={close} />
  {:else if open}
    <InspectorSection title={t(`change.${open.kind}`)}>
      {#if open.kind === 'slash'}
        <p class="note">{t('change.slashHelp')}</p>
        <SegmentedControl
          label={t('change.lines')}
          items={[
            { value: 'even', label: t('change.linesEven') },
            { value: 'drawn', label: t('change.linesDrawn') },
          ]}
          bind:value={lines}
        />
        {#if lines === 'even'}
          <Prop label={t('change.count')}>
            <NumberField step={1} precision={0} min={1} max={16} aria-label={t('change.count')} bind:value={count} />
          </Prop>
          <Toggle label={t('change.across')} bind:checked={across} />
          <Toggle label={t('change.flip')} bind:checked={flip} />
        {:else}
          <p class="note">{t('change.drawHelp')}</p>
          {#each ends as _, i (i)}
            {@const label = t(i % 2 ? 'change.lineTo' : 'change.lineFrom', { line: Math.floor(i / 2) + 1 })}
            <Prop {label}>
              <NumberField unit="mm" step={1} precision={1} min={0} aria-label={label} bind:value={ends[i]} />
            </Prop>
          {/each}
          <div class="actions">
            <Button onclick={() => ends.push(0)}>{t('change.addEnd')}</Button>
            <Button disabled={ends.length === 0} onclick={() => (ends.length = (Math.ceil(ends.length / 2) - 1) * 2)}>
              {t('change.removeLine')}
            </Button>
          </div>
        {/if}
        <SegmentedControl
          label={t('change.spreadBy')}
          items={[
            { value: 'angle', label: t('change.byAngle') },
            { value: 'distance', label: t('change.byDistance') },
          ]}
          bind:value={spread}
          onchange={chooseSpread}
        />
        <Slider
          label={t('change.amount')}
          unit={spread === 'angle' ? '°' : 'mm'}
          min={0}
          max={most}
          step={spread === 'angle' ? 0.5 : 1}
          aria-label={t('change.amount')}
          bind:value={amount}
        />
        <Prop label={t('change.amount')}>
          <NumberField
            unit={spread === 'angle' ? '°' : 'mm'}
            step={spread === 'angle' ? 0.5 : 1}
            precision={1}
            min={0}
            max={spread === 'angle' ? 90 : 600}
            aria-label={t('change.amountNumber')}
            bind:value={amount}
          />
        </Prop>
        <Toggle
          label={t('change.each')}
          bind:checked={() => each.length > 0, (on) => (each = on ? Array(lineCount).fill(amount) : [])}
        />
        {#if each.length}
          {#each { length: lineCount } as _, i (i)}
            {@const label = t('change.lineAmount', { line: i + 1 })}
            <Prop {label}>
              <NumberField
                unit={spread === 'angle' ? '°' : 'mm'}
                step={1}
                precision={1}
                min={0}
                aria-label={label}
                bind:value={() => each[i] ?? amount, (v) => (each[i] = v)}
              />
            </Prop>
          {/each}
        {/if}
        <Toggle label={t('change.smooth')} bind:checked={smooth} />
      {:else}
        {#if open.kind === 'princess'}
          <ol class="note">
            <li>{t('change.princessStep1')}</li>
            <li>{t('change.princessStep2')}</li>
            <li>{t('change.princessStep3')}</li>
          </ol>
        {:else}
          <p class="note">{t('change.dartHelp')}</p>
        {/if}
        <Prop label={t('change.place')}>
          <NumberField
            unit="mm"
            step={1}
            precision={1}
            min={0}
            aria-label={t('change.placeLabel')}
            bind:value={() => at ?? 0, (v) => (at = v)}
          />
        </Prop>
        {#if open.kind === 'dart'}
          <Prop label={t('change.share')}>
            <NumberField unit="%" step={5} precision={0} min={10} max={100} aria-label={t('change.shareLabel')} bind:value={share} />
          </Prop>
        {/if}
      {/if}

      <div role="status">
        {#if preview.error}
          <p class="note error">{preview.error}</p>
        {:else if preview.info}
          {#if open.kind === 'slash' && smooth}
            <p class="note">{t('change.smoothed', { distance: plain(Math.round(preview.info.smoothed * 10) / 10) })}</p>
          {/if}
          {#if preview.info.difference >= 0.5}
            <p class="note">{t('change.difference', { distance: plain(Math.round(preview.info.difference * 10) / 10) })}</p>
          {/if}
        {/if}
      </div>
      <div class="actions">
        <Button variant="primary" disabled={!command || !!preview.error} onclick={apply}>{t('change.apply')}</Button>
        <Button onclick={close}>{t('common.cancel')}</Button>
      </div>
    </InspectorSection>
  {:else if dart || piece || editor.selectedSegments.length > 0}
    <InspectorSection title={t('change.title')}>
      <div class="actions">
        {#if dart}
          <Button onclick={() => dart && start({ kind: 'dart', piece: dart.piece, dart: dart.id })}>{t('change.dart')}</Button>
        {/if}
        {#if piece}
          <Button onclick={() => piece && start({ kind: 'slash', piece: piece.id })}>{t('change.slash')}</Button>
          <Button onclick={() => piece && start({ kind: 'princess', piece: piece.id })}>{t('change.princess')}</Button>
        {/if}
        <Button onclick={() => start({ kind: 'trace', piece: piece?.id ?? editor.selectedPieces[0]?.id ?? 0 })}>{t('trace.title')}</Button>
      </div>
      {#if piece?.tracedFrom && !piece.lining}
        <p class="note">{t('trace.from', { names: piece.tracedFrom.join(', ') })}</p>
      {/if}
    </InspectorSection>
  {/if}
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
    padding-top: var(--space-1);
  }
  .note {
    margin: 0;
    padding-block: var(--space-1);
    color: var(--ink-muted);
  }
  ol.note {
    padding-inline-start: var(--space-4);
  }
  .error {
    color: var(--status-danger);
  }
</style>
