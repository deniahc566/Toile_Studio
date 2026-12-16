<!--
@component
An on/off setting that applies at once: "Show seam allowance". The label says what is on.
-->
<script lang="ts">
  import { Switch } from 'bits-ui';

  interface Props {
    checked?: boolean;
    label: string;
    disabled?: boolean;
    id?: string;
    onchange?: (checked: boolean) => void;
    class?: string;
  }
  let { checked = $bindable(false), label, disabled = false, id, onchange, class: cls }: Props = $props();
  const uid = $props.id();
  const switchId = $derived(id ?? `${uid}-switch`);
</script>

<div class={['tl-switch-row', cls]}>
  <Switch.Root
    id={switchId}
    bind:checked={() => checked, (v) => { checked = v; onchange?.(v); }}
    {disabled}
    class="tl-switch"
  />
  <label for={switchId}>{label}</label>
</div>
