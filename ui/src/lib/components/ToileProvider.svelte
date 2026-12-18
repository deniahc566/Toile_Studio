<!--
@component
Root of a Toile app. Sets the theme, the density and the language (`lang`) on <html> (so menus and
dialogs that open in a portal get them too), gives tooltips their timing, and shows the messages
from `toast()`. The components take their built-in texts and number format from `locale`.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Tooltip } from 'bits-ui';
  import Toaster from './Toaster.svelte';
  import { setToileSettings, type Density, type DensitySetting, type Theme } from '../context.js';
  import type { Locale } from '../i18n.js';

  interface Props {
    /** `light` is Ecru (the default), `dark` is Nocturne. */
    theme?: Theme;
    /**
     * `auto` uses touch density when the device has a coarse pointer (a touch screen), also with a
     * mouse or trackpad (iPad with a keyboard: the other hand taps the toolbars); else compact.
     */
    density?: DensitySetting;
    /** The language of the interface (ticket 39). Default: English. */
    locale?: Locale;
    /** Show the messages from `toast()`. Default: true. */
    toaster?: boolean;
    children?: Snippet;
  }
  let { theme = $bindable('light'), density = $bindable('auto'), locale = 'en', toaster = true, children }: Props = $props();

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
  $effect(() => {
    document.documentElement.lang = locale;
  });
  // iOS Safari shows :active (the press feedback of the controls) only on a page that listens to
  // touchstart. A passive listener that does nothing.
  $effect(() => {
    const listen = () => {};
    document.addEventListener('touchstart', listen, { passive: true });
    return () => document.removeEventListener('touchstart', listen);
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
    get locale() {
      return locale;
    },
  });
</script>

<Tooltip.Provider delayDuration={500} skipDelayDuration={300}>
  {@render children?.()}
  {#if toaster}
    <Toaster />
  {/if}
</Tooltip.Provider>
