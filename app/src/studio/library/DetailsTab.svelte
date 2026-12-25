<!--
The Details tab of the library (v2 ticket 05): the necklines and the sleeves that fit the design.
A tap applies one; a drag takes it onto the 3D garment (v2 ticket 08, DetailDrag). With a finger
or the pen, a drag up or down scrolls the list, a drag to the side takes the detail. Each group is
an attach
point of the design's template: the details that fit it, the one that is on it, and Remove. A tap
on a detail puts it on the design; the engine makes the pieces again (one undo step), the seams sew
themselves. The detail's options are in the toolbar.
-->
<script lang="ts">
  import { Button } from '@toile/ui';
  import { onDestroy } from 'svelte';
  import type { EngineStore } from '../../engine.svelte.js';
  import { attachName, detailName, setDetail, shownDesign, softForPleats } from '../../design/design.js';
  import { t } from '../../i18n/i18n.svelte.js';
  import type { DetailDrag } from '../detail-drag.svelte.js';
  import DetailGlyph from './DetailGlyph.svelte';
  import LaterTab from './LaterTab.svelte';

  let { engine, drag }: { engine: EngineStore; drag?: DetailDrag } = $props();

  /** The press on a detail, and whether it became a drag. */
  let press: { detail: string; kind: string; pointerId: number; x: number; y: number; dragging: boolean } | null = null;
  /** The click that follows a drag is not a tap. */
  let dragged = false;

  function down(event: PointerEvent, detail: string, kind: string) {
    dragged = false;
    if (!drag || press || event.button !== 0 || !event.isPrimary) return;
    press = { detail, kind, pointerId: event.pointerId, x: event.clientX, y: event.clientY, dragging: false };
    // On the window: a quick move leaves the button before the drag starts.
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', cancel);
  }

  const up = (event: PointerEvent) => end(event, true);
  const cancel = (event: PointerEvent) => end(event, false);

  function move(event: PointerEvent) {
    if (!press || !drag || event.pointerId !== press.pointerId) return;
    if (!press.dragging) {
      const [dx, dy] = [event.clientX - press.x, event.clientY - press.y];
      // A mouse drags in any direction; a finger or the pen to the side (up and down scrolls).
      const starts = event.pointerType === 'mouse' ? Math.hypot(dx, dy) > 6 : Math.abs(dx) > 10 && Math.abs(dx) > Math.abs(dy);
      if (!starts) return;
      press.dragging = dragged = true;
      window.addEventListener('keydown', escape, true);
    }
    drag.move({ detail: press.detail, kind: press.kind, x: event.clientX, y: event.clientY });
  }

  function end(event: PointerEvent | null, drop: boolean) {
    if (!press || (event && event.pointerId !== press.pointerId)) return;
    const was = press;
    press = null;
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    window.removeEventListener('pointercancel', cancel);
    window.removeEventListener('keydown', escape, true);
    if (!was.dragging) return;
    if (drop && event) drag?.drop(event.clientX, event.clientY);
    else drag?.cancel();
  }

  function escape(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    end(null, false);
  }

  onDestroy(() => end(null, false));

  const design = $derived(shownDesign(engine.snapshot?.project?.designs ?? []));
  const groups = $derived(design?.live ? design.attach.filter((a) => a.offered.length > 0) : []);
  const uid = $props.id();
</script>

{#if !design || !design.template}
  <LaterTab motif="shears" text={t('library.detailsNeedDesign')} />
{:else if !design.live}
  <LaterTab motif="shears" text={t('library.detailsDetached')} />
{:else if groups.length === 0}
  <LaterTab motif="shears" text={t('library.detailsNone')} />
{:else}
  <p class="hint">{t('library.detailsHint')}</p>
  {#each groups as group (group.kind)}
    <section class="group" aria-labelledby="{uid}-{group.kind}" data-attach={group.kind}>
      <header>
        <h3 id="{uid}-{group.kind}">{attachName(group.kind)}</h3>
        {#if group.detail}
          <Button
            variant="ghost"
            aria-label={t('details.removeFrom', { group: attachName(group.kind) })}
            onclick={() => engine.dispatch(setDetail(design, group.kind, null))}
          >
            {t('details.remove')}
          </Button>
        {/if}
      </header>
      {#if softForPleats(group, design, engine.snapshot!.project!)}
        <p class="hint">{t('details.softForPleats')}</p>
      {/if}
      <ul class="list">
        {#each group.offered as id (id)}
          <li>
            <button
              type="button"
              class="item tl-focusable"
              aria-pressed={group.detail === id}
              data-detail={id}
              onpointerdown={(event) => down(event, id, group.kind)}
              onclick={() => {
                if (dragged) dragged = false;
                else if (group.detail !== id) engine.dispatch(setDetail(design, group.kind, id));
              }}
            >
              <span class="glyph"><DetailGlyph {id} /></span>
              <span class="name">{detailName(id)}</span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
{/if}

<style>
  .hint {
    margin: 0 0 var(--space-3);
    color: var(--ink-muted);
  }
  .group + .group {
    margin-top: var(--space-6);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  h3 {
    margin: 0;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
  }
  .list {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .item {
    display: grid;
    gap: var(--space-1);
    box-sizing: border-box;
    width: 100%;
    padding: var(--space-2);
    font: inherit;
    color: var(--ink);
    text-align: left;
    background: var(--surface-panel);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    cursor: pointer;
    /* Up and down scrolls the list; to the side, the drag is ours. */
    touch-action: pan-y;
    -webkit-user-select: none;
    user-select: none;
    -webkit-touch-callout: none;
    transition:
      border-color var(--duration-fast) var(--easing-standard),
      transform var(--duration-fast) var(--easing-out);
  }
  .item:hover {
    border-color: var(--line-strong);
  }
  .item:active {
    transform: var(--tl-press);
    filter: var(--tl-press-filter);
  }
  .item[aria-pressed='true'] {
    border-color: var(--accent-fill);
    background: var(--surface-selected);
    box-shadow: inset 0 0 0 1px var(--accent-fill);
  }
  .glyph {
    display: block;
    aspect-ratio: 6 / 5;
    padding: var(--space-2);
    color: var(--ink);
    background: var(--surface-app);
    border-radius: var(--radius-sm);
  }
  .name {
    font-weight: 600;
  }
</style>
