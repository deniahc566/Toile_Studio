<!--
@component
A value in a range where the exact number matters less than the feel: opacity, light, playback speed.
For measurements use NumberField (a slider can go next to it to try values fast).
`onchange` comes with each move; `oncommit` when the value is set (the pointer lifts, or each key
press).
-->
<script lang="ts">
  import { decimalsOf } from '../numeric.js';
  import { getPropContext, getUiText } from '../context.js';

  interface Props {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    label?: string;
    unit?: string;
    disabled?: boolean;
    onchange?: (value: number) => void;
    /** The value is set: the drag ends (the pointer lifts), or a key changed it. */
    oncommit?: (value: number) => void;
    /** The name of a slider without a visible label (it stands next to a field with the same name). */
    'aria-label'?: string;
    class?: string;
  }
  let {
    value = $bindable(50),
    min = 0,
    max = 100,
    step = 1,
    label,
    unit,
    disabled = false,
    onchange,
    oncommit,
    'aria-label': ariaLabel,
    class: cls,
  }: Props = $props();

  const uid = $props.id();
  const inputId = `${uid}-range`;
  const prop = getPropContext();
  const decimals = $derived(decimalsOf(step));
  const ui = getUiText();
  const number = $derived(ui.number(value, decimals));
  const shown = $derived(unit ? `${number} ${unit}` : number);
  const fill = $derived(max > min ? ((value - min) / (max - min)) * 100 : 0);
</script>

<div class={['tl-control', cls]}>
  {#if label}
    <div class="tl-slider__head">
      <label class="tl-label" for={inputId}>{label}</label>
      <output class="tl-slider__value" for={inputId}>{shown}</output>
    </div>
  {/if}
  <div class="tl-slider">
    <input
      id={inputId}
      type="range"
      {min}
      {max}
      {step}
      {disabled}
      bind:value
      oninput={() => onchange?.(value)}
      onchange={() => oncommit?.(value)}
      style:--tl-fill="{fill}%"
      aria-valuetext={shown}
      aria-label={!label ? ariaLabel : undefined}
      aria-labelledby={!label && !ariaLabel && prop ? prop.labelId : undefined}
    />
  </div>
</div>
