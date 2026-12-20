<!--
Export, at the top right of the design editor (v2, ticket 03): one button for all the outputs of a
design. It lists the formats that exist now, each with its file type: the project file (.toile) and
the 3D model (.glb, with or without the avatar; it needs a piece on the avatar) and the pattern PDF (ticket 09: its dialog asks for the paper and the sizes). The mockup
images (ticket 10) and the tech pack (ticket 13) are added here when they exist; until then they are
not shown. On iPad a file goes to the share sheet, else to a download.
-->
<script lang="ts">
  import Box from '@lucide/svelte/icons/box';
  import FileDown from '@lucide/svelte/icons/file-down';
  import FileText from '@lucide/svelte/icons/file-text';
  import Share from '@lucide/svelte/icons/share';
  import { Menu, MenuItem, toast } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { exportGltf } from '../export.js';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import type { ProjectSession } from '../projects.svelte.js';
  import type { ViewportView } from '../viewport/viewport-view.svelte.js';
  import PatternExportDialog from './PatternExportDialog.svelte';

  interface Props {
    engine: EngineStore;
    projects: Pick<ProjectSession, 'exportProject'>;
    /** The name of the design's project (the files' name). */
    name: string | null;
    /** The 3D view, which makes the 3D model; and whether a piece is on the avatar to export. */
    viewport: Pick<ViewportView, 'exportGlb'>;
    canExportModel: boolean;
    disabled?: boolean;
  }
  let { engine, projects, name, viewport, canExportModel, disabled = false }: Props = $props();

  let patternOpen = $state(false);

  function exportModel(avatar: boolean) {
    if (name === null) return;
    void exportGltf(viewport, name, avatar, (error) => toast(errorText(error, 'file.exportGltfFailed'), { tone: 'danger' }));
  }
</script>

<Menu label={t('export.button')} align="end">
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--primary export" disabled={disabled || name === null}>
      <Share class="tl-icon" aria-hidden="true" />
      {t('export.button')}
    </button>
  {/snippet}
  <MenuItem label={t('export.pattern')} icon={FileText} onSelect={() => (patternOpen = true)} />
  <MenuItem label={t('export.project')} icon={FileDown} onSelect={() => projects.exportProject()} />
  <MenuItem label={t('export.model')} icon={Box} disabled={!canExportModel} onSelect={() => exportModel(false)} />
  <MenuItem label={t('export.modelAvatar')} icon={Box} disabled={!canExportModel} onSelect={() => exportModel(true)} />
</Menu>

<PatternExportDialog bind:open={patternOpen} {engine} />

<style>
  .export {
    flex: none;
  }
</style>
