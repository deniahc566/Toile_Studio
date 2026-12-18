<!--
The mesh of the selected pieces in the inspector (ticket 11): the mesh edge length (a command,
saved in the file, one undo step for all the selected pieces) and, while Show mesh is on, the
mesh counts or why the piece cannot be meshed.
-->
<script lang="ts">
  import { InspectorSection, NumberField, Prop, formatCount } from '@toile/ui';
  import type { Editor } from './editor.svelte.js';
  import type { EngineStore } from './engine.svelte.js';
  import type { MeshStore } from './mesh/meshes.svelte.js';
  import { engineText, t } from './i18n/i18n.svelte.js';

  /** The engine's range of the mesh edge length, mm (toile_engine::MIN_MESH_EDGE_LENGTH and MAX_). */
  const MIN_EDGE = 5;
  const MAX_EDGE = 100;

  let { editor, engine, meshes }: { editor: Editor; engine: EngineStore; meshes: MeshStore } = $props();

  const pieces = $derived(editor.selectedPieces);
  const first = $derived(pieces[0] ?? null);
  const counts = $derived(meshes.status ? meshes.counts(editor.selected) : null);
  const errors = $derived(
    (meshes.show ? pieces : []).flatMap((piece) => {
      const error = meshes.piece(piece.id)?.error;
      return error ? [{ id: piece.id, name: piece.name, error }] : [];
    }),
  );

  function setEdgeLength(length: number) {
    const ids = pieces.map((piece) => piece.id);
    if (ids.length > 0) engine.dispatch({ type: 'setMeshEdgeLength', pieces: ids, length });
  }
</script>

{#if editor.canEdit && first}
  <InspectorSection title={t('mesh.title')}>
    <Prop label={t('mesh.edgeLength')}>
      <NumberField
        aria-label={t('mesh.edgeLengthLabel')}
        unit="mm"
        min={MIN_EDGE}
        max={MAX_EDGE}
        step={1}
        precision={1}
        bind:value={() => first.meshEdgeLength, setEdgeLength}
      />
    </Prop>
    {#if meshes.show && counts}
      <Prop label={t('mesh.vertices')}><span class="value tl-mono" data-testid="mesh-vertices">{formatCount(counts.vertices)}</span></Prop>
      <Prop label={t('mesh.triangles')}><span class="value tl-mono" data-testid="mesh-triangles">{formatCount(counts.triangles)}</span></Prop>
    {/if}
    {#each errors as piece (piece.id)}
      <p class="error" role="status">
        {#if pieces.length > 1}<b>{piece.name}:</b>{/if}
        {engineText({ key: piece.error })}
      </p>
    {/each}
  </InspectorSection>
{/if}

<style>
  .value {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .error {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--status-danger);
  }
  .error b {
    font-weight: 600;
  }
</style>
