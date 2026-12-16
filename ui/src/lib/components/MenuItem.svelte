<!--
@component
A command in a Menu or a ContextMenu. Verb + noun, sentence case. `danger` for commands that delete.
-->
<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import type { IconComponent } from '../types.js';

  interface Props {
    label: string;
    icon?: IconComponent;
    /** Shown at the right: "⌘D". The app binds the key; this is a hint. */
    shortcut?: string;
    danger?: boolean;
    disabled?: boolean;
    onSelect?: (event: Event) => void;
  }
  let { label, icon: Icon, shortcut, danger = false, disabled = false, onSelect }: Props = $props();
</script>

<DropdownMenu.Item
  class={['tl-menu__item', danger && 'tl-menu__item--danger']}
  textValue={label}
  {disabled}
  {onSelect}
>
  <span class="tl-menu__check">{#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}</span>
  <span class="tl-menu__text">{label}</span>
  {#if shortcut}<kbd class="tl-kbd">{shortcut}</kbd>{/if}
</DropdownMenu.Item>
