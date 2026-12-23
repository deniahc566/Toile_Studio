<!--
The strip of designs at the bottom of the design editor (v2 tickets 03 and 12): the designs of the
project (the collection), with the one on screen marked. A click shows a design. The design on screen
has a grip to move it (drag it, or the arrow keys) and a menu: duplicate, rename, move and delete.
"Add design" adds a template to this project. Each change is one undo step. "All designs" shows the
collection (collection/CollectionGrid.svelte).
-->
<script lang="ts">
  import { tick } from 'svelte';
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Copy from '@lucide/svelte/icons/copy';
  import GripVertical from '@lucide/svelte/icons/grip-vertical';
  import LayoutGrid from '@lucide/svelte/icons/layout-grid';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Plus from '@lucide/svelte/icons/plus';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Button, Dialog, Menu, MenuItem, MenuSeparator, TextField } from '@toile/ui';
  import { addDesign, designPicture, SIZE_CHART, templateName, templateText } from '../design/design.js';
  import type { EngineStore } from '../engine.svelte.js';
  import { designTemplates, sizeCharts, type DesignSnapshot, type DesignTemplate } from '../generated/toile_web.js';
  import GarmentPicture from '../home/GarmentPicture.svelte';
  import { t } from '../i18n/i18n.svelte.js';

  interface Props {
    engine: Pick<EngineStore, 'dispatch' | 'status'>;
    /** The designs, in order. */
    designs: readonly DesignSnapshot[];
    /** The project's name: what the strip shows for a project without designs (a blank pattern). */
    name: string;
    /** The collection is open. */
    collection?: boolean;
    /** "All designs": open or close the collection. */
    oncollection?: () => void;
    /** A click on a design of the strip. */
    onchoose?: () => void;
  }
  let { engine, designs, name, collection = false, oncollection, onchoose }: Props = $props();
  const uid = $props.id();

  const templates = $derived(engine.status === 'ready' ? designTemplates() : []);
  const shown = $derived(designs.find((design) => design.shown) ?? null);

  let list: HTMLUListElement | undefined = $state();
  /** What the last move said (for a screen reader). */
  let announced = $state('');

  /** The width of the list: another width (the iPad turns) can put the design on screen out of view. */
  let listWidth = $state(0);

  // The design on screen is in view in a strip that scrolls.
  $effect(() => {
    const id = shown?.id;
    void designs.length;
    void listWidth;
    if (id === undefined) return;
    list?.querySelector(`[data-design="${id}"]`)?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  });

  function show(design: DesignSnapshot) {
    onchoose?.();
    if (!design.shown) engine.dispatch({ type: 'showDesign', design: design.id });
  }

  function add(template: DesignTemplate) {
    const chart = sizeCharts().find((c) => c.id === SIZE_CHART);
    if (!chart) return;
    const fabric = template.fabric ? templateText(`preset.${template.fabric}.name`) : templateName(template.id);
    const command = addDesign(template, chart, fabric);
    // In the size of the design on screen: one collection is mostly one size.
    engine.dispatch(command.type === 'addDesign' && shown?.size ? { ...command, size: $state.snapshot(shown.size) } : command);
  }

  async function move(design: DesignSnapshot, to: number) {
    const from = designs.findIndex((d) => d.id === design.id);
    if (to < 0 || to >= designs.length || to === from) return;
    if (!engine.dispatch({ type: 'moveDesign', design: design.id, to })) return;
    announced = t('strip.moved', { name: design.name, position: to + 1, count: designs.length });
    // A moved element loses the focus: the grip keeps it.
    await tick();
    list?.querySelector<HTMLButtonElement>(`[data-design="${design.id}"] .grip`)?.focus();
  }

  function keys(event: KeyboardEvent, design: DesignSnapshot, index: number) {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
    event.preventDefault();
    void move(design, index + (event.key === 'ArrowLeft' ? -1 : 1));
  }

  /** The drag of the grip: the design, how far it is from its place (px) and where it would go. */
  let drag: { id: number; pointer: number; x: number; by: number; to: number } | null = $state(null);

  function down(event: PointerEvent, design: DesignSnapshot, index: number) {
    if (event.button !== 0) return;
    event.preventDefault();
    const grip = event.currentTarget as HTMLElement;
    grip.focus();
    grip.setPointerCapture?.(event.pointerId);
    drag = { id: design.id, pointer: event.pointerId, x: event.clientX, by: 0, to: index };
  }

  function moved(event: PointerEvent) {
    if (!drag || event.pointerId !== drag.pointer || !list) return;
    drag.by = event.clientX - drag.x;
    // Its place among the others: before each one whose middle it has not passed.
    const items = [...list.querySelectorAll<HTMLElement>('li')];
    const others = items.filter((item) => item.dataset.design !== String(drag?.id));
    drag.to = others.filter((item) => {
      const box = item.getBoundingClientRect();
      return box.left + box.width / 2 < event.clientX;
    }).length;
  }

  function up(event: PointerEvent, design: DesignSnapshot) {
    if (!drag || event.pointerId !== drag.pointer) return;
    const { to } = drag;
    drag = null;
    void move(design, to);
  }

  /** The design that the drag would put the dragged one before (or after the last). */
  const dropAt = $derived.by(() => {
    const dragged = drag;
    if (!dragged) return null;
    const from = designs.findIndex((d) => d.id === dragged.id);
    if (dragged.to === from) return null;
    const others = designs.filter((d) => d.id !== dragged.id);
    return dragged.to < others.length ? { id: others[dragged.to].id, after: false } : { id: others.at(-1)!.id, after: true };
  });

  let renaming: DesignSnapshot | null = $state(null);
  let newName = $state('');
  let renameOpen = $state(false);

  function askName(design: DesignSnapshot) {
    renaming = design;
    newName = design.name;
    renameOpen = true;
  }

  function rename(event: SubmitEvent) {
    event.preventDefault();
    if (!renaming || newName.trim() === '') return;
    if (engine.dispatch({ type: 'renameDesign', design: renaming.id, name: newName })) renameOpen = false;
  }
