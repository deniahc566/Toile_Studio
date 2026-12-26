<!--
The outfit (v2 ticket 34): which design is worn underneath and which on top, in the collection
view. A choice of both is one command (one undo step); "No design" for one of them takes the
outfit off.
-->
<script lang="ts">
  import { Button, Select } from '@toile/ui';
  import type { DesignSnapshot } from '../generated/toile_web.js';
  import { t } from '../i18n/i18n.svelte.js';

  interface Props {
    designs: readonly DesignSnapshot[];
    /** The designs worn together, from inside to outside: two, or none. */
    outfit: readonly number[];
    onchange: (designs: number[]) => void;
    /** Show the outer design, with the outfit, in the editor. */
    onshow: (design: number) => void;
  }
  let { designs, outfit, onchange, onshow }: Props = $props();
  const uid = $props.id();

  /** The first of the two, while the second is not chosen yet. */
  let pending = $state<[number | null, number | null]>([null, null]);
  const chosen = $derived<[number | null, number | null]>(outfit.length === 2 ? [outfit[0], outfit[1]] : pending);
  const items = $derived([{ value: '', label: t('outfit.none') }, ...designs.map((d) => ({ value: String(d.id), label: d.name }))]);

  function choose(place: 0 | 1, value: string) {
    const next: [number | null, number | null] = [chosen[0], chosen[1]];
    const design = value === '' ? null : Number(value);
    // Chosen for the other place: the two change places.
    if (design !== null && next[1 - place] === design) next[1 - place] = next[place];
    next[place] = design;
    // With both, the project has the choice (and Undo shows in the fields).
    const both = next[0] !== null && next[1] !== null;
    pending = both ? [null, null] : next;
    if (both) onchange([next[0]!, next[1]!]);
    else if (outfit.length > 0) onchange([]);
  }
</script>

<div class="outfit" role="group" aria-labelledby="{uid}-title">
  <h3 class="title" id="{uid}-title">{t('outfit.title')}</h3>
  {#each [0, 1] as const as place (place)}
    <div class="choice" data-testid={place === 0 ? 'outfit-inner' : 'outfit-outer'}>
      <Select label={t(place === 0 ? 'outfit.inner' : 'outfit.outer')} {items} value={String(chosen[place] ?? '')} onchange={(value) => choose(place, value)} />
    </div>
  {/each}
  {#if outfit.length === 2}
    <Button onclick={() => onchange([outfit[1], outfit[0]])}>{t('outfit.swap')}</Button>
    <Button variant="primary" onclick={() => onshow(outfit[1])}>{t('outfit.show')}</Button>
  {:else}
    <p class="hint">{t('outfit.hint')}</p>
  {/if}
</div>

<style>
  .outfit {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
  }
  .title {
    align-self: center;
    margin: 0;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
  }
  .choice {
    min-width: 180px;
  }
  .hint {
    align-self: center;
    margin: 0;
    color: var(--ink-muted);
  }
</style>
