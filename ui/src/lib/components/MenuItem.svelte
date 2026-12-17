<!--
@component
A command in a Menu or a ContextMenu. Verb + noun, sentence case. `danger` for commands that delete.
With `checked`, a setting that is on or off ("Show mesh"): a check mark when it is on.
-->
<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import { DropdownMenu } from 'bits-ui';
  import type { IconComponent } from '../types.js';

  interface Props {
    label: string;
    icon?: IconComponent;
    /** Shown at the right: "⌘D". The app binds the key; this is a hint. */
    shortcut?: string;
    danger?: boolean;
    disabled?: boolean;
    /** On or off (a menuitemcheckbox): the check mark takes the place of the icon. `onSelect` changes it. */
    checked?: boolean;
    /** A small color chip before the label (a fabric color). Fabric data, not a token. */
    swatch?: string;
    onSelect?: (event: Event) => void;
  }
  let { label, icon: Icon, shortcut, danger = false, disabled = false, checked, swatch, onSelect }: Props = $props();
</script>

{#if checked === undefined}
  <DropdownMenu.Item
    class={['tl-menu__item', danger && 'tl-menu__item--danger']}
    textValue={label}
    {disabled}
    {onSelect}
  >
    <span class="tl-menu__check">{#if Icon}<Icon class="tl-icon" aria-hidden="true" />{/if}</span>
    {#if swatch}<span class="tl-menu__swatch" style:background-color={swatch} aria-hidden="true"></span>{/if}
    <span class="tl-menu__text">{label}</span>
    {#if shortcut}<kbd class="tl-kbd">{shortcut}</kbd>{/if}
  </DropdownMenu.Item>
{:else}
  <DropdownMenu.CheckboxItem class="tl-menu__item" textValue={label} {checked} {disabled} {onSelect}>
    <span class="tl-menu__check">{#if checked}<Check class="tl-icon" aria-hidden="true" />{/if}</span>
    {#if swatch}<span class="tl-menu__swatch" style:background-color={swatch} aria-hidden="true"></span>{/if}
    <span class="tl-menu__text">{label}</span>
    {#if shortcut}<kbd class="tl-kbd">{shortcut}</kbd>{/if}
  </DropdownMenu.CheckboxItem>
{/if}
