<!--
@component
The key of a 3D map. `continuous`: the perceptual color scale with numbers (strain, stress, pressure).
`fit`: three fit levels told apart by hatching and lightness, not by red and green.
-->
<script lang="ts">
  import { format } from '../numeric.js';

  interface Bin {
    kind: 'ok' | 'tight' | 'over';
    label: string;
  }
  interface Props {
    title: string;
    mode?: 'continuous' | 'fit';
    unit?: string;
    min?: number;
    max?: number;
    /** Number of values under the bar. */
    ticks?: number;
    precision?: number;
    bins?: Bin[];
    class?: string;
  }
  let {
    title,
    mode = 'continuous',
    unit,
    min = 0,
    max = 100,
    ticks = 5,
    precision = 0,
    bins = [
      { kind: 'ok', label: 'Fits' },
      { kind: 'tight', label: 'Tight' },
      { kind: 'over', label: 'Too tight' },
    ],
    class: cls,
  }: Props = $props();

  const values = $derived(
    Array.from({ length: Math.max(2, ticks) }, (_, i) => min + ((max - min) * i) / (Math.max(2, ticks) - 1)),
  );
</script>

<figure class={['tl-legend', cls]}>
  <figcaption class="tl-legend__title">
    <span class="tl-label">{title}</span>
    {#if unit}<span class="tl-field__unit">{unit}</span>{/if}
  </figcaption>
  {#if mode === 'continuous'}
    <div class="tl-legend__bar" aria-hidden="true"></div>
    <div class="tl-legend__ticks">
      {#each values as v, i (i)}<span>{format(v, precision)}</span>{/each}
    </div>
  {:else}
    <ul class="tl-legend__bins">
      {#each bins as bin (bin.kind)}
        <li class="tl-bin">
          <span class={['tl-bin__chip', `tl-bin__chip--${bin.kind}`]} aria-hidden="true"></span>{bin.label}
        </li>
      {/each}
    </ul>
  {/if}
</figure>
