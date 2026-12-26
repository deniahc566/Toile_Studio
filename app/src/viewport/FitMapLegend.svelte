<!--
The legend of the fit map (ticket 33), in an overlay at the bottom right of the 3D view: the strain
scale in % (for a knit with a stretch limit, v2 ticket 37: the share of that limit that is used) with its values (the colors of the cloth) and the three fit levels with their limits
(the hatching on the cloth). The numbers come from the engine's one table (fitMapScale()).
-->
<script lang="ts">
  import { MapLegend } from '@toile/ui';
  import { fitMapScale } from '../generated/toile_web.js';
  import { fitBins } from './fit-map.js';
  import { t } from '../i18n/i18n.svelte.js';

  interface Props {
    /** There is a cloth to show the strain of (Simulate was started). */
    hasCloth: boolean;
    /** A worn fabric has a stretch limit (v2 ticket 37), and a worn fabric has none. */
    knit?: boolean;
    woven?: boolean;
  }
  let { hasCloth, knit = false, woven = true }: Props = $props();

  const scale = fitMapScale();
</script>

<div class="tl-overlay fit-legend" data-testid="fit-legend">
  {#if woven}
    <MapLegend title={t('fit.strain')} unit="%" min={0} max={scale.max} ticks={scale.ticks} bins={fitBins(scale)} />
  {/if}
  {#if knit}
    <MapLegend title={t('fit.ofLimit')} unit="%" min={0} max={scale.knitMax} ticks={scale.ticks} bins={fitBins(scale, true)} />
  {/if}
  {#if !hasCloth}
    <p class="note">{t('fit.startSimulation')}</p>
  {/if}
</div>

<style>
  .fit-legend {
    right: var(--space-2);
    bottom: var(--space-2);
    display: grid;
    gap: var(--space-2);
    width: 240px;
    max-width: calc(100% - 2 * var(--space-2));
    box-sizing: border-box;
    padding: var(--space-2) var(--space-3);
  }
  .fit-legend :global(.tl-legend) {
    width: auto;
  }
  .note {
    margin: 0;
    font-size: 11px;
    color: var(--ink);
  }
</style>
