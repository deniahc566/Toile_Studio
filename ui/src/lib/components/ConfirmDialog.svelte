<!--
@component
A question before a command that cannot be undone, or that deletes work. The title says what happens
("Delete the piece"), the description says the result, and the confirm label repeats the command
("Delete piece"). Never "OK" or "Yes".
-->
<script lang="ts">
  import { AlertDialog } from 'bits-ui';
  import { getLocale } from '../context.js';
  import { uiText } from '../i18n.js';

  interface Props {
    open?: boolean;
    title: string;
    description: string;
    confirmLabel: string;
    cancelLabel?: string;
    tone?: 'primary' | 'danger';
    onconfirm?: () => void;
    oncancel?: () => void;
  }
  let {
    open = $bindable(false),
    title,
    description,
    confirmLabel,
    cancelLabel,
    tone = 'danger',
    onconfirm,
    oncancel,
  }: Props = $props();
  const locale = getLocale();
</script>

<AlertDialog.Root bind:open>
  <AlertDialog.Portal>
    <AlertDialog.Overlay class="tl-scrim tl-scrim--fixed" />
    <AlertDialog.Content class="tl-dialog tl-dialog--fixed">
      <AlertDialog.Title class="tl-dialog__head" level={2}>{title}</AlertDialog.Title>
      <AlertDialog.Description class="tl-dialog__body">{description}</AlertDialog.Description>
      <div class="tl-dialog__foot">
        <AlertDialog.Cancel class="tl-btn" onclick={() => oncancel?.()}>{cancelLabel ?? uiText(locale(), 'ui.cancel')}</AlertDialog.Cancel>
        <AlertDialog.Action
          class={['tl-btn', tone === 'danger' ? 'tl-btn--danger' : 'tl-btn--primary']}
          onclick={() => {
            onconfirm?.();
            open = false;
          }}
        >
          {confirmLabel}
        </AlertDialog.Action>
      </div>
    </AlertDialog.Content>
  </AlertDialog.Portal>
</AlertDialog.Root>
