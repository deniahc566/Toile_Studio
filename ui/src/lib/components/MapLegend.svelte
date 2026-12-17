<!--
@component
The key of a 3D map. `continuous`: the perceptual color scale with numbers (strain, stress, pressure).
`fit`: three fit levels told apart by hatching and lightness, not by red and green.
A `continuous` legend with `bins` shows the scale and the fit levels under it (the fit map). A bin's
`range` gives its values ("3 to 10 %"); the levels then show one per row. A bin without a `label`
has the name of its `kind` (Fits, Tight, Too tight), in the provider's language.
-->
<script lang="ts">
  import { getUiText } from '../context.js';

  interface Bin {
    kind: 'ok' | 'tight' | 'over';
    /** Default: the name of the level of `kind`. */
    label?: string;
    /** The values of the level, after the label ("Less than 3 %"). */
    range?: string;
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
    /** The fit levels. `fit` mode shows Fits, Tight and Too tight without them. */
    bins?: Bin[];
    class?: string;
  }
  let { title, mode = 'continuous', unit, min = 0, max = 100, ticks = 5, precision = 0, bins, class: cls }: Props = $props();

  const ui = getUiText();
  const names = { ok: 'ui.fits', tight: 'ui.tight', over: 'ui.tooTight' } as const;
  const fitBins: Bin[] = [{ kind: 'ok' }, { kind: 'tight' }, { kind: 'over' }];
  const shownBins = $derived(bins ?? (mode === 'fit' ? fitBins : []));
  const ranges = $derived(shownBins.some((bin) => bin.range));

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
      {#each values as v, i (i)}<span>{ui.number(v, precision)}</span>{/each}
    </div>
  {/if}
  {#if shownBins.length > 0}
    <ul class={['tl-legend__bins', ranges && 'tl-legend__bins--ranges']}>
      {#each shownBins as bin (bin.kind)}
        <li class="tl-bin" data-kind={bin.kind}>
          <span class={['tl-bin__chip', `tl-bin__chip--${bin.kind}`]} aria-hidden="true"></span>{bin.label ?? ui.text(names[bin.kind])}
          {#if bin.range}<span class="tl-bin__range">{bin.range}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</figure>
