<!--
@component
"How it is drafted" (v2 ticket 14, Advanced › How it is drafted), beside the pattern: the drafting
steps of the design's template and details, each with its formula, its value for the current body
and options, and its source. A step is a button: it marks its points and lines on the pattern
(PatternView.setHighlight: not a selection, and no command), and a second press takes the mark off.
The arrow keys, Home and End move from step to step, as Tab does. Read-only: the pattern beside it
only pans and zooms. A detached design has no steps.
-->
<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import { Badge, IconButton } from '@toile/ui';
  import { onDestroy, untrack } from 'svelte';
  import { chartSize, shownDesign } from '../design/design.js';
  import type { EngineStore } from '../engine.svelte.js';
  import type { DraftingFormula, DraftingStep } from '../generated/toile_web.js';
  import { engineText, t, type MessageKey } from '../i18n/i18n.svelte.js';
  import type { PatternView } from '../pattern/pattern-view.svelte.js';
  import LaterTab from '../studio/library/LaterTab.svelte';
  import { formulaContext, formulaText, formulaValue, noteText, stepName, stepValue, unchecked } from './formula.js';

  interface Props {
    engine: EngineStore;
    patternView: PatternView;
    onclose: () => void;
  }
  let { engine, patternView, onclose }: Props = $props();
  const uid = $props.id();

  const project = $derived(engine.snapshot?.project ?? null);
  const design = $derived(shownDesign(project?.designs ?? []));
  const drafting = $derived.by(() => {
    void engine.snapshot;
    return design?.live ? (engine.core?.drafting?.(design.id) ?? null) : null;
  });
  const context = $derived(formulaContext(drafting?.steps ?? [], project?.mannequin.kind === 'male'));

  /** What a formula is, before it (a value's one formula has no word). */
  const PARTS: Record<Exclude<DraftingFormula['part'], 'value'>, MessageKey> = {
    x: 'drafting.part.x',
    y: 'drafting.part.y',
    default: 'drafting.part.default',
    start: 'drafting.part.start',
    end: 'drafting.part.end',
    startLength: 'drafting.part.startLength',
    endLength: 'drafting.part.endLength',
  };

  /** The groups of the list, in the order a pattern is drafted. */
  const GROUPS: { kind: DraftingStep['kind']; heading: MessageKey }[] = [
    { kind: 'measurement', heading: 'drafting.measurements' },
    { kind: 'option', heading: 'drafting.options' },
    { kind: 'value', heading: 'drafting.values' },
    { kind: 'edge', heading: 'drafting.edges' },
    { kind: 'point', heading: 'drafting.points' },
    { kind: 'curve', heading: 'drafting.curves' },
  ];
  const groups = $derived(
    GROUPS.map((group) => ({ ...group, steps: drafting?.steps.filter((s) => s.kind === group.kind) ?? [] })).filter((g) => g.steps.length > 0),
  );

  let selected = $state<string | null>(null);
  const step = $derived(drafting?.steps.find((s) => s.id === selected) ?? null);

  $effect(() => {
    const highlight = { points: step?.points ?? [], segments: step?.segments ?? [] };
    untrack(() => patternView.setHighlight(highlight));
  });
  onDestroy(() => patternView.setHighlight(null));

  /** What a screen reader hears after a step is selected. */
  const announcement = $derived.by(() => {
    if (!step) return '';
    const name = stepName(step, context);
    if (step.points.length === 0 && step.segments.length === 0) return t('drafting.announceNone', { step: name });
    return t('drafting.announce', { step: name, points: step.points.length, lines: step.segments.length });
  });

  function onkeydown(event: KeyboardEvent) {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const list = event.currentTarget as HTMLElement;
    const rows = [...list.querySelectorAll<HTMLButtonElement>('[data-step] > button')];
    const at = rows.indexOf(event.target as HTMLButtonElement);
    if (at < 0) return;
    const next = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    rows[Math.min(Math.max(next, 0), rows.length - 1)].focus();
  }

  const body = $derived(design ? chartSize(design.size) : null);
</script>

