<!--
The buttons of a draft (ticket 43): what the keys do while the outline (Draw piece), the internal
line or the Sew tool's side A has points, for a person without a keyboard (an iPad). Remove last
point (Backspace), Cancel (Esc), and Close piece or Add internal line (Enter) when it is possible.
The tooltips give the keys. Ticket 62: they are in the 2D pane header (PatternPane.svelte), at its
left, near the tool rail and the hand that does not draw, so they never cover the drawing area.
Nothing shows without a draft. Enter and Space on a focused button press it (`isShortcutBlocked`
of `@toile/ui`), not the draft's keys.
-->
<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import Delete from '@lucide/svelte/icons/delete';
  import X from '@lucide/svelte/icons/x';
  import { tick } from 'svelte';
  import { Button, type IconComponent } from '@toile/ui';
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
   * The button that a pointer went down on. A browser can move the click of a tap next to a button
   * onto the button (Chromium's touch adjustment): a tap on the canvas near the overlay would add a
   * point and press the button. So a click acts only on the button that the pointer pressed, or
   * from the keyboard (Enter, Space: `detail` 0).
   */
  let pressed: DraftAction['id'] | null = null;

  async function run(action: DraftAction, event: MouseEvent) {
    const own = event.detail === 0 || pressed === action.id;
    pressed = null;
    if (!own) return;
    action.run();
    await tick();
    const active = document.activeElement;
    if (!active || active === document.body) onfocuslost?.();
  }
</script>

{#if draft?.open}
  <div class="draft-actions" role="group" aria-label={t(`tool.${draft.tool}`)} data-testid="draft-actions">
    {#each draft.actions as action (action.id)}
      {#if action.enabled}
        <Button
          variant={action.id === 'finish' ? 'primary' : 'ghost'}
          size="dense"
          icon={ICONS[action.id]}
          tooltip={t(action.label)}
          shortcut={action.shortcut}
          onpointerdown={() => (pressed = action.id)}
          onclick={(event) => run(action, event)}
        >
          <span class={action.id === 'finish' ? undefined : 'secondary-label'}>{t(action.label)}</span>
        </Button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  /* Dense buttons (the same 44 px height at touch density), 8 px apart: the three of them and Snap
     fit in the header of a 2D pane of 420 px. */
  .draft-actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--tl-gap-target);
  }
  /* A very narrow 2D pane (under 470 px, PatternPane's container query): Remove last point and
     Cancel show their icon; their name stays for screen readers and in the tooltip. */
  @container pattern-header (width < 470px) {
    .secondary-label {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }
</style>
