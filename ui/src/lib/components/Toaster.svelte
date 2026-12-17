<!--
@component
Shows the messages from `toast()`. ToileProvider renders one; render it yourself only if you turn
that off. Screen readers hear each new message once (danger messages at once, the others politely).
-->
<script lang="ts">
  import Info from '@lucide/svelte/icons/info';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point';
  import OctagonAlert from '@lucide/svelte/icons/octagon-exclamation-point';
  import X from '@lucide/svelte/icons/x';
  import { toasts, type ToastQueue } from '../toast.svelte.js';
  import { getLocale } from '../context.js';
  import { uiText } from '../i18n.js';

  let { queue = toasts }: { queue?: ToastQueue } = $props();

  const locale = getLocale();
  const icons = { info: Info, success: CircleCheck, warning: TriangleAlert, danger: OctagonAlert };

  let polite = $state('');
  let assertive = $state('');
  let lastId = 0;
  $effect(() => {
    const latest = queue.items.at(-1);
    if (!latest || latest.id <= lastId) return;
    lastId = latest.id;
    if (latest.tone === 'danger') assertive = latest.text;
    else polite = latest.text;
  });
</script>

<div class="tl-sr-only" aria-live="polite" aria-atomic="true">{polite}</div>
<div class="tl-sr-only" aria-live="assertive" aria-atomic="true">{assertive}</div>

{#if queue.items.length}
  <section aria-label={uiText(locale(), 'ui.messages')}>
  <ol class="tl-toaster">
    {#each queue.items as item (item.id)}
      {@const Icon = icons[item.tone]}
      <li
        class="tl-toast"
        onpointerenter={() => queue.pause(item.id)}
        onpointerleave={() => queue.resume(item.id)}
        onfocusin={() => queue.pause(item.id)}
        onfocusout={() => queue.resume(item.id)}
      >
        <Icon class={['tl-icon', `tl-toast__icon--${item.tone}`]} aria-hidden="true" />
        <span class="tl-toast__text">{item.text}</span>
        {#if item.action}
          {@const action = item.action}
          <button
            type="button"
            class="tl-btn tl-btn--ghost"
            onclick={() => {
              action.run();
              queue.dismiss(item.id);
            }}>{action.label}</button
          >
        {/if}
        <button
          type="button"
          class="tl-btn tl-btn--ghost tl-btn--icon"
          aria-label={uiText(locale(), 'ui.closeMessage')}
          onclick={() => queue.dismiss(item.id)}
        >
          <X class="tl-icon" aria-hidden="true" />
        </button>
      </li>
    {/each}
  </ol>
  </section>
{/if}
