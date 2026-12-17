<!--
@component
A value in a range where the exact number matters less than the feel: opacity, light, playback speed.
For measurements use NumberField.
-->
<script lang="ts">
  import { decimalsOf } from '../numeric.js';
  import { getLocale, getPropContext } from '../context.js';
  import { formatNumber } from '../i18n.js';

  interface Props {
    value?: number;
    min?: number;
    max?: number;
    step?: number;
    label?: string;
    unit?: string;
    disabled?: boolean;
    onchange?: (value: number) => void;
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
    class: cls,
  }: Props = $props();

  const uid = $props.id();
  const inputId = `${uid}-range`;
  const prop = getPropContext();
  const decimals = $derived(decimalsOf(step));
  const locale = getLocale();
  const number = $derived(formatNumber(value, decimals, locale()));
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
      style:--tl-fill="{fill}%"
      aria-valuetext={shown}
      aria-labelledby={!label && prop ? prop.labelId : undefined}
    />
  </div>
</div>
