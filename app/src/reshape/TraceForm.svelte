<!--
Trace a new piece from others (v2 ticket 30): a facing, a yoke, a pocket bag. A tap on an edge or
an inner line adds it, a second tap takes it out; the canvas draws the chosen lines and the piece
that the engine would make. Apply is one command: one undo step.
-->
<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import { Button, IconButton, InspectorSection, NumberField, Prop, SegmentedControl, Select, Toggle } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { Command, TracePart } from '../generated/toile_web.js';
  import { errorText, num, t } from '../i18n/i18n.svelte.js';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';
  import type { ToolPointer } from '../pattern/tools.svelte.js';

  let { editor, view, onclose }: { editor: Editor; view: PatternView; onclose: () => void } = $props();

  const same = (a: TracePart, b: TracePart) => a.piece === b.piece && a.edge === b.edge && a.line === b.line;

  /** What was selected when the panel opened is chosen already. */
  function selected(): TracePart[] {
    const out: TracePart[] = [];
    for (const s of editor.selectedSegmentInfo) {
      const part: TracePart = s.line === undefined ? { piece: s.piece, edge: s.start, offset: 0 } : { piece: s.piece, line: s.line, offset: 0 };
      if (!out.some((p) => same(p, part))) out.push(part);
    }
    return out;
  }

  let parts = $state(selected());
  let shape = $state<'band' | 'closed'>('band');
  let width = $state(50);
  let sew = $state(true);

  const named = $derived(new Map(editor.pieces.map((piece) => [piece.id, piece])));

  /** "Front: edge 1, 12.3 cm". */
  function label(part: TracePart): string {
    const piece = named.get(part.piece);
    if (!piece) return '';
    if (part.line !== undefined) {
      const at = (piece.internalLines ?? []).findIndex((l) => l.id === part.line);
      const line = piece.internalLines?.[at];
      const length = line?.segments.reduce((sum, s) => sum + s.length, 0) ?? 0;
      return t('trace.line', { piece: piece.name, number: at + 1, length: num(length, 0) });
    }
    const at = piece.segments.findIndex((s) => s.start === part.edge);
    return t('trace.edge', { piece: piece.name, number: at + 1, length: num(piece.segments[at]?.length ?? 0, 0) });
  }

  /** Every edge and inner line, for the keyboard. */
  const all = $derived(
    editor.pieces.flatMap((piece) => [
      ...piece.segments.map((s): TracePart => ({ piece: piece.id, edge: s.start, offset: 0 })),
      ...(piece.internalLines ?? []).map((l): TracePart => ({ piece: piece.id, line: l.id, offset: 0 })),
    ]),
  );
  const key = (part: TracePart) => `${part.piece}:${part.edge ?? ''}:${part.line ?? ''}`;
  const items = $derived(
    all.filter((part) => !parts.some((p) => same(p, part))).map((part) => ({ value: key(part), label: label(part) })),
  );

  function add(value: string) {
    const part = all.find((p) => key(p) === value);
    if (part) parts.push(part);
  }

  // An undo or a delete can take a chosen edge away.
  const chosen = $derived(parts.filter((part) => all.some((p) => same(p, part))));

  const command = $derived.by((): Command | null => {
    if (chosen.length === 0) return null;
    const first = named.get(chosen[0].piece)?.name ?? '';
    return {
      type: 'tracePiece',
      parts: chosen.map((part) => ({ ...part, offset: shape === 'closed' ? part.offset : 0 })),
      width: shape === 'band' ? width : 0,
      sew,
      name: t(shape === 'band' ? 'trace.facingName' : 'trace.pieceName', { piece: first }),
    };
  });

  let preview = $state.raw<{ command: Command | null; error: string | null }>({ command: null, error: null });
  let frame = 0;

  function show(): void {
    frame = 0;
    const next = command;
    try {
      view.preview(next);
      preview = { command: next, error: null };
    } catch (error) {
      preview = { command: next, error: errorText(error, 'change.failed') };
    }
  }

  // Also after a change of the project (an undo): the command is made again.
  $effect(() => {
    void command;
    void editor.pieces;
    frame ||= requestAnimationFrame(show);
  });

  $effect(() => {
    const tools = view.tools;
    tools.picker = pick;
    tools.pickerGrabs = () => false;
    return () => {
      cancelAnimationFrame(frame);
      tools.picker = null;
      tools.pickerGrabs = null;
      view.preview(null);
    };
  });

  function pick(p: ToolPointer, drag: boolean): void {
    if (drag) return;
    const part = view.tracePick(p.x, p.y);
    if (!part) return;
    const at = parts.findIndex((other) => same(other, part));
    if (at < 0) parts.push(part);
    else parts.splice(at, 1);
  }

  function apply(): void {
    if (!command || preview.error) return;
    if (editor.tracePiece(command, onclose)) onclose();
  }
</script>

<InspectorSection title={t('trace.title')}>
  <p class="note">{t('trace.help')}</p>
  <SegmentedControl
    label={t('trace.shape')}
    items={[
      { value: 'band', label: t('trace.shapeBand') },
      { value: 'closed', label: t('trace.shapeClosed') },
    ]}
    bind:value={shape}
  />
  {#if shape === 'band'}
    <Prop label={t('trace.width')}>
      <NumberField unit="mm" step={5} precision={1} min={5} max={1000} aria-label={t('trace.width')} bind:value={width} />
    </Prop>
  {/if}
  <ul class="parts" aria-label={t('trace.chosen')}>
    {#each chosen as part (key(part))}
      {@const name = label(part)}
      <li>
        <span>{name}</span>
        <IconButton icon={X} label={t('trace.remove', { name })} onclick={() => parts.splice(parts.indexOf(part), 1)} />
      </li>
      {#if shape === 'closed'}
        <li>
          <Prop label={t('trace.offset')}>
            <NumberField unit="mm" step={5} precision={1} min={-500} max={500} aria-label={t('trace.offsetOf', { name })} bind:value={part.offset} />
          </Prop>
        </li>
      {/if}
    {/each}
  </ul>
  <Select {items} label={t('trace.add')} placeholder={t('trace.addHint')} bind:value={() => '', add} />
  <Toggle label={t('trace.sew')} bind:checked={sew} />
  <p class="note">{t('trace.noFollow')} {t('trace.inside')}</p>
  <div role="status">
    {#if preview.error}
      <p class="note error">{preview.error}</p>
    {/if}
  </div>
  <div class="actions">
    <Button variant="primary" disabled={!command || !!preview.error} onclick={apply}>{t('change.apply')}</Button>
    <Button onclick={onclose}>{t('common.cancel')}</Button>
  </div>
</InspectorSection>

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
  .error {
    color: var(--status-danger);
  }
  .parts {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .parts li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .parts span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