<aside class="drafting" aria-labelledby="{uid}-title" data-testid="drafting">
  <header>
    <h2 id="{uid}-title">{t('studio.howDrafted')}</h2>
    <IconButton icon={X} label={t('drafting.close')} onclick={onclose} />
  </header>

  {#if !design}
    <LaterTab motif="shears" text={t('drafting.noDesign')} />
  {:else if !design.live || !drafting}
    <LaterTab motif="shears" text={t('drafting.detached')} />
  {:else}
    <p class="intro">{body ? t('drafting.forSize', { size: body }) : t('drafting.forBody')} {t('drafting.hint')}</p>
    <p class="tl-sr-only" role="status">{announcement}</p>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="list" {onkeydown}>
      {#each groups as group (group.kind)}
        <section aria-labelledby="{uid}-{group.kind}" data-group={group.kind}>
          <h3 id="{uid}-{group.kind}">{t(group.heading)}</h3>
          <ul>
            {#each group.steps as item (item.id)}
              {@const source = item.source?.type === 'source' ? drafting.sources[item.source.key] : null}
              {@const id = `${uid}-${item.id}`}
              <!-- The button's ::after covers the card: a press anywhere on it selects the step. -->
              <li class="step" data-step={item.id} data-pressed={selected === item.id || null}>
                <button
                  type="button"
                  class="head tl-focusable"
                  aria-pressed={selected === item.id}
                  aria-describedby="{id}-more"
                  onclick={() => (selected = selected === item.id ? null : item.id)}
                >
                  <span class="name">{stepName(item, context)}</span>
                  <span class="value tl-mono">{stepValue(item)}</span>
                </button>
                  <span class="more" id="{id}-more">
                    {#if item.chosen}
                      <span class="line muted">
                        {t('drafting.chosenBy', {
                          option: engineText({ key: `designOption.${item.chosen.option}` }),
                          choice: engineText({ key: `designChoice.${item.chosen.option}.${item.chosen.choice}` }),
                        })}
                      </span>
                    {/if}
                    {#each item.formulas as formula (formula.part)}
                      <span class="line formula">
                        {#if formula.part !== 'value'}<span class="muted">{t(PARTS[formula.part])}:</span>{/if}
                        <!-- A curve shows each result; a number alone is its own result. -->
                        {#if item.kind === 'curve' && /^\s*-?[\d.]+\s*$/.test(formula.text)}
                          <span class="tl-mono">{formulaValue(formula)}</span>
                        {:else}
                          {formulaText(formula.text, context)}
                          {#if item.kind === 'curve' || (item.kind === 'option' && item.set)}
                            <span class="tl-mono">= {formulaValue(formula)}</span>
                          {/if}
                        {/if}
                      </span>
                    {/each}
                    {#if item.set}<span class="line">{t('drafting.yourValue')}</span>{/if}
                    {#if item.source?.type === 'assumed'}
                      <span class="line source">
                        <Badge tone="warning">{t('drafting.assumed')}</Badge>
                        {#if item.source.note}<span class="muted">{noteText(item.source.note)}</span>{/if}
                      </span>
                    {:else if item.source && source}
                      <span class="line source muted">
                        <span>{t('drafting.source')}: <span lang="vi">{source.title}</span></span>
                        {#if item.source.note}<span>{t('drafting.note')}: {noteText(item.source.note)}</span>{/if}
                      </span>
                      {#if unchecked(source.reached)}
                        <span class="line source">
                          <Badge>{t('drafting.unchecked')}</Badge>
                        </span>
                      {/if}
                    {:else if item.kind === 'option' && item.formulas.length > 0}
                      <span class="line muted">{t('drafting.noSource')}</span>
                    {/if}
                  </span>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
  {/if}
</aside>

<style>
  .drafting {
    display: grid;
    grid-template-rows: auto auto minmax(0, 1fr);
    align-content: start;
    min-width: 0;
    min-height: 0;
    background: var(--surface-panel);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--tl-gap-target);
    min-height: var(--tl-h);
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    border-bottom: 1px solid var(--line);
  }
  h2,
  h3 {
    margin: 0;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
  }
  .intro {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    color: var(--ink-muted);
  }
  .list {
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0 var(--space-3) var(--space-4);
  }
  section + section {
    margin-top: var(--space-4);
  }
  h3 {
    padding: var(--space-2) 0;
  }
  ul {
    display: grid;
    gap: var(--tl-gap-target);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .step {
    position: relative;
    display: grid;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-2) var(--space-2);
    overflow-wrap: anywhere;
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
  }
  .step:hover {
    border-color: var(--line-strong);
  }
  .step[data-pressed] {
    border-color: var(--accent-fill);
    background: var(--surface-selected);
    box-shadow: inset 0 0 0 1px var(--accent-fill);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    align-content: center;
    justify-content: space-between;
    gap: 0 var(--space-2);
    width: 100%;
    min-height: var(--tl-h);
    padding: 0;
    font: inherit;
    color: var(--ink);
    text-align: left;
    background: none;
    border: 0;
    border-radius: var(--radius-sm);
    cursor: pointer;
    /* The card shows the press: no flash on the header alone. */
    -webkit-tap-highlight-color: transparent;
  }
  .head::after {
    position: absolute;
    inset: 0;
    content: '';
  }
  .name {
    font-weight: 600;
  }
  .value {
    margin-left: auto;
  }
  .more {
    display: grid;
    gap: var(--space-1);
    font-size: var(--tl-label);
  }
  .line {
    display: block;
  }
  .source {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1) var(--space-2);
  }
  .source :global(.tl-badge) {
    height: auto;
    white-space: normal;
  }
  .muted {
    color: var(--ink-muted);
  }
  /* A selected row is darker: its muted text takes the ink color, for contrast. */
  .step[data-pressed] .muted {
    color: var(--ink);
  }
</style>
