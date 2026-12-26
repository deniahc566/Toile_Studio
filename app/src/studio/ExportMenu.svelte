<!--
Export, at the top right of the design editor (v2, ticket 03): one button for all the outputs of a
design. It lists the formats that exist now, each with its file type: the project file (.toile) and
the 3D model (.glb, with or without the avatar; it needs a piece on the avatar), the pattern PDF
(ticket 09: its dialog asks for the paper and the sizes), the pattern DXF for other pattern software
(v2 ticket 31: its dialog and writer load when the item asks for it), and the mockup images and the 360° video
(ticket 10; they need a piece on the avatar; their code loads when the item asks for it), and the
line sheet of the collection (v2 ticket 12; a project with designs: Studio.svelte loads its dialog), and
the tech pack of the design on screen (v2 ticket 13; a project with designs: its dialog and the PDF code
load when the item asks for it). On iPad a file goes to the share sheet, else to a download.
-->
<script lang="ts">
  import Box from '@lucide/svelte/icons/box';
  import ClipboardList from '@lucide/svelte/icons/clipboard-list';
  import DraftingCompass from '@lucide/svelte/icons/drafting-compass';
  import FileDown from '@lucide/svelte/icons/file-down';
  import FileText from '@lucide/svelte/icons/file-text';
  import Images from '@lucide/svelte/icons/images';
  import LayoutGrid from '@lucide/svelte/icons/layout-grid';
  import Share from '@lucide/svelte/icons/share';
  import Video from '@lucide/svelte/icons/video';
  import { Menu, MenuItem, toast } from '@toile/ui';
  import type { EngineStore } from '../engine.svelte.js';
  import { exportGltf } from '../export.js';
  import { errorText, t } from '../i18n/i18n.svelte.js';
  import type MockupDialog from '../mockup/MockupDialog.svelte';
  import type { ProjectSession } from '../projects.svelte.js';
  import type { Simulation } from '../viewport/simulation.svelte.js';
  import type { ViewportView } from '../viewport/viewport-view.svelte.js';
  import type DxfExportDialog from './DxfExportDialog.svelte';
  import PatternExportDialog from './PatternExportDialog.svelte';
  import type TechPackDialog from './TechPackDialog.svelte';

  interface Props {
    engine: EngineStore;
    projects: Pick<ProjectSession, 'exportProject'>;
    /** The name of the design's project (the files' name). */
    name: string | null;
    /** The 3D view, which makes the 3D model, the images and the video; and whether a piece is on the avatar to export. */
    viewport: Pick<ViewportView, 'exportGlb' | 'status' | 'wasm' | 'imagesReady' | 'personSettled'>;
    /** The cloth: the images wait until it is at rest (ticket 10). */
    simulation: Simulation;
    canExportModel: boolean;
    /** Opens the line sheet's dialog; null: the project has no designs. */
    onlinesheet?: (() => void) | null;
    disabled?: boolean;
  }
  let { engine, projects, name, viewport, simulation, canExportModel, onlinesheet = null, disabled = false }: Props = $props();

  let patternOpen = $state(false);

  /** The DXF's dialog (and its writer), once the item asked for it. */
  let DxfSheet = $state.raw<typeof DxfExportDialog | null>(null);
  let dxfOpen = $state(false);

  async function openDxf() {
    try {
      DxfSheet ??= (await import('./DxfExportDialog.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'dxfExport.failed'), { tone: 'danger' });
      return;
    }
    dxfOpen = true;
  }

  /** The mockup's dialog, once an item asked for it. */
  let Mockup = $state.raw<typeof MockupDialog | null>(null);
  let mockupKind = $state<'images' | 'video'>('images');
  let mockupOpen = $state(false);

  async function openMockup(kind: 'images' | 'video') {
    try {
      Mockup ??= (await import('../mockup/MockupDialog.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'mockup.failed'), { tone: 'danger' });
      return;
    }
    mockupKind = kind;
    mockupOpen = true;
  }

  /** The tech pack's dialog, once the item asked for it. */
  let TechPackSheet = $state.raw<typeof TechPackDialog | null>(null);
  let techPackOpen = $state(false);
  /** Not while the inner garment of an outfit is on screen on its own (v2 ticket 34). */
  const exportable = $derived(canExportModel && !simulation.under);
  const hasDesigns = $derived((engine.snapshot?.project?.designs.length ?? 0) > 0);

  async function openTechPack() {
    try {
      TechPackSheet ??= (await import('./TechPackDialog.svelte')).default;
    } catch (error) {
      console.error(error);
      toast(errorText(error, 'techPack.notMade'), { tone: 'danger' });
      return;
    }
    techPackOpen = true;
  }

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
  <MenuItem label={t('export.mockup')} icon={Images} disabled={!exportable} onSelect={() => openMockup('images')} />
  <MenuItem label={t('export.video')} icon={Video} disabled={!exportable} onSelect={() => openMockup('video')} />
  {#if onlinesheet}
    <MenuItem label={t('export.lineSheet')} icon={LayoutGrid} onSelect={onlinesheet} />
  {/if}
  <MenuItem label={t('export.pattern')} icon={FileText} onSelect={() => (patternOpen = true)} />
  <MenuItem label={t('export.dxf')} icon={DraftingCompass} onSelect={openDxf} />
  {#if hasDesigns}
    <MenuItem label={t('export.techPack')} icon={ClipboardList} onSelect={openTechPack} />
  {/if}
  <MenuItem label={t('export.project')} icon={FileDown} onSelect={() => projects.exportProject()} />
  <MenuItem label={t('export.model')} icon={Box} disabled={!exportable} onSelect={() => exportModel(false)} />
  <MenuItem label={t('export.modelAvatar')} icon={Box} disabled={!exportable} onSelect={() => exportModel(true)} />
</Menu>

<PatternExportDialog bind:open={patternOpen} {engine} />
{#if DxfSheet}
  <DxfSheet bind:open={dxfOpen} {engine} />
{/if}
{#if TechPackSheet}
  <TechPackSheet bind:open={techPackOpen} {engine} />
{/if}
{#if Mockup && name !== null}
  <Mockup bind:open={mockupOpen} kind={mockupKind} {engine} {viewport} {simulation} {name} />
{/if}

<style>
  .export {
    flex: none;
  }
</style>
