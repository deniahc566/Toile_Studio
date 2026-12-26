<!--
The collection (v2 ticket 12): all the designs side by side, each with the picture of its last
drape. No solver runs for the pictures. A design without a drape (not on screen since the project
opened) says so; "Drape the other designs" drapes them, and those left before their cloth came to
rest, one after the other. A click on a design
shows it in the editor. This code loads when the user asks for it (Studio.svelte).
-->
<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import FileText from '@lucide/svelte/icons/file-text';
  import X from '@lucide/svelte/icons/x';
  import { Button } from '@toile/ui';
  import { designPicture } from '../design/design.js';
  import type { DesignSnapshot } from '../generated/toile_web.js';
  import GarmentPicture from '../home/GarmentPicture.svelte';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import { MockupError, paint } from '../mockup/render.js';
  import OutfitBar from './OutfitBar.svelte';
  import { drapeDesigns, drapedDesigns, drapeFramings, drapePicture, keepShownDrape, settledDesigns } from './drapes.js';
  import { collectionHost, type CollectionApp } from './host.js';

  interface Props extends CollectionApp {
    /** The designs, in order. */
    designs: readonly DesignSnapshot[];
    /** The designs worn together, from inside to outside (v2 ticket 34). */
    outfit: readonly number[];
    /** Show a design in the editor. */
    onchoose: (design: number) => void;
    onclose: () => void;
    /** Export the line sheet. */
    onlinesheet?: () => void;
    /** The line sheet drapes and draws: the grid waits. */
    paused?: boolean;
  }
  let { engine, viewport, simulation, canSimulate, designs, outfit, onchoose, onclose, onlinesheet, paused = false }: Props = $props();
  const uid = $props.id();

  /** The side of a picture, px. */
  const SIZE = 640;

  const host = collectionHost(() => ({ engine, viewport, simulation, canSimulate }));

  let pictures = $state.raw(new Map<number, Uint8Array>());
  /** The designs with a drape, and those of them whose drape was at rest. */
  let draped = $state.raw<readonly number[]>([]);
  let settled = $state.raw<readonly number[]>([]);
  /** While the designs drape one after the other. */
  let draping: { done: number; total: number; name: string } | null = $state(null);
  let failure = $state<string | null>(null);
  let controller: AbortController | null = null;
  let title: HTMLElement | undefined = $state();

  /** What "Drape the other designs" drapes. */
  const missing = $derived(designs.filter((design) => !settled.includes(design.id)));

  function report(error: unknown) {
    if (error instanceof DOMException && error.name === 'AbortError') return;
    console.error(error);
    failure = error instanceof MockupError ? t(error.key) : errorText(error, 'mockup.failed');
  }

  /** The pictures of the designs that have a drape now. */
  async function draw(signal: AbortSignal) {
    draped = drapedDesigns(host);
    settled = settledDesigns(host);
    const framings = drapeFramings(host, [...draped]);
    const made = new Map<number, Uint8Array>();
    for (const [design, framing] of framings) {
      made.set(design, await drapePicture(host, design, SIZE, framing, null, null, signal));
      pictures = new Map([...pictures, ...made]);
    }
    pictures = made;
  }

  async function refresh(signal: AbortSignal) {
    failure = null;
    await draw(signal);
    // The design on screen may have no drape yet, or an older one.
    await keepShownDrape(host, signal);
    await draw(signal);
  }

  // A change of the project (the strip, Undo): the pictures again.
  $effect(() => {
    void engine.snapshot;
    if (draping || paused) return;
    const run = new AbortController();
    untrack(() => void refresh(run.signal).catch(report));
    return () => run.abort();
  });

  /** The design chosen while the others drape. */
  let chosen: number | null = null;

  async function drapeOthers() {
    const ids = missing.map((design) => design.id);
    const original = designs.find((design) => design.shown)?.id ?? ids[0];
    const run = new AbortController();
    controller = run;
    chosen = null;
    failure = null;
    draping = { done: 0, total: ids.length, name: missing[0].name };
    try {
      await drapeDesigns(
        host,
        ids,
        run.signal,
        (done, design) => (draping = { done, total: ids.length, name: designs.find((d) => d.id === design)?.name ?? '' }),
        () => chosen ?? original,
      );
    } catch (error) {
      report(error);
    } finally {
      draping = null;
    }
  }

  function choose(design: number) {
    chosen = design;
    controller?.abort();
    onchoose(design);
  }

  function keys(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented || paused) return;
    event.preventDefault();
    onclose();
  }

  onMount(() => title?.focus());
  onDestroy(() => {
    controller?.abort();
    host.canvas()?.endMockups();
  });
