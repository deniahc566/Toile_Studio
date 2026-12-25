<!--
The library of the design editor (v2, ticket 03), at the left: a labelled bar (Templates, Details,
Fabrics, Prints, Avatar, Uploads; @toile/ui ToolRail with labels="always" and toggle) and the panel
of the chosen tab beside it. A tap on the open tab, or Close, closes the panel, so the 3D view gets
the room. Each tab is its own component in library/: ticket 05 fills Details, ticket 11 fills
Fabrics, Prints and Uploads. The panel pushes the views aside; in a narrow window it is a sheet over
them.
-->
<script module lang="ts">
  export type LibraryTab = 'templates' | 'details' | 'fabrics' | 'prints' | 'avatar' | 'uploads';
</script>

<script lang="ts">
  import ImageUp from '@lucide/svelte/icons/image-up';
  import LayoutTemplate from '@lucide/svelte/icons/layout-template';
  import Person from '@lucide/svelte/icons/person';
  import Shirt from '@lucide/svelte/icons/shirt';
  import Stamp from '@lucide/svelte/icons/stamp';
  import SwatchBook from '@lucide/svelte/icons/swatch-book';
  import X from '@lucide/svelte/icons/x';
  import { IconButton, ToolRail, type Tool } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import type { Mannequin } from '../generated/toile_web.js';
  import type { ViewSettings } from '../viewport/view-settings.svelte.js';
  import type { PersonStatus } from '../viewport/viewport-view.svelte.js';
  import type { TemplateCard } from '../home/templates.js';
  import { t, type MessageKey } from '../i18n/i18n.svelte.js';
  import AvatarTab from './library/AvatarTab.svelte';
  import type { DetailDrag } from './detail-drag.svelte.js';
  import DetailsTab from './library/DetailsTab.svelte';
  import FabricsTab from './library/FabricsTab.svelte';
  import PrintsTab from './library/PrintsTab.svelte';
  import TemplatesTab from './library/TemplatesTab.svelte';
  import UploadsTab from './library/UploadsTab.svelte';

  interface Props {
    /** The open tab, or '' (the panel is closed). */
    tab?: LibraryTab | '';
    engine: EngineStore;
    /** The selection (the Prints tab: the print and logos of the selected parts; v2 ticket 11). */
    editor: Editor;
    /** A template card was chosen (Templates tab). */
    onTemplate: (card: TemplateCard) => void;
    /** The drag of a detail onto the 3D garment (v2 ticket 08). */
    detailDrag?: DetailDrag;
    /** The body of the avatar that the 3D view shows and what it measures (the Model tab; v2 ticket 02). */
    shownBody?: Mannequin | null;
    measuredBody?: Mannequin | null;
    /** The view settings (the Model tab: a person or the mannequin; v2 ticket 22) and whether the person shows. */
    settings: ViewSettings;
    person?: PersonStatus;
  }
  let { tab = $bindable(''), engine, editor, onTemplate, detailDrag, shownBody = null, measuredBody = null, settings, person = 'off' }: Props = $props();
  const uid = $props.id();

  const TABS: { id: LibraryTab; label: MessageKey; icon: Tool['icon'] }[] = [
    { id: 'templates', label: 'library.templates', icon: LayoutTemplate },
    { id: 'details', label: 'library.details', icon: Shirt },
    { id: 'fabrics', label: 'library.fabrics', icon: SwatchBook },
    { id: 'prints', label: 'library.prints', icon: Stamp },
    { id: 'avatar', label: 'mannequin.title', icon: Person },
    { id: 'uploads', label: 'library.uploads', icon: ImageUp },
  ];
  const tools: Tool[] = $derived(TABS.map((item) => ({ id: item.id, label: t(item.label), icon: item.icon })));
  const title = $derived(tools.find((item) => item.id === tab)?.label ?? '');
</script>

<div class="library" data-open={tab ? '' : undefined}>
  <ToolRail
    class="library-rail"
    {tools}
    labels="always"
    toggle
    shortcuts={false}
    label={t('library.label')}
    bind:value={() => tab, (id) => (tab = id as LibraryTab | '')}
  />
  {#if tab}
    <section class="panel" id="{uid}-panel" aria-labelledby="{uid}-title" data-tab={tab}>
      <header class="panel-head">
        <h2 class="panel-title" id="{uid}-title">{title}</h2>
        <IconButton icon={X} label={t('library.close')} onclick={() => (tab = '')} />
      </header>
      <div class="panel-body">
        {#if tab === 'templates'}
          <TemplatesTab disabled={engine.status !== 'ready'} onpick={onTemplate} />
        {:else if tab === 'details'}
          <DetailsTab {engine} drag={detailDrag} />
        {:else if tab === 'fabrics'}
          <FabricsTab {editor} {engine} />
        {:else if tab === 'prints'}
          <PrintsTab {editor} {engine} />
        {:else if tab === 'avatar'}
          <AvatarTab {engine} shown={shownBody} measured={measuredBody} {settings} {person} />
        {:else}
          <UploadsTab {engine} />
        {/if}
      </div>
    </section>
  {/if}
</div>

<style>
  .library {
    position: relative;
    display: flex;
    min-height: 0;
  }
  .library :global(.library-rail) {
    flex: none;
    overflow-y: auto;
    scrollbar-width: none;
  }
  .panel {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    width: 320px;
    min-height: 0;
    background: var(--surface-panel);
    border-right: 1px solid var(--line);
  }
  .panel-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: calc(var(--tl-h) + var(--space-2));
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-4);
    border-bottom: 1px solid var(--line);
  }
  .panel-title {
    flex: 1;
    margin: 0;
    font-size: var(--tl-font);
    line-height: var(--tl-lh);
    font-weight: 600;
  }
  .panel-body {
    min-height: 0;
    padding: var(--space-4);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  /* A narrow window: the panel is a sheet over the views, so they keep their width. */
  @media (max-width: 759px) {
    .panel {
      position: absolute;
      top: 0;
      bottom: 0;
      left: 100%;
      z-index: 5;
      width: min(320px, calc(100vw - 120px));
      box-shadow: var(--shadow-pop);
    }
  }
</style>
