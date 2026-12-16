<!--
@component
Root of a Toile app. Sets the theme and the density on <html> (so menus and dialogs that open in a
portal get them too), gives tooltips their timing, and shows the messages from `toast()`.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Tooltip } from 'bits-ui';
  import Toaster from './Toaster.svelte';
  import { setToileSettings, type Density, type DensitySetting, type Theme } from '../context.js';

  interface Props {
    /** `light` is Ecru (the default), `dark` is Nocturne. */
    theme?: Theme;
    /**
     * `auto` uses touch density when the device has a coarse pointer (a touch screen), also with a
     * mouse or trackpad (iPad with a keyboard: the other hand taps the toolbars); else compact.
     */
    density?: DensitySetting;
    /** Show the messages from `toast()`. Default: true. */
    toaster?: boolean;
    children?: Snippet;
  }
  let { theme = $bindable('light'), density = $bindable('auto'), toaster = true, children }: Props = $props();

  let coarse = $state(false);
  $effect(() => {
    const query = window.matchMedia('(any-pointer: coarse)');
    coarse = query.matches;
    const update = (e: MediaQueryListEvent) => (coarse = e.matches);
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
  });

  const resolvedDensity: Density = $derived(density === 'auto' ? (coarse ? 'touch' : 'compact') : density);

  $effect(() => {
    const root = document.documentElement;
    root.dataset.theme = theme;
    root.dataset.density = resolvedDensity;
    root.style.colorScheme = theme;
  });

  setToileSettings({
    get theme() {
      return theme;
    },
    set theme(value: Theme) {
      theme = value;
    },
    get density() {
      return density;
    },
    set density(value: DensitySetting) {
      density = value;
    },
    get resolvedDensity() {
      return resolvedDensity;
    },
  });
</script>

<Tooltip.Provider delayDuration={500} skipDelayDuration={300}>
  {@render children?.()}
  {#if toaster}
    <Toaster />
  {/if}
</Tooltip.Provider>
