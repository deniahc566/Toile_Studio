<!--
The question before the first change of a design's pieces or seams (v2 ticket 15): the design
leaves its template. The gate (detach.svelte.ts) holds the change; this dialog only answers it.
The focus goes to the dialog, not to a button: the Enter of the field that asked does not answer
yes (ConfirmDialog; Escape is Cancel).
-->
<script lang="ts">
  import { ConfirmDialog } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { t } from '../i18n/i18n.svelte.js';

  let { engine }: { engine: EngineStore } = $props();
</script>

<ConfirmDialog
  bind:open={() => engine.detach.question !== null, (open) => !open && engine.detach.cancel()}
  title={t('detach.title')}
  description={t('detach.description')}
  confirmLabel={t('detach.confirm')}
  tone="primary"
  onconfirm={() => engine.detach.confirm()}
/>
