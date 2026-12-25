<!--
The File menu: New project, New from template (a design from a garment template, v2 ticket 01), Open project (the dialog of the projects on this device), Open file
(a .toile file from the file picker), Open sample (a copy of the sample bodice, ticket 16), Export
project, Export pattern (PDF, v2 ticket 09: a dialog) and Export glTF (.glb) of the draped garment, with or without the avatar (ticket 20); the files
go to the share sheet on iPad, else to a download.
App.svelte has the keys (Mod+N, Mod+O); `dialogOpen` is bindable for Mod+O.
-->
<script lang="ts">
  import Box from '@lucide/svelte/icons/box';
  import FilePlus from '@lucide/svelte/icons/file-plus';
  import DraftingCompass from '@lucide/svelte/icons/drafting-compass';
  import FileText from '@lucide/svelte/icons/file-text';
  import FileUp from '@lucide/svelte/icons/file-up';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import Share from '@lucide/svelte/icons/share';
  import Shirt from '@lucide/svelte/icons/shirt';
  import { Menu, MenuItem, MenuSeparator, MenuSub, toast } from '@toile/ui';
  import { newTemplateProject, templateName } from './design/design.js';
  import { designTemplates, type DesignTemplate } from './generated/toile_web.js';
  import OpenProjectDialog from './OpenProjectDialog.svelte';
  import type { EngineStore } from './engine.svelte.js';
  import { exportFile, exportGltf as exportGltfFile } from './export.js';
  import type { ProjectSession } from './projects.svelte.js';
  import { modShortcutLabel } from './shortcuts.js';
  import { errorText, t } from './i18n/i18n.svelte.js';
  import type DxfExportDialog from './studio/DxfExportDialog.svelte';
  import PatternExportDialog from './studio/PatternExportDialog.svelte';
  import type { ViewportView } from './viewport/viewport-view.svelte.js';

  interface Props {
    engine: EngineStore;
    projects: ProjectSession;
    onNewProject: () => void;
    /** The 3D view, which makes the glTF file; and whether a piece is on the avatar to export. */
    viewport?: Pick<ViewportView, 'exportGlb'>;
    canExportGltf?: boolean;
    dialogOpen?: boolean;
  }
  let { engine, projects, onNewProject, viewport, canExportGltf = false, dialogOpen = $bindable(false) }: Props = $props();

  const ready = $derived(engine.status === 'ready');
  const project = $derived(engine.snapshot?.project ?? null);

  let input: HTMLInputElement | undefined = $state();
  let patternOpen = $state(false);

  /** Opens the file picker. Call it from a click or a key (the browser needs that). */
  function openFile() {
    input?.click();
  }

  async function onFileChange() {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    dialogOpen = false;
    await projects.openFile(file);
  }

  /** The built-in templates (File › New from template, v2 ticket 01), read once the engine is ready. */
  const templates = $derived(ready ? designTemplates() : []);

  function newFromTemplate(template: DesignTemplate) {
    newTemplateProject(projects, template.id);
  }

  function exportProject() {
    const bytes = engine.save();
    if (bytes && project) void exportFile(bytes, project.name);
  }

  /** The DXF's dialog (and its writer), once the item asked for it. */
  let DxfSheet = $state.raw<typeof DxfExportDialog | null>(null);
  let dxfOpen = $state(false);

  async function openDxf() {
    try {
      DxfSheet ??= (await import('./studio/DxfExportDialog.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'dxfExport.failed'), { tone: 'danger' });
      return;
    }
    dxfOpen = true;
  }

  async function exportGltf(avatar: boolean) {
    if (!viewport || !project) return;
    await exportGltfFile(viewport, project.name, avatar, (error) => toast(errorText(error, 'file.exportGltfFailed'), { tone: 'danger' }));
  }
</script>

<Menu label={t('menu.file')}>
  {#snippet trigger(props)}
    <button {...props} type="button" class="tl-btn tl-btn--ghost">{t('menu.file')}</button>
  {/snippet}
  <MenuItem label={t('file.newProject')} icon={FilePlus} shortcut={modShortcutLabel('N')} disabled={!ready} onSelect={onNewProject} />
  <MenuSub label={t('file.newFromTemplate')} icon={Shirt} disabled={!ready || templates.length === 0}>
    {#each templates as template (template.id)}
      <MenuItem label={templateName(template.id)} onSelect={() => newFromTemplate(template)} />
    {/each}
  </MenuSub>
  <MenuItem
    label={t('file.openProject')}
    icon={FolderOpen}
    shortcut={modShortcutLabel('O')}
    disabled={!ready || !projects.available}
    onSelect={() => (dialogOpen = true)}
  />
  <MenuItem label={t('file.openFile')} icon={FileUp} disabled={!ready} onSelect={openFile} />
  <MenuItem label={t('file.openSample')} icon={Shirt} disabled={!ready} onSelect={() => projects.openSample('bodice')} />
  <MenuSeparator />
  <MenuItem label={t('file.exportProject')} icon={Share} disabled={!ready || !project} onSelect={exportProject} />
  <MenuItem label={t('file.exportPattern')} icon={FileText} disabled={!ready || !project} onSelect={() => (patternOpen = true)} />
  <MenuItem label={t('file.exportDxf')} icon={DraftingCompass} disabled={!ready || !project} onSelect={openDxf} />
  <MenuItem label={t('file.exportGltf')} icon={Box} disabled={!ready || !canExportGltf} onSelect={() => void exportGltf(false)} />
  <MenuItem label={t('file.exportGltfAvatar')} icon={Box} disabled={!ready || !canExportGltf} onSelect={() => void exportGltf(true)} />
</Menu>

<!-- The file picker (the Files app and iCloud Drive on iPad). -->
<input bind:this={input} type="file" accept=".toile" hidden onchange={onFileChange} data-testid="open-file-input" />

<OpenProjectDialog bind:open={dialogOpen} {projects} onOpenFile={openFile} />
<PatternExportDialog bind:open={patternOpen} {engine} />
{#if DxfSheet}
  <DxfSheet bind:open={dxfOpen} {engine} />
{/if}
