<!--
The home screen (v2, ticket 03): what the app opens on. A header with the brand, Open file and
Settings; "Start a design" with the template cards (a card makes a new design in a new project);
"Recent projects" from the project store (the last saved first; a tap opens the project in the
design editor), and All projects (the Open project dialog: rename, delete, open a file).
It is a brand surface: the display serif for the brand and the section titles, the cards on plain
paper.
-->
<script lang="ts">
  import FileUp from '@lucide/svelte/icons/file-up';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import RotateCw from '@lucide/svelte/icons/rotate-cw';
  import Shirt from '@lucide/svelte/icons/shirt';
  import { Button } from '@toile/ui';
  import OpenProjectDialog from '../OpenProjectDialog.svelte';
  import SettingsMenu from '../SettingsMenu.svelte';
  import type { EngineStore } from '../engine.svelte.js';
  import { locale, t } from '../i18n/i18n.svelte.js';
  import type { ProjectInfo, ProjectSession } from '../projects.svelte.js';
  import type { ViewSettings } from '../viewport/view-settings.svelte.js';
  import TemplateCards from './TemplateCards.svelte';
  import type { TemplateCard } from './templates.js';

  interface Props {
    engine: EngineStore;
    projects: ProjectSession;
    settings: ViewSettings;
    /** A template card was chosen. */
    onTemplate: (card: TemplateCard) => void;
    /** A stored project is open now (a recent project, the Open project dialog, a file): show it. */
    onOpened: () => void;
    inert?: boolean;
  }
  let { engine, projects, settings, onTemplate, onOpened, inert = false }: Props = $props();

  /** How many recent projects the home screen shows; All projects shows the others. */
  const RECENT = 8;

  const ready = $derived(engine.status === 'ready');
  const recent = $derived(projects.projects.slice(0, RECENT));
  const time = $derived(new Intl.DateTimeFormat(locale(), { dateStyle: 'medium', timeStyle: 'short' }));

  let dialogOpen = $state(false);
  let input: HTMLInputElement | undefined = $state();

  async function openRecent(info: ProjectInfo) {
    if (await projects.open(info.id)) onOpened();
  }

  /** Opens the file picker. Call it from a click (the browser needs that). */
  function openFile() {
    input?.click();
  }

  async function onFileChange() {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    dialogOpen = false;
    if (await projects.openFile(file)) onOpened();
  }
</script>

<div class="home" {inert} data-testid="home">
  <header class="top">
    <h1 class="brand">Toile</h1>
    <span class="grow"></span>
    <Button variant="ghost" icon={FileUp} disabled={!ready} onclick={openFile}>{t('file.openFile')}</Button>
    <SettingsMenu {settings} persistence={projects.persistence} onExport={engine.snapshot?.project ? () => projects.exportProject() : null} />
  </header>

  <main class="content">
    {#if engine.status === 'failed'}
      <div class="section notice" role="alert">
        <p>{t('engine.stopped')}</p>
        <Button icon={RotateCw} onclick={() => location.reload()}>{t('app.reload')}</Button>
      </div>
    {/if}
    <section class="section" aria-labelledby="home-start">
      <h2 class="title" id="home-start">{t('home.start')}</h2>
      <TemplateCards label={t('library.templates')} disabled={!ready} onpick={onTemplate} />
    </section>

    {#if projects.available}
      <section class="section" aria-labelledby="home-recent">
        <div class="section-head">
          <h2 class="title" id="home-recent">{t('home.recent')}</h2>
          {#if projects.projects.length > 0}
            <Button variant="ghost" icon={FolderOpen} disabled={!ready} onclick={() => (dialogOpen = true)}>{t('home.allProjects')}</Button>
          {/if}
        </div>
        {#if recent.length > 0}
          <ul class="recent" aria-labelledby="home-recent">
            {#each recent as info (info.id)}
              <li>
                <button type="button" class="project tl-focusable" disabled={!ready} onclick={() => openRecent(info)} data-testid="recent-project">
                  <span class="project-icon" aria-hidden="true"><Shirt class="tl-icon" /></span>
                  <span class="project-text">
                    <span class="project-name">{info.name}</span>
                    <span class="project-time">{time.format(info.modified)}</span>
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="empty">{t('home.recentEmpty')}</p>
        {/if}
      </section>
    {/if}
  </main>
</div>

<!-- The file picker (the Files app and iCloud Drive on iPad). -->
<input bind:this={input} type="file" accept=".toile" hidden onchange={onFileChange} data-testid="open-file-input" />

<OpenProjectDialog bind:open={dialogOpen} {projects} onOpenFile={openFile} {onOpened} />

<style>
  .home {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    box-sizing: border-box;
    height: 100vh;
    height: 100dvh;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    background: var(--surface-panel);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--tl-gap-target);
    min-width: 0;
    min-height: calc(var(--tl-h) + var(--space-4));
    padding: 0 var(--space-3) 0 var(--space-6);
    border-bottom: 1px solid var(--line);
  }
  .brand {
    margin: 0;
    font-family: var(--font-serif);
    font-optical-sizing: auto;
    font-size: 28px;
    line-height: 32px;
    font-weight: 400;
    letter-spacing: -0.5px;
  }
  .grow {
    flex: 1;
  }
  .content {
    display: grid;
    align-content: start;
    gap: var(--space-8);
    min-height: 0;
    padding: var(--space-8) var(--space-6) var(--space-12);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .section {
    display: grid;
    gap: var(--space-4);
    width: 100%;
    max-width: 1200px;
    margin-inline: auto;
  }
  .section-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .title {
    margin: 0;
    font-family: var(--font-serif);
    font-optical-sizing: auto;
    font-size: 24px;
    line-height: 30px;
    font-weight: 400;
  }
  .recent {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: var(--space-3);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .project {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    box-sizing: border-box;
    width: 100%;
    min-height: calc(var(--tl-h) + var(--space-6));
    padding: var(--space-2) var(--space-3);
    font: inherit;
    color: var(--ink);
    text-align: left;
    background: var(--surface-panel);
    border: 1px solid var(--line);
    border-radius: var(--radius-md);
    cursor: pointer;
    transition: border-color var(--duration-fast) var(--easing-standard);
  }
  .project:hover:not(:disabled) {
    border-color: var(--line-strong);
  }
  .project:active:not(:disabled) {
    background: var(--surface-control-hover);
  }
  .project:disabled {
    cursor: not-allowed;
  }
  .project-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 48px;
    height: 48px;
    color: var(--ink-muted);
    background: var(--surface-app);
    border-radius: var(--radius-sm);
  }
  .project-text {
    display: grid;
    min-width: 0;
  }
  .project-name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .project-time {
    font-size: var(--tl-label);
    color: var(--ink-muted);
  }
  .empty {
    margin: 0;
    color: var(--ink-muted);
  }
  .notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
    box-sizing: border-box;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--status-danger);
    border-radius: var(--radius-md);
  }
  .notice p {
    margin: 0;
  }
  @media (max-width: 599px) {
    .top {
      padding-left: var(--space-4);
    }
    .content {
      padding: var(--space-6) var(--space-4) var(--space-8);
    }
  }
</style>
