<!-- Gallery: every @toile/ui component in a Toile-like window. Run `npm run dev`. -->
<script lang="ts">
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import Redo2 from '@lucide/svelte/icons/redo-2';
  import Copy from '@lucide/svelte/icons/copy';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import FlipHorizontal2 from '@lucide/svelte/icons/flip-horizontal-2';
  import Eye from '@lucide/svelte/icons/eye';
  import Download from '@lucide/svelte/icons/download';
  import Grid3x3 from '@lucide/svelte/icons/grid-3x3';
  import {
    Badge,
    Button,
    ColorSwatch,
    ConfirmDialog,
    ContextMenu,
    Dialog,
    IconButton,
    Inspector,
    InspectorSection,
    MapLegend,
    Menu,
    MenuGroup,
    MenuItem,
    MenuSeparator,
    NumberField,
    Prop,
    SegmentedControl,
    Select,
    Slider,
    StatusBar,
    Tabs,
    TextField,
    Toggle,
    ToileProvider,
    ToolRail,
    TreeList,
    toast,
    type DensitySetting,
    type Theme,
    type Tool,
    type TreeNode,
    SelectIcon,
    DrawIcon,
    InternalLineIcon,
    DartIcon,
    PleatIcon,
    NotchIcon,
    SewIcon,
    FoldLineIcon,
    GrainlineIcon,
    SeamAllowanceIcon,
    MeasureIcon,
    PieceIcon,
  } from '../lib/index.js';

  let theme: Theme = $state('dark');
  let density: DensitySetting = $state('auto');

  const tools: (Tool | 'separator')[] = [
    { id: 'select', label: 'Select', icon: SelectIcon, shortcut: 'V' },
    { id: 'draw', label: 'Draw piece', icon: DrawIcon, shortcut: 'P' },
    { id: 'internal', label: 'Add internal line', icon: InternalLineIcon, shortcut: 'L' },
    'separator',
    { id: 'dart', label: 'Add dart', icon: DartIcon, shortcut: 'D' },
    { id: 'pleat', label: 'Add pleat', icon: PleatIcon },
    { id: 'notch', label: 'Add notch', icon: NotchIcon, shortcut: 'N' },
    { id: 'fold', label: 'Add fold line', icon: FoldLineIcon },
    'separator',
    { id: 'sew', label: 'Sew edges', icon: SewIcon, shortcut: 'S' },
    { id: 'grain', label: 'Set grainline', icon: GrainlineIcon, shortcut: 'G' },
    { id: 'allowance', label: 'Add seam allowance', icon: SeamAllowanceIcon },
    { id: 'measure', label: 'Measure', icon: MeasureIcon, shortcut: 'M' },
  ];
  let tool = $state('select');
  const toolLabel = $derived(tools.find((t): t is Tool => t !== 'separator' && t.id === tool)?.label ?? '');

  const pieces: TreeNode[] = [
    {
      id: 'front',
      label: 'Front bodice',
      icon: PieceIcon,
      children: [
        { id: 'front-l', label: 'Front left', icon: PieceIcon, meta: 'S1 S2' },
        { id: 'front-r', label: 'Front right', icon: PieceIcon, meta: 'S1 S3' },
      ],
    },
    { id: 'back', label: 'Back bodice', icon: PieceIcon, meta: 'S2 S3' },
    {
      id: 'sleeves',
      label: 'Sleeves',
      icon: PieceIcon,
      children: [
        { id: 'sleeve-l', label: 'Sleeve left', icon: PieceIcon, meta: 'S4' },
        { id: 'sleeve-r', label: 'Sleeve right', icon: PieceIcon, meta: 'S5' },
      ],
    },
    { id: 'collar', label: 'Collar band', icon: PieceIcon, meta: 'S6' },
  ];
  let selected = $state(['back']);
  let expanded = $state(['front']);

  const fabrics = [
    { value: 'cotton-poplin', label: 'Cotton poplin, 120 g/m²' },
    { value: 'cotton-jersey', label: 'Cotton jersey, 180 g/m²' },
    { value: 'denim', label: 'Denim, 12 oz' },
    { value: 'silk-crepe', label: 'Silk crepe de chine' },
    { value: 'wool-twill', label: 'Wool twill, 280 g/m²', disabled: true },
  ];
  let fabric = $state('cotton-jersey');

  const swatches = [
    { color: '#1f2a44', name: 'Navy 19-3933' },
    { color: '#efe9dc', name: 'Ecru 11-0507' },
    { color: '#8e3a2f', name: 'Brick 18-1450' },
    { color: '#5d6b4f', name: 'Olive 18-0420' },
  ];
  let swatch = $state(0);

  let width = $state(412);
  let height = $state(655.5);
  let rotation = $state(0);
  let meshEdge = $state(20);
  let opacity = $state(80);
  let showAllowance = $state(true);
  let showStrain = $state(false);
  let pieceName = $state('Back bodice');
  let exportName = $state('tee-v3');
  let exportFormat = $state('dxf-aama');
  let view = $state('2d');
  let inspectorTab = $state('property');
  let pressedGrid = $state(true);

  let confirmOpen = $state(false);
  let exportOpen = $state(false);
  let drape: 'idle' | 'running' | 'settled' | 'error' = $state('settled');
  const drapeLabel = $derived(
    {
      idle: 'Drape stopped',
      running: 'Drape active',
      settled: 'Drape settled',
      error: 'Drape stopped. Seam S2 is open.',
    }[drape],
  );
