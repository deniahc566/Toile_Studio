<!--
The Details tab of the library (v2 ticket 05): the necklines and the sleeves that fit the design
(ticket 08 adds drag and drop onto the 3D garment; here a tap applies). Each group is an attach
point of the design's template: the details that fit it, the one that is on it, and Remove. A tap
on a detail puts it on the design; the engine makes the pieces again (one undo step), the seams sew
themselves. The detail's options are in the toolbar.
-->
<script lang="ts">
  import { Button } from '@toile/ui';
  import type { EngineStore } from '../../engine.svelte.js';
  import { attachName, detailName, setDetail, shownDesign } from '../../design/design.js';
  import { t } from '../../i18n/i18n.svelte.js';
  import DetailGlyph from './DetailGlyph.svelte';
  import LaterTab from './LaterTab.svelte';

  let { engine }: { engine: EngineStore } = $props();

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
      <ul class="list">
        {#each group.offered as id (id)}
          <li>
            <button
              type="button"
              class="item tl-focusable"
              aria-pressed={group.detail === id}
              data-detail={id}
              onclick={() => {
                if (group.detail !== id) engine.dispatch(setDetail(design, group.kind, id));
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
