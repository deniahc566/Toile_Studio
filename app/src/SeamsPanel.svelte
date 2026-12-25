<!--
The seams of the project in the inspector (ticket 10): the seams list (tag, the two pieces, the
two lengths; a danger Badge when the lengths are not equal), and the selected seam with Flip
direction and Delete seam. A side on the mirrored half of a folded piece says so, and a seam
between two folded pieces says that its mirror is sewn too (ticket 36). The list is a listbox: click selects, Cmd/Ctrl-click adds or removes
one, arrows move, Delete or Backspace deletes the selected seams, Esc clears the selection.
-->
<script lang="ts">
  import { t } from './i18n/i18n.svelte.js';
  import ArrowRightLeft from '@lucide/svelte/icons/arrow-right-left';
  import Combine from '@lucide/svelte/icons/combine';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Badge, Button, InspectorSection, NumberField, Prop } from '@toile/ui';
  import { formatLength } from './format.js';
  import type { ProjectSnapshot, SeamId, SeamSideSnapshot, SeamSnapshot } from './generated/toile_web.js';
  import type { Seams } from './seams.svelte.js';

  interface Props {
    seams: Seams;
    /** The sizes of the pattern and the seams that do not fit in one (v2 ticket 33). */
    sizes?: ProjectSnapshot['grading'];
    /** Joins the two pieces of a seam (v2 ticket 28). */
    onjoin?: (seam: SeamId) => void;
    /** Called when the person selects seams in the list (the app clears the piece selection). */
    onselect?: () => void;
  }
  let { seams, sizes, onjoin, onselect }: Props = $props();

  const gapsOf = (id: SeamId) => (sizes?.gaps ?? []).filter((gap) => gap.seam === id);
  const sizeName = (index: number) => sizes?.sizes[index] ?? '';

  const seam = $derived(seams.selectedSeams.length === 1 ? seams.selectedSeams[0] : null);

  /** The side a flat seam turns to when it gets an angle (v2 ticket 25): inside, as a facing. */
  let flatSide = $state(-1);
  const turnSide = $derived(!seam || seam.fold === 0 ? flatSide : Math.sign(seam.fold));
  const SIDES = [
    { label: 'seam.turnInside', sign: -1 },
    { label: 'seam.turnOutside', sign: 1 },
  ] as const;

  function turnToward(sign: number) {
    flatSide = sign;
    if (seam && seam.fold !== 0) seams.setFold(seam.id, sign * Math.abs(seam.fold));
  }

  let focusId: SeamId | null = $state(null);
  const tabId = $derived(
    seams.list.some((s) => s.id === focusId) ? focusId : (seams.selected[0] ?? seams.list[0]?.id ?? null),
  );
  const rows = new Map<SeamId, HTMLElement>();

  /** "Eased 3.9 mm" (side A is longer) or "Stretched 14.0 mm" (it is shorter, as a rib band): the planned difference, not a problem. */
  function easeLabel(row: SeamSnapshot): string {
    return row.signedDifference >= 0
      ? t('seam.eased', { difference: formatLength(row.signedDifference) })
      : t('seam.stretched', { difference: formatLength(-row.signedDifference) });
  }

  function register(id: SeamId) {
    return (element: HTMLElement) => {
      rows.set(id, element);
      return () => {
        if (rows.get(id) === element) rows.delete(id);
      };
    };
  }

  function choose(id: SeamId, add: boolean) {
    const selected = seams.selected;
    if (add) seams.select(selected.includes(id) ? selected.filter((s) => s !== id) : [...selected, id]);
    else seams.select([id]);
    onselect?.();
  }

  function moveTo(next: SeamSnapshot | undefined) {
    if (!next) return;
    focusId = next.id;
    rows.get(next.id)?.focus();
    choose(next.id, false);
  }

  function onkeydown(event: KeyboardEvent, index: number) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const list = seams.list;
    switch (event.key) {
      case 'ArrowDown':
        moveTo(list[index + 1]);
        break;
      case 'ArrowUp':
        moveTo(list[index - 1]);
        break;
      case 'Home':
        moveTo(list[0]);
        break;
      case 'End':
        moveTo(list[list.length - 1]);
        break;
      case ' ':
        choose(list[index].id, false);
        break;
      case 'Delete':
      case 'Backspace':
        if (!seams.deleteSelected()) return;
        rows.get(seams.list[Math.min(index, seams.list.length - 1)]?.id)?.focus();
        break;
      case 'Escape':
        if (seams.selected.length === 0) return;
        seams.clearSelection();
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  /** "Front, 260.0 mm", or "Front (mirrored half), 260.0 mm" for a side on the mirrored half. */
  function side(side: SeamSideSnapshot): string {
    return t(side.mirrored ? 'seam.sideMirrored' : 'seam.side', { piece: seams.pieceName(side.piece), length: formatLength(side.length) });
  }

  function pieces(seam: SeamSnapshot): string {
    const a = seams.pieceName(seam.a.piece);
    return seam.a.piece === seam.b.piece ? a : `${a} – ${seams.pieceName(seam.b.piece)}`;
  }
</script>

{#if seams.canEdit}
  <InspectorSection title={t('seams.title')}>
    {#if seams.list.length > 0}
      <ul class="seams" role="listbox" aria-label={t('seams.title')} aria-multiselectable="true">
        {#each seams.list as row, index (row.id)}
          <li
            {@attach register(row.id)}
            class="row tl-focusable"
            role="option"
            aria-selected={seams.selected.includes(row.id)}
            tabindex={row.id === tabId ? 0 : -1}
            data-testid="seam-row"
            data-seam={row.id}
            onfocus={() => (focusId = row.id)}
            onclick={(event) => {
              focusId = row.id;
              choose(row.id, event.metaKey || event.ctrlKey);
            }}
            onkeydown={(event) => onkeydown(event, index)}
          >
            <span class="line">
              <span class="tag tl-text-data-strong" style:--tag-color="var(--seam-{row.color + 1})">{row.tag}</span>
              <span class="pieces">{pieces(row)}</span>
              {#if row.unequal}
                <Badge tone="danger">Δ {formatLength(row.difference)}</Badge>
              {:else if row.ease}
                <Badge>{easeLabel(row)}</Badge>
              {/if}
              {#if gapsOf(row.id).length > 0}
                {@const gap = gapsOf(row.id)[0]}
                <Badge tone="danger">
                  {t('seam.sizeGap', { size: sizeName(gap.size), difference: formatLength(Math.abs(gap.mm)) })}{gapsOf(row.id).length > 1 ? ` +${gapsOf(row.id).length - 1}` : ''}
                </Badge>
              {/if}
            </span>
            <span class="lengths tl-mono" data-testid="seam-lengths">
              {formatLength(row.a.length)} · {formatLength(row.b.length)}
            </span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="tl-muted empty">{t('seams.empty')}</p>
    {/if}
  </InspectorSection>

  {#if seam}
    <InspectorSection title={t('seam.title')}>
      <Prop label={t('seam.tag')}><span class="value tl-mono" data-testid="seam-tag-value">{seam.tag}</span></Prop>
      <Prop label={t('seam.sideA')}>
        <span class="value" data-testid="seam-side-a">{side(seam.a)}</span>
      </Prop>
      <Prop label={t('seam.sideB')}>
        <span class="value" data-testid="seam-side-b">{side(seam.b)}</span>
      </Prop>
      <Prop label={t('seam.difference')}>
        <span class="value tl-mono" data-testid="seam-difference">{formatLength(seam.difference)}</span>
      </Prop>
      {#if seam.ease}
        <Prop label={t('seam.ease')}>
          <span class="value tl-mono" data-testid="seam-ease">
            {t('seam.easeRange', {
              difference: formatLength(seam.signedDifference),
              min: formatLength(seam.ease.min),
              max: formatLength(seam.ease.max),
            })}
          </span>
        </Prop>
      {/if}
      {#each gapsOf(seam.id) as gap (gap.size)}
        <p class="problem" data-testid="seam-size-gap">
          {t(gap.mm > 0 ? 'seam.sizeLonger' : 'seam.sizeShorter', { size: sizeName(gap.size), difference: formatLength(Math.abs(gap.mm)) })}
        </p>
      {/each}
      {#if seam.mirrorSewn}
        <p class="note" data-testid="seam-mirror">{t('seam.mirrorSewn')}</p>
      {/if}
      {#if onjoin && seam.a.piece !== seam.b.piece}
        <p class="note">{t('reshape.joinNotches')}</p>
      {/if}
      {#if seam.unequal}
        <p class="problem" data-testid="seam-problem">
          {#if seam.ease}
            {t('seam.unequalEase', {
              tag: seam.tag,
              difference: formatLength(seam.signedDifference),
              min: formatLength(seam.ease.min),
              max: formatLength(seam.ease.max),
            })}
          {:else}
            {t('seam.unequal', { tag: seam.tag, difference: formatLength(seam.difference) })}
          {/if}
        </p>
      {/if}
      {#if seam.a.piece !== seam.b.piece}
        {@const turned = seam}
        <Prop label={t('seam.turn')}>
          <NumberField
            unit="°"
            step={5}
            precision={1}
            min={0}
            max={180}
            aria-label={t('seam.turn')}
            bind:value={() => Math.abs(turned.fold), (angle) => seams.setFold(turned.id, turnSide * angle)}
          />
        </Prop>
        <p class="note" id="seam-turn-side">{t('seam.turnSide')}</p>
        <div class="sides" role="group" aria-labelledby="seam-turn-side">
          {#each SIDES as option (option.sign)}
            <Button pressed={turnSide === option.sign} onclick={() => turnToward(option.sign)}>{t(option.label)}</Button>
          {/each}
        </div>
      {/if}
      <div class="tl-section__actions">
        <Button icon={ArrowRightLeft} onclick={() => seams.flip(seam.id)}>{t('seam.flip')}</Button>
        {#if onjoin && seam.a.piece !== seam.b.piece}
          <Button icon={Combine} onclick={() => onjoin(seam.id)}>{t('reshape.join')}</Button>
        {/if}
        <Button variant="quiet-danger" icon={Trash2} onclick={() => seams.deleteSelected()}>{t('undo.deleteSeam')}</Button>
      </div>
    </InspectorSection>
  {:else if seams.selected.length > 1}
    <InspectorSection title={t('seam.title')}>
      <p class="empty">{t('seams.selected', { count: seams.selected.length })}</p>
      <div class="tl-section__actions">
        <Button variant="quiet-danger" icon={Trash2} onclick={() => seams.deleteSelected()}>{t('undo.deleteSeams')}</Button>
      </div>
    </InspectorSection>
  {/if}
{/if}

<style>
  .seams {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: var(--space-1);
    list-style: none;
  }
  .row {
    display: grid;
    gap: 2px;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    cursor: pointer;
    color: var(--ink);
  }
  .row:hover {
    background: var(--surface-control);
  }
  .row[aria-selected='true'] {
    background: var(--selection-wash);
    box-shadow: inset 0 0 0 1px var(--selection-line);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
  }
  .tag {
    flex: none;
    padding: 0 var(--space-1);
    border: var(--stroke-outline) solid var(--tag-color);
    border-radius: var(--radius-xs);
  }
  .pieces {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lengths {
    padding-left: var(--space-1);
    color: var(--ink-muted);
  }
  .row[aria-selected='true'] .lengths {
    color: var(--ink);
  }
  /* The danger badge keeps its contrast on the selection wash. */
  .row :global(.tl-badge) {
    flex: none;
    background: var(--surface-panel);
  }
  .empty,
  .note,
  .problem {
    margin: 0;
  }
  .sides {
    display: flex;
    gap: var(--space-2);
  }
  .note {
    margin: 0;
    color: var(--ink-muted);
  }
  .problem {
    color: var(--status-danger);
  }
  .value {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