</script>

<svelte:window onkeydown={keys} />

<section class="collection" aria-labelledby="{uid}-title" data-testid="collection">
  <header class="head">
    <h2 class="title" id="{uid}-title" tabindex="-1" bind:this={title}>{t('collection.title')}</h2>
    <p class="status" role="status">
      {#if draping}
        {t('collection.draping', { done: draping.done + 1, total: draping.total, name: draping.name })}
      {/if}
    </p>
    {#if draping}
      <Button onclick={() => controller?.abort()}>{t('common.cancel')}</Button>
    {:else if missing.length > 0 && canSimulate}
      <Button onclick={drapeOthers}>{t('collection.drape')}</Button>
    {/if}
    {#if onlinesheet}
      <Button icon={FileText} onclick={onlinesheet} disabled={draping !== null}>{t('collection.lineSheet')}</Button>
    {/if}
    <Button variant="ghost" icon={X} onclick={onclose}>{t('collection.close')}</Button>
  </header>
  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
  {#if designs.length > 1}
    <OutfitBar {designs} {outfit} onchange={(worn) => engine.dispatch({ type: 'setOutfit', designs: worn })} onshow={choose} />
  {/if}
  <ul class="cards">
    {#each designs as design (design.id)}
      {@const picture = pictures.get(design.id)}
      {@const colorway = design.colorways.find((c) => c.active)}
      <li>
        <button type="button" class="card" aria-current={design.shown ? 'true' : undefined} data-design={design.id} onclick={() => choose(design.id)}>
          <span class="picture">
            {#if picture}
              <canvas data-testid="drape-picture" {@attach (canvas: HTMLCanvasElement) => paint(canvas, picture, SIZE)} aria-hidden="true"></canvas>
            {:else}
              <span class="flat"><GarmentPicture kind={designPicture(design.template)} /></span>
              <span class="note">{draped.includes(design.id) ? t('collection.making') : t('collection.notDraped')}</span>
            {/if}
          </span>
          <span class="name">{design.name}</span>
          <span class="detail">
            {[colorway?.name, outfit[0] === design.id ? t('outfit.isInner') : outfit[1] === design.id ? t('outfit.isOuter') : null].filter(Boolean).join(' · ')}
          </span>
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .collection {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--surface-app);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--tl-gap-target);
    padding: var(--space-2) var(--space-3);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
  }
  .title {
    margin: 0;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
  }
  .status {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    color: var(--ink-muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .failure {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    color: var(--ink);
  }
  .cards {
    display: grid;
    flex: 1;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    align-content: start;
    gap: var(--space-3);
    min-height: 0;
    margin: 0;
    padding: var(--space-3);
    overflow-y: auto;
    list-style: none;
  }
  .card {
    display: flex;
    flex-direction: column;
    width: 100%;
    margin: 0;
    padding: var(--space-2);
    font: inherit;
    color: var(--ink);
    text-align: start;
    background: var(--surface-panel);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    cursor: pointer;
  }
  .card[aria-current='true'] {
    background: var(--selection-wash);
    border-color: var(--selection-line);
  }
  .picture {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: var(--space-2);
    width: 100%;
    aspect-ratio: 1;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
  }
  .picture:has(canvas) {
    display: block;
  }
  .flat {
    width: 72px;
    height: 72px;
    color: var(--ink-muted);
  }
  .note {
    color: var(--ink-muted);
    font-size: var(--tl-label);
  }
  .name {
    overflow: hidden;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .detail {
    min-height: var(--tl-lh);
    color: var(--ink-muted);
    font-size: var(--tl-label);
  }
</style>
