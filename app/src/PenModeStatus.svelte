<!--
The status bar item of pen mode (input/pointer-policy.svelte.ts). After the first Apple Pencil
contact, fingers only pan and zoom; the button stops pen mode until the pen touches a canvas again.
-->
<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import { IconButton } from '@toile/ui';
  import type { InputSession } from './input/pointer-policy.svelte.js';
  import { t } from './i18n/i18n.svelte.js';

  let { input }: { input: InputSession } = $props();
</script>

{#if input.penMode}
  <span class="tl-statusbar__item pen-mode" data-testid="pen-mode">
    {t('pen.mode')}
    <IconButton icon={X} label={t('pen.stop')} tooltipSide="top" onclick={() => input.turnOffPenMode()} />
  </span>
{/if}

<style>
  .pen-mode {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
  }
  /* The status bar is 24 px high in both densities. */
  .pen-mode :global(.tl-btn) {
    width: 24px;
    min-width: 24px;
    height: 22px;
  }
  .pen-mode :global(.tl-icon) {
    width: 14px;
    height: 14px;
  }
  /* At touch density the button's target is 44 x 44 px around it (ticket 62), the bar stays 24 px. */
  :global([data-density='touch']) .pen-mode :global(.tl-btn) {
    position: relative;
  }
  :global([data-density='touch']) .pen-mode :global(.tl-btn)::after {
    content: '';
    position: absolute;
    inset: -11px -10px;
  }
</style>
