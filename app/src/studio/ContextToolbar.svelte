<!--
The design editor's top toolbar (v2, ticket 03): the options of the selected thing (toolbar.ts), above
the views. Nothing selected: the design's options. A part selected (a piece tapped in the 3D view):
its name, its options and Clear selection (Esc does the same). It knows only the kinds of option (a
list, a choice, a measurement, a command), so new options need no change here. An option marked
`more` (a detail's, v2 ticket 05) is in the More menu, so the row keeps the design's main options in
at most two rows; the options of the row that do not fit go to the second row (a row that scrolled
sideways hid them). `end` holds what is not an option of the subject (the 3D | Pattern switch).
-->
<script lang="ts">
  import CircleDot from '@lucide/svelte/icons/circle-dot';
  import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
  import X from '@lucide/svelte/icons/x';
  import { Button, ColorSwatch, IconButton, NumberField, Popover, SegmentedControl, Select, Slider, Toggle } from '@toile/ui';
  import type { Snippet } from 'svelte';
  import { t } from '../i18n/i18n.svelte.js';
  import type { ToolbarOption, ToolbarSubject } from './toolbar.js';

  interface Props {
    subject: ToolbarSubject;
    /** Clears the selection: the toolbar shows the design's options again. */
    ondeselect?: () => void;
    end?: Snippet;
    /** The bar's element, for the app (where the messages go). */
    ref?: HTMLElement | null;
  }
  let { subject, ondeselect, end, ref = $bindable(null) }: Props = $props();
  const uid = $props.id();
  /** The options in the row, and the ones in the More menu. */
  const inline = $derived(subject.options.filter((option) => !option.more));
  const more = $derived(subject.options.filter((option) => option.more));
</script>

{#snippet control(option: ToolbarOption)}
  {#if option.note}<p class="hint" id="note-{option.id}">{option.note}</p>{/if}
  {#if option.kind === 'select'}
    <Select
      label={option.label}
      items={option.items}
      value={option.value}
      placeholder={option.placeholder}
      disabled={option.disabled}
      onchange={option.onchange}
    />
  {:else if option.kind === 'choice'}
    <span class="tl-label" aria-hidden="true">{option.label}</span>
    <SegmentedControl label={option.label} items={option.items} value={option.value} disabled={option.disabled} onchange={option.onchange} />
  {:else if option.kind === 'number'}
    <span class="tl-label" aria-hidden="true">{option.label}</span>
    <span class="number">
      <NumberField
        aria-label={option.label}
        unit={option.unit}
        min={option.min}
        max={option.max}
        step={option.step}
        precision={option.precision}
        disabled={option.disabled}
        bind:value={() => option.value, (value) => option.onchange(value)}
      />
    </span>
    {#if option.slide && option.min !== undefined && option.max !== undefined}
      {@const slide = option.slide}
      <!-- v2 ticket 04: the cloth follows the slider (coarse meshes while it moves). -->
      <span class="slider">
        <Slider
          aria-label={option.label}
          value={option.value}
          min={option.min}
          max={option.max}
          step={option.step ?? 1}
          unit={option.unit}
          disabled={option.disabled}
          onchange={(value) => slide.input(value)}
          oncommit={(value) => slide.commit(value)}
        />
      </span>
    {/if}
  {:else if option.kind === 'color'}
    <span class="tl-label" aria-hidden="true">{option.label}</span>
    <div class="colors" role="group" aria-label={option.label}>
      {#each option.swatches as swatch (swatch.color)}
        <ColorSwatch color={swatch.color} name={swatch.name} pressed={option.value === swatch.color} onclick={() => option.onchange(swatch.color)} />
      {/each}
      <Button aria-describedby={option.note ? `note-${option.id}` : undefined} size="dense" pressed={option.value === null} onclick={() => option.onchange(null)}>{option.auto}</Button>
    </div>
  {:else if option.kind === 'group'}
    <!-- v2 ticket 17: the trims, in a panel. -->
    <Popover label={option.label} align="start">
      {#snippet trigger(props)}
        <Button {...props} icon={CircleDot} disabled={option.disabled}>{option.label}</Button>
      {/snippet}
      <div class="group">
        {#each option.sections as section (section.id)}
          <fieldset class="section" data-section={section.id}>
            <legend class="tl-sr-only">{section.title}</legend>
            {#if section.toggle}
              <Toggle label={section.title} checked={section.toggle.checked} onchange={section.toggle.onchange} />
            {:else}
              <span class="title" aria-hidden="true">{section.title}</span>
            {/if}
            {#each section.options as inner (inner.id)}
              <div class="option" data-option={inner.id}>
                {@render control(inner)}
              </div>
            {/each}
          </fieldset>
        {/each}
      </div>
    </Popover>
  {:else}
    <Button icon={option.icon} pressed={option.pressed} disabled={option.disabled} onclick={option.onclick}>{option.label}</Button>
  {/if}
{/snippet}

<section class="toolbar" aria-labelledby="{uid}-title" bind:this={ref} data-subject={subject.kind}>
  <div class="options">
    <h2 class="subject" id="{uid}-title">
      <span class="tl-sr-only">{t('toolbar.optionsOf')}</span>
      {subject.title}
    </h2>
    {#if subject.kind === 'part' && ondeselect}
      <IconButton icon={X} label={t('toolbar.deselect')} shortcut="Esc" onclick={ondeselect} />
    {/if}
    {#each inline as option (option.id)}
      <div class="option" data-option={option.id}>
        {@render control(option)}
      </div>
    {/each}
    {#if more.length > 0}
      <Popover label={t('toolbar.more')} align="end">
        {#snippet trigger(props)}
          <Button {...props} icon={SlidersHorizontal} data-more>{t('toolbar.more')}</Button>
        {/snippet}
        <div class="more">
          {#each more as option (option.id)}
            <div class="option" data-option={option.id}>
              {@render control(option)}
            </div>
          {/each}
        </div>
      </Popover>
    {/if}
  </div>
  {#if end}
    <div class="end">{@render end()}</div>
  {/if}
</section>

<style>
  .toolbar {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    min-width: 0;
    min-height: calc(var(--tl-h) + var(--space-2));
    padding: var(--space-1) var(--space-3);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
  }
  .options {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tl-gap-target) var(--space-3);
    min-width: 0;
    padding: var(--space-1) 2px;
  }
  .subject {
    flex: none;
    max-width: 16em;
    margin: 0;
    overflow: hidden;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .option {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--space-2);
  }
  /* A Select's label goes in front of its field, not above it. */
  .option :global(.tl-control) {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  /* These widths keep the design's options and More in two rows in a window 1180 px wide. */
  .option :global(.tl-select) {
    width: 200px;
  }
  .hint {
    max-width: 24ch;
    margin: 0;
    color: var(--ink-muted);
  }
  .number {
    display: block;
    width: 84px;
  }
  /* The field keeps to its box: its input's own width would go under the slider next to it. */
  .number :global(.tl-field) {
    display: flex;
    width: 100%;
    box-sizing: border-box;
  }
  .number :global(input) {
    flex: 1;
    width: 0;
    min-width: 0;
  }
  .slider {
    display: block;
    width: 100px;
  }
  /* The slider keeps to its place too (a range input has a width of its own). */
  .slider :global(.tl-slider) {
    flex: 1;
    min-width: 0;
  }
  /* The More menu: one option on each row, the label in front of its control. */
  .more {
    display: grid;
    gap: var(--space-2);
  }
  .more .option {
    justify-content: space-between;
  }
  .more .option > :global(.tl-label) {
    flex: 1;
  }
  /* The panel of a group (v2 ticket 17): its parts under each other; it scrolls when it is tall. */
  .group {
    display: grid;
    gap: var(--space-3);
    min-width: 0;
    max-height: min(70vh, 640px);
    overflow-y: auto;
    padding: 2px;
  }
  .section {
    display: grid;
    gap: var(--tl-gap-target);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .section + .section {
    padding-top: var(--space-3);
    border-top: 1px solid var(--line);
  }
  .section .title {
    font-weight: 600;
  }
  .section .option {
    justify-content: space-between;
  }
  .section .option > :global(.tl-label) {
    flex: 1;
  }
  /* A color's swatches take the panel's width, under their label. */
  .section .option:has(> .colors) {
    flex-direction: column;
    align-items: stretch;
  }
  .colors {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tl-gap-target);
  }
  .end {
    display: flex;
    flex: none;
    align-items: center;
    min-height: calc(var(--tl-h) + var(--space-2));
    gap: var(--tl-gap-target);
  }
</style>
