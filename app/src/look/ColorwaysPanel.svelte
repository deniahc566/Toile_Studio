<!--
The colorways of the project in the inspector (v2 ticket 11): named sets of a fabric and a print
for each piece ("Navy", "Sand"). The Colorway field switches the active one (the pieces get its
fabrics and prints); Add colorway keeps the look in a copy and makes it active (the first time,
the current look also becomes the first colorway); the name field renames the active one; Delete
colorway deletes it (its neighbor becomes active). A change of a piece's fabric or print changes
the active colorway. Each is a command and one undo step; the project file keeps them.

It shows when the project has pieces, with or without a selection. The colorways are on the
project until the design of v2 ticket 01 exists; then they move to the design (the commands do not
change), and v2 ticket 03 can move this section into its library.
-->
<script lang="ts">
  import Palette from '@lucide/svelte/icons/palette';
  import Trash from '@lucide/svelte/icons/trash-2';
  import { Button, InspectorSection, Prop, Select, TextField } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import { t } from '../i18n/i18n.svelte.js';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();

  const project = $derived(engine.snapshot?.project ?? null);
  const colorways = $derived(project?.colorways ?? []);
  const active = $derived(colorways.find((colorway) => colorway.active) ?? null);
  const items = $derived(colorways.map((colorway) => ({ value: String(colorway.id), label: colorway.name })));

  /** Renames the active colorway (read at the call: the newest snapshot). */
  function rename(name: string) {
    if (active && name !== active.name) engine.dispatch({ type: 'renameColorway', colorway: active.id, name });
  }
</script>

{#if editor.canEdit && project && project.pieceCount > 0}
  <InspectorSection title={t('colorway.title')}>
    {#if active}
      <Prop label={t('colorway.colorway')}>
        <Select {items} value={String(active.id)} onchange={(value) => engine.dispatch({ type: 'setColorway', colorway: Number(value) })} />
      </Prop>
      {#key active.id}
        <Prop label={t('project.name')}>
          <TextField
            value={active.name}
            onkeydown={(event) => event.key === 'Enter' && rename(event.currentTarget.value)}
            onblur={(event) => rename(event.currentTarget.value)}
          />
        </Prop>
      {/key}
    {:else}
      <p class="note">{t('colorway.none')}</p>
    {/if}
    <div class="tl-section__actions actions">
      <Button icon={Palette} onclick={() => engine.dispatch({ type: 'addColorway', name: t('colorway.defaultName') })}>{t('colorway.add')}</Button>
      {#if active}
        <Button icon={Trash} variant="quiet-danger" onclick={() => engine.dispatch({ type: 'deleteColorway', colorway: active.id })}>
          {t('undo.deleteColorway')}
        </Button>
      {/if}
    </div>
    {#if active}
      <p class="note">{t('colorway.note')}</p>
    {/if}
  </InspectorSection>
{/if}

<style>
  .note {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
  .actions {
    padding-top: var(--space-1);
  }
</style>
