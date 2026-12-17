<!--
The splash while Toile starts (ticket 24): the engine (WebAssembly) and the GPU load, then the last
project opens. It covers the window; App.svelte makes the window inert behind it. The mark draws
itself once (not with reduced motion). If the start takes more than 4 s, a line under the splash
tells why.
-->
<script module lang="ts">
  import type { EngineStatus } from './engine.svelte.js';
  import type { GpuStatus } from './gpu.svelte.js';

  /**
   * True while the splash shows: the engine loads, or (after it loaded) the GPU starts or the last
   * project opens. If the engine stops, the window shows at once with its message.
   */
  export function isStarting(engine: EngineStatus, gpu: GpuStatus, restoring: boolean): boolean {
    return engine === 'loading' || (engine === 'ready' && (gpu === 'loading' || restoring));
  }

  /** After this time the splash tells that the start takes longer. */
  export const SLOW_START_MS = 4000;
</script>

<script lang="ts">
  import { Splash } from '@toile/ui';
  import { t } from './i18n/i18n.svelte.js';

  let slow = $state(false);
  $effect(() => {
    const timer = setTimeout(() => (slow = true), SLOW_START_MS);
    return () => clearTimeout(timer);
  });
</script>

<div class="app-splash" data-testid="splash">
  <Splash class="app-splash__splash" />
  <p class="app-splash__slow tl-muted" role="status">
    {#if slow}{t('splash.slow')}{/if}
  </p>
</div>

<style>
  .app-splash {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    align-content: center;
    justify-items: center;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    background: var(--surface-panel);
  }
  .app-splash :global(.app-splash__splash) {
    min-height: 0;
    padding-bottom: var(--space-3);
  }
  /* The line keeps its place, so the splash does not move when it shows. */
  .app-splash__slow {
    min-height: var(--tl-lh);
    margin: 0;
    padding: 0 var(--space-8);
    text-align: center;
  }
</style>
