<!--
@component
A measurement. Type a value or an expression (`400+12`, `16in`, `41.2cm`), drag the label to scrub,
or use the arrow keys: Shift × 10, Alt × 0.1, Page Up and Page Down × 10. Enter applies the value,
Escape puts back the last one.
-->
<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import { clamp, decimalsOf, evaluate, roundTo } from '../numeric.js';
  import { getPropContext, getUiText } from '../context.js';

  type Axis = 'warp' | 'weft' | 'bias';
  interface Props
    extends Omit<HTMLInputAttributes, 'value' | 'min' | 'max' | 'step' | 'type' | 'onchange' | 'oninput'> {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    /** Decimals shown. Default: the decimals of `step`. */
    precision?: number;
    /** mm, cm, in, %, °. Other length units that people type are converted to it. */
    unit?: string;
    /** Short label on the scrub handle: "W", "H", "X". */
    label?: string;
    /** Colors the label dot: warp (cobalt), weft (orange), bias (violet). */
    axis?: Axis;
    /** Called each time the value changes (key, scrub, Enter, blur). */
    onchange?: (value: number) => void;
  }
  let {
    value = $bindable(0),
    min = -Infinity,
    max = Infinity,
    step = 1,
    precision,
    unit,
    label,
    axis,
    onchange,
    disabled = false,
    id,
    class: cls,
    ...rest
  }: Props = $props();

  const PX_PER_STEP = 2;
  const uid = $props.id();
  const inputId = $derived(id ?? `${uid}-input`);
  const scrubId = `${uid}-scrub`;
  const prop = getPropContext();

  const decimals = $derived(precision ?? decimalsOf(step));
  const ui = getUiText();
  /** The value as the field shows it: a decimal comma in Vietnamese (ticket 39). Typing takes a comma or a point. */
  const format = (v: number, d: number) => ui.number(v, d);
  let input = $state<HTMLInputElement>();
  let editing = $state(false);
  let draft = $state('');
  const parsed = $derived(editing ? evaluate(draft, unit) : value);
  const invalid = $derived(editing && draft.trim() !== '' && parsed === null);
  const text = $derived(editing ? draft : format(value, decimals));
  const labelledBy = $derived(
    rest['aria-label'] ? undefined : [prop?.labelId, label || axis ? scrubId : null].filter(Boolean).join(' ') || undefined,
  );

  /** Sets the value and returns it: a bound getter may still give the old one until the next render. */
  function set(next: number): number {
    const v = clamp(roundTo(next, decimals), min, max);
    if (v === value) return v;
    value = v;
    onchange?.(v);
    return v;
  }

  function selectAll() {
    queueMicrotask(() => input?.select());
  }

  function nudge(e: KeyboardEvent, direction: 1 | -1, big = false) {
    const factor = big || e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
    draft = format(set((parsed ?? value) + direction * step * factor), decimals);
    selectAll();
  }

  function onkeydown(e: KeyboardEvent) {
    switch (e.key) {
      case 'ArrowUp':
        e.preventDefault();
        nudge(e, 1);
        break;
      case 'ArrowDown':
        e.preventDefault();
        nudge(e, -1);
        break;
      case 'PageUp':
        e.preventDefault();
        nudge(e, 1, true);
        break;
      case 'PageDown':
        e.preventDefault();
        nudge(e, -1, true);
        break;
      case 'Enter':
        e.preventDefault();
        if (parsed === null) return;
        draft = format(set(parsed), decimals);
        selectAll();
        break;
      case 'Escape':
        if (draft !== format(value, decimals)) {
          e.stopPropagation();
          draft = format(value, decimals);
          selectAll();
        }
        break;
    }
  }

  /** The text the field showed when it took the focus. */
  let shown = '';

  function onfocus() {
    editing = true;
    draft = shown = format(value, decimals);
    selectAll();
  }

  function onblur() {
    // Only a text that was changed: a field that took the focus and lost it keeps its value (a
    // value with more decimals than the field shows, like a drafted 11.16 cm, is not rounded).
    if (parsed !== null && draft !== shown) set(parsed);
    editing = false;
  }

  // ---- scrub: drag the label left or right ----
  let drag: { pointer: number; x: number; start: number; moved: boolean } | null = null;
  let dragged = false;

  function scrubDown(e: PointerEvent) {
    if (disabled || e.button !== 0) return;
    e.preventDefault();
    if (editing) input?.blur();
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
    drag = { pointer: e.pointerId, x: e.clientX, start: value, moved: false };
  }

  function scrubMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    const dx = e.clientX - drag.x;
    if (!drag.moved && Math.abs(dx) < 3) return;
    drag.moved = true;
    const factor = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
    set(drag.start + Math.round(dx / PX_PER_STEP) * step * factor);
  }

  function scrubUp(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    dragged = drag.moved;
    drag = null;
  }

  function scrubClick(e: MouseEvent) {
    if (dragged) {
      e.preventDefault();
      dragged = false;
    }
  }
</script>

<div class={['tl-field', 'tl-num', invalid && 'tl-field--invalid', cls]} data-disabled={disabled || undefined}>
  {#if label || axis}
    <!-- Scrubbing is a pointer shortcut; the keyboard path is the arrow keys in the input. -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <label
      for={inputId}
      id={scrubId}
      class="tl-num__scrub"
      onpointerdown={scrubDown}
      onpointermove={scrubMove}
      onpointerup={scrubUp}
      onpointercancel={scrubUp}
      onclick={scrubClick}
    >
      {#if axis}<span class={['tl-axis-dot', `tl-axis-dot--${axis}`]} aria-hidden="true"></span>{/if}
      {label ?? ''}
    </label>
  {/if}
  <input
    bind:this={input}
    id={inputId}
    type="text"
    inputmode="decimal"
    role="spinbutton"
    autocomplete="off"
    spellcheck="false"
    value={text}
    oninput={(e) => (draft = e.currentTarget.value)}
    aria-valuenow={value}
    aria-valuemin={Number.isFinite(min) ? min : undefined}
    aria-valuemax={Number.isFinite(max) ? max : undefined}
    aria-valuetext={unit ? `${format(value, decimals)} ${unit}` : format(value, decimals)}
    aria-invalid={invalid || undefined}
    aria-labelledby={labelledBy}
    {disabled}
    {onkeydown}
    {onfocus}
    {onblur}
    {...rest}
  />
  {#if unit}<span class="tl-field__unit" aria-hidden="true">{unit}</span>{/if}
</div>