</script>

<section class="strip" aria-labelledby="{uid}-title">
  <h2 class="tl-sr-only" id="{uid}-title">{t('strip.label')}</h2>
  <ul class="designs" aria-labelledby="{uid}-title" bind:this={list} bind:clientWidth={listWidth}>
    {#each designs as design, index (design.id)}
      <li
        class={['design', drag?.id === design.id && 'dragged', dropAt?.id === design.id && (dropAt.after ? 'drop-after' : 'drop-before')]}
        aria-current={design.shown ? 'true' : undefined}
        data-design={design.id}
        style:transform={drag?.id === design.id ? `translateX(${drag.by}px)` : undefined}
      >
        {#if design.shown && designs.length > 1}
          <button
            type="button"
            class="tl-btn tl-btn--ghost tl-btn--icon grip"
            aria-label={t('strip.move', { name: design.name })}
            aria-describedby="{uid}-move-help"
            title={t('strip.moveHelp')}
            onkeydown={(event) => keys(event, design, index)}
            onpointerdown={(event) => down(event, design, index)}
            onpointermove={moved}
            onpointerup={(event) => up(event, design)}
            onpointercancel={() => (drag = null)}
          >
            <GripVertical class="tl-icon" aria-hidden="true" />
          </button>
        {/if}
        <button type="button" class="choose" onclick={() => show(design)}>
          <span class="picture"><GarmentPicture kind={designPicture(design.template)} /></span>
          <span class="name" title={design.name}>{design.name}</span>
        </button>
        {#if design.shown}
          <Menu label={t('strip.actions', { name: design.name })} side="top" align="start">
            <MenuItem label={t('strip.duplicate')} icon={Copy} onSelect={() => engine.dispatch({ type: 'duplicateDesign', design: design.id })} />
            <MenuItem label={t('strip.rename')} icon={Pencil} onSelect={() => askName(design)} />
            <MenuItem label={t('strip.moveLeft')} icon={ChevronLeft} disabled={index === 0} onSelect={() => move(design, index - 1)} />
            <MenuItem label={t('strip.moveRight')} icon={ChevronRight} disabled={index === designs.length - 1} onSelect={() => move(design, index + 1)} />
            <MenuSeparator />
            <MenuItem label={t('strip.delete')} icon={Trash2} danger disabled={designs.length < 2} onSelect={() => engine.dispatch({ type: 'deleteDesign', design: design.id })} />
          </Menu>
        {/if}
      </li>
    {:else}
      <li class="design" aria-current="true">
        <span class="choose">
          <span class="picture"><GarmentPicture kind={designPicture(null)} /></span>
          <span class="name" title={name}>{name}</span>
        </span>
      </li>
    {/each}
  </ul>
  {#if oncollection && designs.length > 0}
    <Button class="all" icon={LayoutGrid} pressed={collection} data-collection-toggle onclick={oncollection}><span class="label">{t('strip.all')}</span></Button>
  {/if}
  <Menu side="top" align="start">
    {#snippet trigger(props)}
      <Button {...props} class="add" icon={Plus}><span class="label">{t('strip.add')}</span></Button>
    {/snippet}
    {#each templates as template (template.id)}
      <MenuItem label={templateName(template.id)} onSelect={() => add(template)} />
    {/each}
  </Menu>
  <p class="tl-sr-only" id="{uid}-move-help">{t('strip.moveHelp')}</p>
  <p class="tl-sr-only" role="status">{announced}</p>
</section>

<Dialog bind:open={renameOpen} title={t('strip.renameTitle')}>
  <form id="{uid}-rename" onsubmit={rename}>
    <TextField label={t('strip.name')} bind:value={newName} error={newName.trim() === '' ? t('strip.nameEmpty') : undefined} autocomplete="off" />
  </form>
  {#snippet footer()}
    <Button onclick={() => (renameOpen = false)}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="{uid}-rename" disabled={newName.trim() === ''}>{t('strip.renameConfirm')}</Button>
  {/snippet}
</Dialog>

<style>
  .strip {
    container-type: inline-size;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    padding: var(--space-2) var(--space-3);
    background: var(--surface-panel);
    border-top: 1px solid var(--line);
  }
  .designs {
    display: flex;
    flex: 0 1 auto;
    gap: var(--tl-gap-target);
    min-width: 0;
    margin: 0;
    /* Room for the focus ring in a list that scrolls. */
    padding: var(--space-1);
    overflow-x: auto;
    list-style: none;
  }
  .design {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--tl-gap-target);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
  }
  .design[aria-current='true'] {
    background: var(--selection-wash);
    border-color: var(--selection-line);
  }
  /* Solid, over the designs that it passes. */
  .design.dragged {
    z-index: 1;
    background: var(--surface-panel);
    border-color: var(--selection-line);
  }
  /* Where the dragged design goes. */
  .drop-before::before,
  .drop-after::after {
    content: '';
    position: absolute;
    top: 0;
    bottom: 0;
    width: 3px;
    background: var(--selection-line);
  }
  .drop-before::before {
    left: calc(var(--tl-gap-target) / -2 - 2px);
  }
  .drop-after::after {
    right: calc(var(--tl-gap-target) / -2 - 2px);
  }
  .grip {
    flex: none;
    cursor: grab;
    touch-action: none;
  }
  .choose {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-width: var(--tl-h);
    max-width: 240px;
    height: var(--tl-h);
    margin: 0;
    padding: var(--space-1) var(--space-3) var(--space-1) var(--space-1);
    font: inherit;
    color: var(--ink);
    background: transparent;
    border: 0;
    border-radius: var(--radius-md);
  }
  button.choose {
    cursor: pointer;
  }
  .picture {
    flex: none;
    width: calc(var(--tl-h) - 8px);
    height: calc(var(--tl-h) - 8px);
    color: var(--ink);
  }
  .name {
    min-width: 0;
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .strip :global(.add),
  .strip :global(.all) {
    flex: none;
  }
  /* A narrow strip (an upright iPad with the library open): the designs get the room. */
  @container (max-width: 719px) {
    .label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }
</style>