</script>

<ToileProvider bind:theme bind:density>
  <div class="app">
    <header class="top">
      <h1 class="brand">Toile</h1>
      <span class="tl-muted">tee-v3</span>
      <div class="tl-row">
        <IconButton icon={Undo2} label="Undo" shortcut="⌘Z" />
        <IconButton icon={Redo2} label="Redo" shortcut="⇧⌘Z" />
      </div>
      <SegmentedControl
        label="View"
        bind:value={view}
        items={[
          { value: '2d', label: '2D' },
          { value: '3d', label: '3D' },
          { value: 'both', label: 'Both' },
        ]}
      />
      <span class="grow"></span>
      <SegmentedControl
        label="Theme"
        bind:value={() => theme, (v) => (theme = v as Theme)}
        items={[
          { value: 'dark', label: 'Dark' },
          { value: 'light', label: 'Light' },
        ]}
      />
      <SegmentedControl
        label="Density"
        bind:value={() => density, (v) => (density = v as DensitySetting)}
        items={[
          { value: 'auto', label: 'Auto' },
          { value: 'compact', label: 'Compact' },
          { value: 'touch', label: 'Touch' },
        ]}
      />
      <Button variant="primary" onclick={() => (exportOpen = true)} icon={Download}>Export pattern</Button>
    </header>

    <div class="body">
      <nav aria-label="Tools" class="rail">
        <ToolRail {tools} bind:value={tool} label="2D tools" />
      </nav>

      <nav class="pieces" aria-label="Pieces">
        <h2 class="panel-title">Pieces</h2>
        <TreeList items={pieces} bind:selected bind:expanded label="Pieces" />
      </nav>

      <main class="main">
        <section>
          <h2 class="panel-title">Actions</h2>
          <div class="tl-row">
            <Button variant="primary" icon={SewIcon}>Sew edges</Button>
            <Button>Cancel</Button>
            <Button variant="ghost" icon={Eye}>Show seams</Button>
            <Button variant="ghost" size="dense" icon={Undo2} tooltip="Undo" shortcut="⌘Z">Undo</Button>
            <Button variant="danger" icon={Trash2} onclick={() => (confirmOpen = true)}>Delete piece</Button>
            <Button disabled>Export</Button>
            <IconButton icon={Grid3x3} label="Show grid" pressed={pressedGrid} onclick={() => (pressedGrid = !pressedGrid)} />
            <Menu label="More commands">
              <MenuItem label="Duplicate piece" icon={Copy} shortcut="⌘D" onSelect={() => toast('Toile duplicated the piece.')} />
              <MenuItem label="Mirror piece" icon={FlipHorizontal2} shortcut="⇧M" />
              <MenuSeparator />
              <MenuGroup label="Export as">
                <MenuItem label="DXF (AAMA)" />
                <MenuItem label="glTF" />
                <MenuItem label="OBJ" disabled />
              </MenuGroup>
              <MenuSeparator />
              <MenuItem label="Delete piece" icon={Trash2} shortcut="⌫" danger onSelect={() => (confirmOpen = true)} />
            </Menu>
          </div>
        </section>

        <section class="grid2">
          <div class="tl-stack">
            <h2 class="panel-title">Inputs</h2>
            <TextField label="Piece name" bind:value={pieceName} help="Use letters, numbers and spaces." />
            <TextField label="Search pieces" placeholder="Type a piece name" error="Toile found no piece with this name." />
            <Select label="Fabric" items={fabrics} bind:value={fabric} placeholder="Select a fabric" />
            <Slider label="Opacity" bind:value={opacity} unit="%" />
            <div class="tl-control">
              <span class="tl-label">Colorway</span>
              <div class="tl-row">
                {#each swatches as s, i (s.name)}
                  <ColorSwatch color={s.color} name={s.name} pressed={swatch === i} onclick={() => (swatch = i)} />
                {/each}
              </div>
            </div>
            <Toggle label="Show seam allowance" bind:checked={showAllowance} />
          </div>

          <div class="tl-stack">
            <h2 class="panel-title">Feedback</h2>
            <div class="tl-row">
              <Badge>Draft</Badge>
              <Badge tone="danger">S2 Δ 3.4 mm</Badge>
              <Badge tone="warning">Tight at bust</Badge>
              <Badge tone="success">Settled</Badge>
            </div>
            <div class="tl-row">
              <Button onclick={() => toast('Toile saved the pattern as tee-v3.dxf.', { tone: 'success' })}>Show success</Button>
              <Button onclick={() => toast('The fabric is stiffer than the avatar can hold.', { tone: 'warning' })}>Show warning</Button>
              <Button
                onclick={() =>
                  toast('Seam S2 is open. Sew the two edges again.', {
                    tone: 'danger',
                    action: { label: 'Show seam', run: () => (selected = ['back']) },
                  })}>Show error</Button
              >
            </div>
            <div class="tl-row">
              <span class="tl-label">Drape state</span>
              <SegmentedControl
                label="Drape state"
                bind:value={() => drape, (v) => (drape = v as typeof drape)}
                items={[
                  { value: 'idle', label: 'Stopped' },
                  { value: 'running', label: 'Active' },
                  { value: 'settled', label: 'Settled' },
                  { value: 'error', label: 'Error' },
                ]}
              />
            </div>

            <h2 class="panel-title">Maps</h2>
            <MapLegend title="Strain" unit="%" min={0} max={40} />
            <MapLegend title="Fit" mode="fit" />
            <MapLegend
              title="Strain"
              unit="%"
              max={20}
              bins={[
                { kind: 'ok', label: 'Fits', range: 'less than 3 %' },
                { kind: 'tight', label: 'Tight', range: '3 to 10 %' },
                { kind: 'over', label: 'Too tight', range: 'more than 10 %' },
              ]}
            />

            <h2 class="panel-title">Canvas</h2>
            <ContextMenu class="surface tl-surface">
              <p class="tl-muted">Right-click, or touch and hold, to open the piece menu.</p>
              {#snippet menu()}
                <MenuItem label="Duplicate piece" icon={Copy} shortcut="⌘D" />
                <MenuItem label="Mirror piece" icon={FlipHorizontal2} shortcut="⇧M" />
                <MenuSeparator />
                <MenuItem label="Delete piece" icon={Trash2} shortcut="⌫" danger onSelect={() => (confirmOpen = true)} />
              {/snippet}
            </ContextMenu>
          </div>
        </section>
      </main>

      <Inspector>
        <Tabs
          label="Inspector"
          bind:value={inspectorTab}
          items={[
            { value: 'property', label: 'Property' },
            { value: 'fabric', label: 'Fabric' },
          ]}
        >
          {#snippet panel(tab)}
            {#if tab === 'property'}
              <InspectorSection title="Piece">
                <Prop label="Size (mm)" pair>
                  <NumberField axis="weft" bind:value={width} unit="mm" step={0.5} min={1} aria-label="Width" />
                  <NumberField axis="warp" bind:value={height} unit="mm" step={0.5} min={1} aria-label="Height" />
                </Prop>
                <Prop label="Rotation">
                  <NumberField bind:value={rotation} unit="°" step={1} min={-180} max={180} />
                </Prop>
                <Prop label="Grainline">
                  <NumberField axis="warp" value={90} unit="°" step={1} min={0} max={360} />
                </Prop>
              </InspectorSection>
              <InspectorSection title="Simulation">
                <Prop label="Mesh edge length">
                  <NumberField bind:value={meshEdge} unit="mm" step={1} min={2} max={40} />
                </Prop>
                <Toggle label="Show strain map" bind:checked={showStrain} />
              </InspectorSection>
            {:else}
              <InspectorSection title="Fabric">
                <Prop label="Fabric">
                  <Select items={fabrics} bind:value={fabric} />
                </Prop>
                <Prop label="Opacity">
                  <Slider bind:value={opacity} unit="%" />
                </Prop>
              </InspectorSection>
            {/if}
          {/snippet}
        </Tabs>
      </Inspector>
    </div>

    <footer>
    <StatusBar
      state={drape}
      stateLabel={drapeLabel}
      items={[
        { label: 'Pieces', value: '7' },
        { label: 'Seams', value: '6' },
        { label: 'Tool', value: toolLabel },
      ]}
    >
      <span class="tl-statusbar__spacer"></span>
      <span>Mesh edge {meshEdge} mm</span>
    </StatusBar>
    </footer>
  </div>

  <ConfirmDialog
    bind:open={confirmOpen}
    title="Delete the piece"
    description="Toile deletes the piece Back bodice and its seams S2 and S3. You can undo this."
    confirmLabel="Delete piece"
    onconfirm={() => toast('Toile deleted the piece Back bodice.', { action: { label: 'Undo', run: () => {} } })}
  />

  <Dialog bind:open={exportOpen} title="Export pattern" description="Toile writes the pieces, seams and notches to one file.">
    <div class="tl-stack">
      <TextField label="File name" bind:value={exportName} help="Toile adds the file extension." />
      <Select
        label="Format"
        bind:value={exportFormat}
        items={[
          { value: 'dxf-aama', label: 'DXF (AAMA)' },
          { value: 'dxf-astm', label: 'DXF (ASTM)' },
          { value: 'gltf', label: 'glTF (3D garment)' },
        ]}
      />
    </div>
    {#snippet footer()}
      <Button onclick={() => (exportOpen = false)}>Cancel</Button>
      <Button
        variant="primary"
        onclick={() => {
          exportOpen = false;
          toast(`Toile saved the pattern as ${exportName}.dxf.`, { tone: 'success' });
        }}>Export pattern</Button
      >
    {/snippet}
  </Dialog>
</ToileProvider>

<style>
  :global(html, body) {
    height: 100%;
  }
  .app {
    display: grid;
    grid-template-rows: auto 1fr auto;
    height: 100vh;
    background: var(--surface-app);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: var(--surface-panel);
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
  }
  .brand {
    margin: 0;
    font-weight: 600;
    font-size: 15px;
  }
  .grow {
    flex: 1;
  }
  .body {
    display: grid;
    grid-template-columns: auto 220px 1fr auto;
    min-height: 0;
  }
  .rail {
    display: flex;
  }
  .pieces {
    background: var(--surface-panel);
    border-right: 1px solid var(--line);
    overflow: auto;
  }
  .panel-title {
    margin: 0;
    padding: var(--space-3) var(--space-3) var(--space-1);
    font-size: 11px;
    line-height: 14px;
    font-weight: 600;
    color: var(--ink-muted);
  }
  .main section > .panel-title,
  .main .tl-stack > .panel-title {
    padding: var(--space-2) 0 0;
  }
  .main {
    background: var(--surface-panel);
    overflow: auto;
    padding: var(--space-4) var(--space-6);
    display: grid;
    gap: var(--space-6);
    align-content: start;
  }
  .main section {
    display: grid;
    gap: var(--space-2);
  }
  .grid2 {
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: var(--space-8) !important;
    align-items: start;
  }
  :global(.surface) {
    display: grid;
    place-items: center;
    height: 120px;
    padding: var(--space-4);
    background: var(--canvas-bg);
    border: 1px dashed var(--line-strong);
    border-radius: var(--radius-md);
    text-align: center;
  }
  :global(.tl-inspector) {
    overflow: auto;
  }
</style>
