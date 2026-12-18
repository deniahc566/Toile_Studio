<!--
The 2D and the 3D pane. In a wide landscape window they are side by side, with a split that the
person drags (or moves with the arrow keys on the focused separator; double-click: half and half);
`onsplit` gets the split when the person ends a change (pointer up, a key, a double-click), so the
app keeps it on this device (ticket 62). In portrait or a narrow window, tabs show one pane at a
time. The panes stay mounted when the layout changes, so the canvases keep their views.
Ticket 62: the layout says which it is (`data-layout="tabs"` or `"split"`: the panes' short titles
go with the tabs), and it measures where the canvases start (the bottom of the pane header that
shows) into `--tl-toaster-top`, so messages sit under the pane headers.
-->
<script module lang="ts">
  export type PaneTab = '2d' | '3d';
</script>

<script lang="ts">
  import { t } from '../i18n/i18n.svelte.js';
  import type { Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { Tabs } from '@toile/ui';
  import { DEFAULT_SPLIT, clampSplit, splitAfterKey, splitAt, splitLimits } from './split.js';

  interface Props {
    /** The pane that the tabs show. */
    tab?: PaneTab;
    /** The share of the 2D pane in the split at the start (0 to 1). */
    split?: number;
    /** The split after the person changed it. */
    onsplit?: (split: number) => void;
    pattern: Snippet;
    viewport: Snippet;
  }
  let { tab = $bindable('2d'), split: start = DEFAULT_SPLIT, onsplit, pattern, viewport }: Props = $props();

  const uid = $props.id();
  /** The same breakpoint as the app layout. */
  const narrow = new MediaQuery('(orientation: portrait), (max-width: 959px)', false);

  let width = $state(0);
  // svelte-ignore state_referenced_locally
  let split = $state(start);
  let dragging = $state(false);
  let layout: HTMLElement | undefined = $state();

  function commit(next: number) {
    split = next;
    onsplit?.(clampSplit(next, width));
  }

  // Where the canvases start: the bottom of the pane header that shows, for the messages.
  $effect(() => {
    void tab;
    void narrow.current;
    const root = layout;
    if (!root) return;
    const headers = [...root.querySelectorAll<HTMLElement>('.tl-pane-header')];
    const update = () => {
      const shown = headers.find((header) => header.getClientRects().length > 0);
      const bottom = shown ? shown.getBoundingClientRect().bottom : root.getBoundingClientRect().top;
      document.documentElement.style.setProperty('--tl-toaster-top', `${Math.round(bottom) + 8}px`);
    };
    const observer = new ResizeObserver(update);
    for (const element of [root, ...headers]) observer.observe(element);
    update();
    return () => observer.disconnect();
  });

  const limits = $derived(splitLimits(width));
  const shown = $derived(clampSplit(split, width));
  const percent = $derived(Math.round(shown * 100));

  function moveTo(event: PointerEvent) {
    if (!layout) return;
    const rect = layout.getBoundingClientRect();
    split = splitAt(event.clientX - rect.left, rect.width);
  }

  function onpointerdown(event: PointerEvent) {
    if (event.pointerType === 'mouse' && event.button !== 0) return;
    event.preventDefault();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    (event.currentTarget as HTMLElement).focus({ preventScroll: true });
    dragging = true;
  }
  function onpointermove(event: PointerEvent) {
    if (dragging) moveTo(event);
  }
  function onpointerup() {
    if (dragging) commit(split);
    dragging = false;
  }
  function onkeydown(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const next = splitAfterKey(event.key, event.shiftKey, shown, width);
    if (next === null) return;
    event.preventDefault();
    commit(next);
  }
</script>

<div
  class="layout"
  class:split={!narrow.current}
  data-layout={narrow.current ? 'tabs' : 'split'}
  bind:clientWidth={width}
  bind:this={layout}
  style:--pane-a="{shown * 100}fr"
  style:--pane-b="{(1 - shown) * 100}fr"
  style:--split={shown}
>
  <Tabs
    class="pane-tabs"
    label={t('pane.panes')}
    items={[
      { value: '2d', label: t('pane.pattern') },
      { value: '3d', label: t('pane.viewport') },
    ]}
    bind:value={() => tab, (value) => (tab = value as PaneTab)}
    showAll={!narrow.current}
  >
    {#snippet panel(value)}
      <div class="slot" id={value === '2d' ? `${uid}-2d` : undefined}>
        {#if value === '2d'}
          {@render pattern()}
        {:else}
          {@render viewport()}
        {/if}
      </div>
    {/snippet}
  </Tabs>
  {#if !narrow.current}
    <!-- A focusable separator with a value is a widget (WAI-ARIA window splitter). -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="separator"
      class:dragging
      role="separator"
      tabindex="0"
      aria-label={t('pane.split')}
      aria-orientation="vertical"
      aria-controls="{uid}-2d"
      aria-valuemin={Math.round(limits.min * 100)}
      aria-valuemax={Math.round(limits.max * 100)}
      aria-valuenow={percent}
      aria-valuetext={t('pane.splitValue', { percent })}
      {onpointerdown}
      {onpointermove}
      {onpointerup}
      onpointercancel={onpointerup}
      onlostpointercapture={onpointerup}
      ondblclick={() => commit(DEFAULT_SPLIT)}
      {onkeydown}
    ></div>
  {/if}
</div>

<style>
  .layout {
    position: relative;
    display: grid;
    min-height: 0;
    min-width: 0;
    --hit: 9px;
  }
  :global([data-density='touch']) .layout {
    --hit: 24px;
  }
  .layout > :global(.pane-tabs) {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-height: 0;
    background: var(--surface-panel);
  }
  .layout.split > :global(.pane-tabs) {
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: minmax(0, var(--pane-a)) minmax(0, var(--pane-b));
    gap: 1px;
    background: var(--line);
  }
  .layout :global(.tl-tabpanel) {
    display: grid;
    min-height: 0;
    min-width: 0;
  }
  .layout :global(.tl-tabpanel[hidden]) {
    display: none;
  }
  .slot {
    display: grid;
    min-height: 0;
    min-width: 0;
  }
  /* Over the 1 px line between the panes; wider than it, so it is easy to hit. */
  .separator {
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(var(--split) * (100% - 1px) + 0.5px - var(--hit) / 2);
    z-index: 1;
    width: var(--hit);
    cursor: col-resize;
    touch-action: none;
  }
  .separator::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    left: calc(50% - 1px);
    width: 2px;
  }
  .separator:hover::after,
  .separator.dragging::after {
    background: var(--line-strong);
  }
  .separator:focus-visible {
    outline: none;
  }
  .separator:focus-visible::after {
    left: calc(50% - var(--stroke-focus) / 2);
    width: var(--stroke-focus);
    background: var(--focus-ring);
  }
</style>
