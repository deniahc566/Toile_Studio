<!--
The print and the logos of the selected pieces in the inspector (v2 ticket 11), and the project's
uploads. Small and on its own, so that the library tabs of v2 ticket 03 ("Prints", "Uploads") can
take its parts.

- Print: "Upload print" opens the file picker; the image becomes a print on the selected pieces
  (one undo step). "Add print from upload" makes a print of an image that the project has. The
  Print field puts a print of the project on the pieces, or none. For the print of the pieces:
  its name, the repeat width (mm; the height keeps the image's proportions), the angle from the
  grainline and the offset (along the weft and the warp). The print repeats along each piece's
  grainline, from the pattern's origin: pieces that touch in the pattern with the same grainline
  show one print across their seam.
- Logo: "Upload logo" or "Add logo from upload" puts a logo on each selected piece. With one piece
  selected, each of its logos has its position (mm from the top middle of the piece), width and
  angle, and Delete logo. A logo keeps its place from the top middle when the piece changes.
- Uploads: the images of the project, with their size and the project's total of the limit;
  Delete image takes its prints and logos too. An upload over a limit is refused with a message
  (look/uploads.ts and the engine's messages).
Every change is a command and one undo step; the project file keeps the images (file version 15).
-->
<script lang="ts">
  import ImagePlus from '@lucide/svelte/icons/image-plus';
  import Stamp from '@lucide/svelte/icons/stamp';
  import Trash from '@lucide/svelte/icons/trash-2';
  import { Button, IconButton, InspectorSection, NumberField, Prop, Select, TextField, toast } from '@toile/ui';
  import type { Editor } from '../editor.svelte.js';
  import type { EngineStore } from '../engine.svelte.js';
  import { imageLimits, type ImageLimits, type LogoSnapshot, type PrintSnapshot } from '../generated/toile_web.js';
  import { errorText, num, t } from '../i18n/i18n.svelte.js';
  import { megabytes, prepareUpload } from './uploads.js';

  let { editor, engine }: { editor: Editor; engine: EngineStore } = $props();

  const pieces = $derived(editor.selectedPieces);
  const project = $derived(engine.snapshot?.project ?? null);
  const images = $derived(project?.images ?? []);
  const prints = $derived(project?.prints ?? []);
  /** The print of all the selected pieces: an ID, null (none), or undefined (different). */
  const common = $derived.by(() => {
    const ids = new Set(pieces.map((piece) => piece.print));
    return ids.size === 1 ? [...ids][0] : undefined;
  });
  const print = $derived(common == null ? null : (prints.find((p) => p.id === common) ?? null));
  const piece = $derived(pieces.length === 1 ? pieces[0] : null);
  const logos = $derived(piece ? (project?.logos ?? []).filter((logo) => logo.piece === piece.id) : []);

  let limits: ImageLimits | null = null;
  /** The engine's limits (imageLimits()), read once. */
  function limit(): ImageLimits {
    limits ??= imageLimits();
    return limits;
  }

  const printItems = $derived([{ value: 'none', label: t('print.none') }, ...prints.map((p) => ({ value: String(p.id), label: p.name }))]);
  const imageItems = $derived(images.map((image) => ({ value: String(image.id), label: image.name })));
  const imageName = (id: number) => images.find((image) => image.id === id)?.name ?? '';

  let printInput: HTMLInputElement | undefined = $state();
  let logoInput: HTMLInputElement | undefined = $state();
  /** An upload in progress (the image is read and made smaller): the buttons wait. */
  let busy = $state(false);

  async function upload(input: HTMLInputElement | undefined, usage: 'print' | 'logo') {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    // The pieces that were selected when the user chose the file.
    const ids = editor.selected;
    busy = true;
    try {
      const prepared = await prepareUpload(file, limit().maxImageBytes, t('uploads.image'));
      engine.dispatch({ type: 'addImage', name: prepared.name, bytes: prepared.bytes, usage, pieces: ids });
    } catch (error) {
      toast(errorText(error, 'uploads.failed'), { tone: 'danger' });
    } finally {
      busy = false;
    }
  }

  function setPrint(value: string) {
    if (value === '' || editor.selected.length === 0) return;
    engine.dispatch({ type: 'setPiecePrint', pieces: editor.selected, print: value === 'none' ? null : Number(value) });
  }

  /*
   * The fields read the print and the logos of the newest snapshot (the deriveds), not an `#each`
   * item: an item is updated only at the next flush, and a NumberField reads its value back at
   * once after a change (Enter), so an item would put back the old value on blur.
   */
  const printValue = <K extends keyof PrintSnapshot>(key: K, fallback: PrintSnapshot[K]): PrintSnapshot[K] => print?.[key] ?? fallback;
  const logoById = (id: number) => (project?.logos ?? []).find((logo) => logo.id === id);
  const logoValue = (id: number, key: 'x' | 'y' | 'width' | 'angle') => logoById(id)?.[key] ?? 0;

  function editPrint(change: Partial<Pick<PrintSnapshot, 'name' | 'repeat' | 'angle' | 'offset'>>) {
    const current = print;
    if (!current) return;
    if (change.name !== undefined && change.name === current.name) return;
    engine.dispatch({
      type: 'editPrint',
      print: current.id,
      name: change.name ?? current.name,
      repeat: change.repeat ?? current.repeat,
      angle: change.angle ?? current.angle,
      offset: change.offset ?? current.offset,
    });
  }

  function setLogo(id: number, change: Partial<Pick<LogoSnapshot, 'x' | 'y' | 'width' | 'angle'>>) {
    const current = logoById(id);
    if (!current) return;
    const next = { ...current, ...change };
    engine.dispatch({ type: 'setLogo', logo: current.id, x: next.x, y: next.y, width: next.width, angle: next.angle });
  }
</script>

{#if editor.canEdit && pieces.length > 0 && project}
  <InspectorSection title={t('print.title')}>
    <Prop label={t('print.print')}>
      <Select
        items={printItems}
        value={common === undefined ? '' : common === null ? 'none' : String(common)}
        placeholder={t('print.different')}
        onchange={setPrint}
      />
    </Prop>
    <div class="tl-section__actions actions">
      <Button icon={ImagePlus} disabled={busy} onclick={() => printInput?.click()}>{t('print.upload')}</Button>
      {#if images.length > 0}
        <Select
          action={{ label: t('print.fromUpload') }}
          items={imageItems}
          onchange={(value) => engine.dispatch({ type: 'addPrint', image: Number(value), pieces: editor.selected })}
        />
      {/if}
    </div>

    {#if print}
      {@const [minRepeat, maxRepeat] = limit().repeat}
      {@const [minOffset, maxOffset] = limit().offset}
      {#key print.id}
        <Prop label={t('project.name')}>
          <TextField
            value={print.name}
            onkeydown={(event) => event.key === 'Enter' && editPrint({ name: event.currentTarget.value })}
            onblur={(event) => editPrint({ name: event.currentTarget.value })}
          />
        </Prop>
        <Prop label={t('print.repeat')}>
          <NumberField
            aria-label={t('print.repeat')}
            unit="mm"
            min={minRepeat}
            max={maxRepeat}
            step={1}
            precision={1}
            bind:value={() => printValue('repeat', 0), (repeat) => editPrint({ repeat })}
          />
        </Prop>
        <Prop label={t('print.angle')}>
          <NumberField
            aria-label={t('print.angle')}
            unit="°"
            min={-180}
            max={180}
            step={1}
            precision={1}
            bind:value={() => printValue('angle', 0), (angle) => editPrint({ angle })}
          />
        </Prop>
        <Prop label={t('print.offset')} pair>
          <NumberField
            aria-label={t('print.offsetWeft')}
            axis="weft"
            unit="mm"
            min={minOffset}
            max={maxOffset}
            step={1}
            precision={1}
            bind:value={() => printValue('offset', { x: 0, y: 0 }).x, (x) => editPrint({ offset: { ...printValue('offset', { x: 0, y: 0 }), x } })}
          />
          <NumberField
            aria-label={t('print.offsetWarp')}
            axis="warp"
            unit="mm"
            min={minOffset}
            max={maxOffset}
            step={1}
            precision={1}
            bind:value={() => printValue('offset', { x: 0, y: 0 }).y, (y) => editPrint({ offset: { ...printValue('offset', { x: 0, y: 0 }), y } })}
          />
        </Prop>
        <p class="note">{t('print.note', { height: num(print.repeatHeight, 1) })}</p>
        <div class="tl-section__actions">
          <Button icon={Trash} variant="quiet-danger" onclick={() => print && engine.dispatch({ type: 'deletePrint', print: print.id })}>
            {t('undo.deletePrint')}
          </Button>
        </div>
      {/key}
    {/if}

    <div class="tl-section__actions actions">
      <Button icon={Stamp} disabled={busy} onclick={() => logoInput?.click()}>{t('logo.upload')}</Button>
      {#if images.length > 0}
        <Select
          action={{ label: t('logo.fromUpload') }}
          items={imageItems}
          onchange={(value) => engine.dispatch({ type: 'addLogo', image: Number(value), pieces: editor.selected })}
        />
      {/if}
    </div>
    {#each logos as logo, index (logo.id)}
      {@const [minWidth, maxWidth] = limit().logoWidth}
      {@const [minPosition, maxPosition] = limit().logoPosition}
      <div class="logo" role="group" aria-label={t('logo.label', { number: index + 1, name: imageName(logo.image) })} data-logo={logo.id}>
        <div class="logo__head">
          <span>{t('logo.label', { number: index + 1, name: imageName(logo.image) })}</span>
          <IconButton icon={Trash} label={t('undo.deleteLogo')} onclick={() => engine.dispatch({ type: 'deleteLogos', logos: [logo.id] })} />
        </div>
        <Prop label={t('logo.position')} pair>
          <NumberField
            aria-label={t('logo.x')}
            label="X"
            unit="mm"
            min={minPosition}
            max={maxPosition}
            step={1}
            precision={1}
            bind:value={() => logoValue(logo.id, 'x'), (x) => setLogo(logo.id, { x })}
          />
          <NumberField
            aria-label={t('logo.y')}
            label="Y"
            unit="mm"
            min={minPosition}
            max={maxPosition}
            step={1}
            precision={1}
            bind:value={() => logoValue(logo.id, 'y'), (y) => setLogo(logo.id, { y })}
          />
        </Prop>
        <Prop label={t('logo.width')}>
          <NumberField
            aria-label={t('logo.width')}
            unit="mm"
            min={minWidth}
            max={maxWidth}
            step={1}
            precision={1}
            bind:value={() => logoValue(logo.id, 'width'), (width) => setLogo(logo.id, { width })}
          />
        </Prop>
        <Prop label={t('logo.angle')}>
          <NumberField
            aria-label={t('logo.angle')}
            unit="°"
            min={-180}
            max={180}
            step={1}
            precision={1}
            bind:value={() => logoValue(logo.id, 'angle'), (angle) => setLogo(logo.id, { angle })}
          />
        </Prop>
      </div>
    {/each}
    {#if logos.length > 0}
      <p class="note">{t('logo.note')}</p>
    {/if}

    {#if images.length > 0}
      <details class="uploads" data-testid="uploads">
        <summary>{t('uploads.title', { used: num(megabytes(project.imageBytes), 1), max: num(megabytes(limit().maxProjectBytes), 0) })}</summary>
        <ul>
          {#each images as image (image.id)}
            <li>
              <span class="uploads__name">{image.name}</span>
              <span class="uploads__size">{t('uploads.size', { size: num(megabytes(image.bytes), 1), width: image.width, height: image.height })}</span>
              <IconButton
                icon={Trash}
                label={t('uploads.delete', { name: image.name })}
                onclick={() => engine.dispatch({ type: 'deleteImage', image: image.id })}
              />
            </li>
          {/each}
        </ul>
      </details>
    {/if}
  </InspectorSection>
{/if}
<input bind:this={printInput} type="file" accept="image/*" hidden onchange={() => upload(printInput, 'print')} data-testid="print-file-input" />
<input bind:this={logoInput} type="file" accept="image/*" hidden onchange={() => upload(logoInput, 'logo')} data-testid="logo-file-input" />

<style>
  .note {
    margin: 0;
    padding-top: var(--space-1);
    color: var(--ink-muted);
  }
  .actions {
    padding-top: var(--space-1);
  }
  .logo {
    padding-top: var(--space-2);
  }
  .logo__head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .uploads {
    padding-top: var(--space-2);
    color: var(--ink-muted);
  }
  .uploads summary {
    cursor: pointer;
    color: var(--ink);
  }
  .uploads ul {
    margin: var(--space-1) 0 0;
    padding: 0;
    list-style: none;
  }
  .uploads li {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: var(--space-2);
  }
  .uploads__name {
    overflow: hidden;
    color: var(--ink);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
