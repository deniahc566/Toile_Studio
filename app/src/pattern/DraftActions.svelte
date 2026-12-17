<!--
The buttons of a draft (ticket 43): what the keys do while the outline (Draw piece), the internal
line or the Sew tool's side A has points, for a person without a keyboard (an iPad). Remove last
point (Backspace), Cancel (Esc), and Close piece or Add internal line (Enter) when it is possible.
The tooltips give the keys. The overlay floats at the top right of the 2D pane (the design
system's `tl-overlay`, at an edge): away from the hand that draws and from the middle of the view,
where a piece is drawn. It is only as large as its buttons, so the canvas around it gets every
pointer. Nothing shows without a draft.
-->
<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import Delete from '@lucide/svelte/icons/delete';
  import X from '@lucide/svelte/icons/x';
  import { tick } from 'svelte';
  import { Button, Tooltip, type IconComponent, type TriggerProps } from '@toile/ui';
  import { t } from '../i18n/i18n.svelte.js';
  import type { DraftAction, Tools } from './tools.svelte.js';

  interface Props {
    tools: Tools;
    /** Gives the focus to the canvas, when the button that had it is gone (the keys work there). */
    onfocuslost?: () => void;
  }
  let { tools, onfocuslost }: Props = $props();

  const draft = $derived(tools.activeDraft);
  const ICONS: Record<DraftAction['id'], IconComponent> = { removeLast: Delete, cancel: X, finish: Check };

  /**
   * The trigger props of the tooltip, with the action after the tooltip's own click. Enter and
   * Space on the button press it: they do not go on to the window as the draft's keys.
   */
  function withAction(props: TriggerProps, action: () => void): TriggerProps {
    const click = props.onclick as ((event: MouseEvent) => void) | undefined;
    return {
      ...props,
      onclick: (event: MouseEvent) => {
        click?.(event);
        action();
        void keepFocus();
      },
      onkeydown: (event: KeyboardEvent) => {
        if (event.key === 'Enter' || event.key === ' ') event.stopPropagation();
      },
    };
  }

  async function keepFocus() {
    await tick();
    const active = document.activeElement;
    if (!active || active === document.body) onfocuslost?.();
  }
</script>

{#if draft?.open}
  <div class="tl-overlay draft-actions" role="group" aria-label={t(`tool.${draft.tool}`)} data-testid="draft-actions">
    {#each draft.actions as action (action.id)}
      {#if action.enabled}
        <Tooltip text={t(action.label)} shortcut={action.shortcut}>
          {#snippet trigger(props)}
            <Button {...withAction(props, () => action.run())} variant={action.id === 'finish' ? 'primary' : 'ghost'} icon={ICONS[action.id]}>
              {t(action.label)}
            </Button>
          {/snippet}
        </Tooltip>
      {/if}
    {/each}
  </div>
{/if}

<style>
  /* At the top right of the pane (the design system keeps floating controls at the edges); it
     wraps in a narrow pane. */
  .draft-actions {
    top: var(--space-2);
    right: var(--space-2);
    max-width: calc(100% - 2 * var(--space-2));
    box-sizing: border-box;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  /* Touch: the buttons keep their 44 px height with less space at the sides, so the three of
     them fit on one row in the 2D pane of an 11-inch iPad in landscape (400 px). */
  :global([data-density='touch']) .draft-actions {
    --tl-pad-x: var(--space-2);
  }
  :global([data-density='touch']) .draft-actions :global(.tl-btn) {
    gap: var(--space-1);
  }
</style>
