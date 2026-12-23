<!--
The handles of a design's number options on the 3D garment (v2 ticket 08): the hem, the depth of
the neck, the length of the sleeves. Which option has a handle, and on which edge, is data of the
template and the details; the 3D view says where the handle is on the cloth now
(ViewportView.handles). Dragging it changes the value: the value follows the pointer along the
garment, in the option's range, as one undo step (LiveSlider); Esc gives the drag up.

A handle shows while its part is selected (or a piece that it sits on). It is always there for the
keyboard and a screen reader, as a slider (arrow keys, Page Up and Down, Home and End); when it
takes the focus, its part is selected. A handle that the camera does not see (behind the body)
shows only while it has the focus. The handles keep 44 px to touch, 8 px apart, inside the view.
-->
<script lang="ts">
  import MoveVertical from '@lucide/svelte/icons/move-vertical';
  import { onDestroy } from 'svelte';
  import { detailOptions, setDetailOption, setOption, templateText } from '../design/design.js';
  import { partOfPiece, partsOf } from '../design/parts.js';
  import type { Command, DesignOption, DesignSnapshot, GarmentHandle, OptionValue, PieceId } from '../generated/toile_web.js';
  import { t } from '../i18n/i18n.svelte.js';
  import type { LiveSlider } from '../studio/live-slider.js';
  import { placeHandles, snapValue, type Box } from './handle-layout.js';

  interface Props {
    handles: GarmentHandle[];
    /** The design that the toolbar shows, if its pieces follow its recipe. */
    design: DesignSnapshot | null;
    selected: PieceId[];
    onselect: (pieces: PieceId[]) => void;
    slider: LiveSlider;
  }
  let { handles, design, selected, onselect, slider }: Props = $props();

  type NumberValue = Extract<DesignOption, { kind: 'number' }>;
  interface Item {
    key: string;
    option: NumberValue;
    attach: string | null;
    label: string;
    set: (value: OptionValue) => Command;
  }

  /** The number options of the design and of its details. */
  const items: Item[] = $derived.by(() => {
    if (!design?.live) return [];
    const shown = design;
    const own = shown.options.map((option) => ({ option, attach: null as string | null, set: (value: OptionValue) => setOption(shown, option.name, value) }));
    const detail = detailOptions(shown).map(({ attach, option }) => ({ option, attach, set: (value: OptionValue) => setDetailOption(shown, attach, option.name, value) }));
    return [...own, ...detail].flatMap(({ option, attach, set }) =>
      option.kind === 'number' ? [{ key: `${attach ?? ''}:${option.name}`, option, attach, set, label: templateText(`designOption.${option.name}`) }] : [],
    );
  });

  /** The handle that the pointer drags. */
  let drag = $state<{
    key: string;
    piece: PieceId;
    pointerId: number;
    /** Where the pointer went down, the value then, and the screen px of 1 cm of it. */
    x: number;
    y: number;
    value: number;
    sx: number;
    sy: number;
    /** Where the handle was. */
    at: { x: number; y: number };
    moved: boolean;
    last: number;
  } | null>(null);
  /** The handle with the keyboard focus. */
  let focused = $state<{ key: string; piece: PieceId } | null>(null);

  let root: HTMLElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);

  /** The boxes of the view's own things over the canvas (the fit map's legend, a hint). */
  function blocked(): Box[] {
    const view = root?.parentElement;
    if (!view || !root) return [];
    const origin = root.getBoundingClientRect();
    return [...view.querySelectorAll('.fit-legend, .hint')].map((element) => {
      const box = element.getBoundingClientRect();
      return { left: box.left - origin.left, top: box.top - origin.top, right: box.right - origin.left, bottom: box.bottom - origin.top };
    });
  }

  /** Each option's handle: on which piece, whether it shows, and where. */
  const placed = $derived.by(() => {
    const list = items.flatMap((item) => {
      const spots = handles.filter((h) => h.design === design?.id && h.option === item.option.name && h.attach === item.attach);
      if (spots.length === 0) return [];
      const active = drag?.key === item.key ? drag.piece : focused?.key === item.key ? focused.piece : null;
      const spot =
        spots.find((h) => h.piece === active) ??
        spots.find((h) => h.visible && selected.includes(h.piece)) ??
        spots.find((h) => h.visible) ??
        spots[0];
      const kind = item.attach ?? 'body';
      const inPart = selected.some((id) => partOfPiece(design, id)?.kind === kind || spots.some((h) => h.piece === id));
      const shown = (inPart && spot.visible) || drag?.key === item.key || focused?.key === item.key;
      // While dragged it goes with the pointer along the garment: the cloth moves under it.
      const at = drag?.key === item.key ? { x: drag.at.x + drag.sx * (item.option.value - drag.value), y: drag.at.y + drag.sy * (item.option.value - drag.value) } : spot;
      return [{ item, spot, shown, x: at.x, y: at.y }];
    });
    const shown = list.filter((h) => h.shown);
    const places = placeHandles(shown, { width, height }, blocked());
    return list.map((handle) => {
      const i = shown.indexOf(handle);
      return i < 0 ? handle : { ...handle, ...places[i] };
    });
  });

  type Placed = (typeof placed)[number];

  function down(event: PointerEvent, handle: Placed) {
    if (event.button !== 0 || drag || slider.moving) return;
    // The canvas and the page get nothing of it, and the keyboard focus stays where it is.
    event.preventDefault();
    event.stopPropagation();
    (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
    let { dx: sx, dy: sy } = handle.spot;
    // Seen along the direction of the drag, it does not move on the screen: down then lengthens.
    if (Math.hypot(sx, sy) < 2) [sx, sy] = [0, 6];
    drag = { key: handle.item.key, piece: handle.spot.piece, pointerId: event.pointerId, x: event.clientX, y: event.clientY, value: handle.item.option.value, sx, sy, at: { x: handle.x, y: handle.y }, moved: false, last: handle.item.option.value };
    window.addEventListener('keydown', escape, true);
  }

  function move(event: PointerEvent, item: Item) {
    if (!drag || drag.pointerId !== event.pointerId || drag.key !== item.key) return;
    const [dx, dy] = [event.clientX - drag.x, event.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 3) return;
    drag.moved = true;
    const value = snapValue(drag.value + (dx * drag.sx + dy * drag.sy) / (drag.sx * drag.sx + drag.sy * drag.sy), item.option);
    if (value === drag.last) return;
    drag.last = value;
    slider.input(item.set(value));
  }

  function end(commit: boolean) {
    if (!drag) return;
    drag = null;
    window.removeEventListener('keydown', escape, true);
    if (commit) slider.commit(null);
    else slider.cancel();
  }

  function escape(event: KeyboardEvent) {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    end(false);
  }

  onDestroy(() => {
    end(false);
    if (focused) slider.commit(null);
  });

  function keydown(event: KeyboardEvent, item: Item) {
    const { value, min, max, step } = item.option;
    const to: Record<string, number> = {
      ArrowUp: value + step,
      ArrowRight: value + step,
      ArrowDown: value - step,
      ArrowLeft: value - step,
      PageUp: value + 5 * step,
      PageDown: value - 5 * step,
      Home: min,
      End: max,
    };
    if (!(event.key in to) || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    const next = snapValue(to[event.key], item.option);
    const command = next === value ? null : item.set(next);
    // A held key is one change from the first repeat on; a single press is one command.
    if (event.repeat) slider.input(command);
    else slider.commit(command);
  }

  function focus(handle: Placed) {
    focused = { key: handle.item.key, piece: handle.spot.piece };
    const kind = handle.item.attach ?? 'body';
    if (selected.some((id) => partOfPiece(design, id)?.kind === kind || id === handle.spot.piece)) return;
    const part = design?.live ? partsOf(design).find((p) => p.kind === kind) : undefined;
    onselect(part?.pieces ?? [handle.spot.piece]);
  }

  function blur() {
    focused = null;
    slider.commit(null);
  }

  /** The angle of the arrows: along the drag on the screen. */
  const angle = (spot: GarmentHandle) => (Math.hypot(spot.dx, spot.dy) < 2 ? 0 : (Math.atan2(spot.dy, spot.dx) * 180) / Math.PI - 90);
</script>

<div class="handles" bind:this={root} bind:clientWidth={width} bind:clientHeight={height}>
  {#each placed as handle (handle.item.key)}
    {@const option = handle.item.option}
    <div
      class={['handle', !handle.shown && 'idle', drag?.key === handle.item.key && 'dragged']}
      role="slider"
      tabindex="0"
      aria-label={t('handle.name', { option: handle.item.label })}
      aria-orientation="vertical"
      aria-valuemin={option.min}
      aria-valuemax={option.max}
      aria-valuenow={option.value}
      aria-valuetext={t('handle.value', { value: option.value })}
      data-handle={option.name}
      style:transform="translate({handle.x - 22}px, {handle.y - 22}px)"
      onpointerdown={(event) => down(event, handle)}
      onpointermove={(event) => move(event, handle.item)}
      onpointerup={(event) => drag?.pointerId === event.pointerId && end(true)}
      onpointercancel={(event) => drag?.pointerId === event.pointerId && end(false)}
      onkeydown={(event) => keydown(event, handle.item)}
      onkeyup={() => slider.commit(null)}
      onfocus={() => focus(handle)}
      onblur={blur}
    >
      <span class="knob" style:rotate="{angle(handle.spot)}deg"><MoveVertical size={18} aria-hidden="true" /></span>
      <span class={['value', handle.y < 56 && 'below']} aria-hidden="true">{t('handle.label', { option: handle.item.label, value: option.value })}</span>
    </div>
  {/each}
</div>

<style>
  .handles {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
  }
  .handle {
    position: absolute;
    top: 0;
    left: 0;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    outline: none;
    pointer-events: auto;
    touch-action: none;
    -webkit-user-select: none;
    user-select: none;
    cursor: grab;
  }
  .dragged {
    cursor: grabbing;
  }
  /* Not shown, but there for the keyboard and a screen reader. */
  .idle {
    opacity: 0;
    pointer-events: none;
  }
  /* The selection's gold, ringed light then dark: it reads on light and on dark fabric. */
  .knob {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    color: var(--viewport-bottom);
    background: var(--viewport-selection);
    border-radius: 50%;
    box-shadow:
      0 0 0 2px var(--viewport-cloth),
      0 0 0 5px var(--viewport-halo);
  }
  .handle:focus-visible .knob {
    outline: 2px solid var(--viewport-cloth);
    outline-offset: 6px;
  }
  /* The name and the value, while it is dragged or has the keyboard focus. */
  .value {
    position: absolute;
    bottom: calc(100% + var(--space-1));
    display: none;
    padding: 1px var(--space-2);
    font-size: var(--tl-label);
    white-space: nowrap;
    color: var(--ink);
    background: var(--surface-raised);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    pointer-events: none;
  }
  .below {
    top: calc(100% + var(--space-1));
    bottom: auto;
  }
  .dragged .value,
  .handle:focus-visible .value {
    display: block;
  }
</style>
