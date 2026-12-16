<!--
@component
A window over the app for a task that needs a few fields: "Export pattern", "Add avatar". The title
says the task. Put the commands in `footer`, the main one last. For a question before a command that
deletes, use ConfirmDialog.
-->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Dialog } from 'bits-ui';
  import type { TriggerProps } from '../types.js';

  interface Props {
    open?: boolean;
    title: string;
    /** One STE sentence under the title. */
    description?: string;
    trigger?: Snippet<[TriggerProps]>;
    children?: Snippet;
    footer?: Snippet;
    /** A class for the window, for a size of its own: a wider dialog with a guide. */
    class?: string;
  }
  let { open = $bindable(false), title, description, trigger, children, footer, class: cls }: Props = $props();
</script>

<Dialog.Root bind:open>
  {#if trigger}
    <Dialog.Trigger>
      {#snippet child({ props })}{@render trigger(props)}{/snippet}
    </Dialog.Trigger>
  {/if}
  <Dialog.Portal>
    <Dialog.Overlay class="tl-scrim tl-scrim--fixed" />
    <Dialog.Content class={['tl-dialog', 'tl-dialog--fixed', cls]}>
      <Dialog.Title class="tl-dialog__head" level={2}>{title}</Dialog.Title>
      {#if description}<Dialog.Description class="tl-dialog__body">{description}</Dialog.Description>{/if}
      {#if children}<div class="tl-dialog__body">{@render children()}</div>{/if}
      {#if footer}<div class="tl-dialog__foot">{@render footer()}</div>{/if}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
