// The pattern PDF (v2 ticket 09): the pieces of the engine's `patternData` as a file that a person
// can print and sew from. The page loads this module (and the font) only when the user exports.
//
//   A4 or Letter: page 1 has the instructions, the 5 × 5 cm test square and the page map; then the
//   sheet of pieces cut into pages that overlap by 10 mm, with crosses where pages meet and the
//   number of each neighbour. A0: one sheet, with the instructions in a corner (a second sheet
//   only if the pieces do not fit).
//
//   Units: the page's user space is 1/72 inch (the PDF default) and every drawing is in mm
//   through one matrix at the start of the page, so 1 unit in the drawing is 1 mm printed at 100 %.

import type { Pattern } from '../generated/toile_web.js';
import { Content, pageTransform, POINT_PER_MM } from './content.js';
import { drawInfo, drawPageMarks, drawPiece, type Job, type Translate } from './draw.js';
import { PdfFont } from './font.js';
import { arrange, ITEM_GAP, MARGIN, PAPERS, sizeLabels, type Box, type PaperId } from './layout.js';
import { num, pdfDate, PdfWriter, ref, textString, type ObjectId } from './pdf.js';

export interface MakeOptions {
  pattern: Pattern;
  paper: PaperId;
  /** The name of the project, for the title. */
  name: string;
  /** The TrueType font to embed (IBM Plex Sans, see `fonts/`). */
  font: Uint8Array;
  tr: Translate;
  date?: Date;
}

const PAPER_NAMES: Record<PaperId, string> = { a4: 'A4', letter: 'Letter', a0: 'A0' };
/** The width of the instructions on an A0 sheet, mm. */
const A0_INFO_WIDTH = 180;
/** Inside the page margin, the instructions of a tiled pattern start this far in. */
const INFO_INSET = 5;

export async function makePatternPdf(options: MakeOptions): Promise<Uint8Array> {
  const { pattern, paper: paperId, name, tr } = options;
  const paper = PAPERS[paperId];
  const font = new PdfFont(options.font);
  const job: Job = { pattern, name, font, tr, paperName: PAPER_NAMES[paperId], sizes: sizeLabels(pattern) };
  const date = options.date ?? new Date();

  // On A0 the instructions are a box on the sheet, so they are made first to know their height.
  let reserved: Box | null = null;
  if (paperId === 'a0') {
    const height = drawInfo(new Content(), job, 0, 0, A0_INFO_WIDTH, null);
    reserved = { x: 0, y: 0, width: A0_INFO_WIDTH + ITEM_GAP, height: height + ITEM_GAP };
  }
  const arrangement = arrange(pattern, paper, reserved);

  const writer = new PdfWriter();
  const fontId = writer.reserve();
  const pagesId = writer.reserve();
  const resources = (forms: Record<string, ObjectId>) =>
    `<< /Font << /F1 ${ref(fontId)} >>${Object.keys(forms).length > 0 ? ` /XObject << ${Object.entries(forms).map(([k, id]) => `/${k} ${ref(id)}`).join(' ')} >>` : ''} >>`;

  // The sheets of pieces, each a form: drawn once, shown on every page that has a part of it.
  const forms: ObjectId[] = [];
  for (let sheet = 0; sheet < arrangement.sheets; sheet++) {
    const content = new Content();
    pattern.pieces.forEach((piece, i) => {
      const item = arrangement.items[i];
      if (item.sheet === sheet) drawPiece(content, job, piece, item.dx, item.dy);
    });
    forms.push(
      await writer.addStream(
        `/Type /XObject /Subtype /Form /BBox [${num(-100)} ${num(-100)} ${num(arrangement.width + 100)} ${num(arrangement.height + 100)}] /Resources ${resources({})}`,
        content.toString(),
      ),
    );
  }

  const pageIds: ObjectId[] = [];
  const addPage = async (content: Content, width: number, height: number, sheet: number | null) => {
    const stream = await writer.addStream('', content.toString());
    pageIds.push(
      writer.add(
        `<< /Type /Page /Parent ${ref(pagesId)} /MediaBox [0 0 ${num(width * POINT_PER_MM)} ${num(height * POINT_PER_MM)}] /Resources ${resources(sheet === null ? {} : { Sheet: forms[sheet] })} /Contents ${ref(stream)} >>`,
      ),
    );
  };

  const { plan } = arrangement;
  if (plan) {
    // Page 1: the instructions and the page map.
    const info = new Content().raw(pageTransform(paper.height));
    drawInfo(info, job, MARGIN + INFO_INSET, MARGIN + INFO_INSET, paper.width - 2 * (MARGIN + INFO_INSET), {
      arrangement,
      plan,
      bottom: paper.height - MARGIN,
    });
    await addPage(info, paper.width, paper.height, null);
    for (let index = 0; index < arrangement.pages.length; index++) {
      const { row, col } = arrangement.pages[index];
      const c = new Content().raw(pageTransform(paper.height));
      c.save().clip(MARGIN, MARGIN, plan.windowWidth, plan.windowHeight);
      c.raw(`1 0 0 1 ${num(MARGIN - col * plan.stepX)} ${num(MARGIN - row * plan.stepY)} cm`).raw('/Sheet Do').restore();
      drawPageMarks(c, job, plan, arrangement, index);
      await addPage(c, paper.width, paper.height, 0);
    }
  } else {
    for (let sheet = 0; sheet < arrangement.sheets; sheet++) {
      const c = new Content().raw(pageTransform(paper.height));
      c.save().raw(`1 0 0 1 ${num(MARGIN)} ${num(MARGIN)} cm`).raw('/Sheet Do').restore();
      if (sheet === 0 && arrangement.info) drawInfo(c, job, MARGIN + arrangement.info.x, MARGIN + arrangement.info.y, A0_INFO_WIDTH, null);
      await addPage(c, paper.width, paper.height, sheet);
    }
  }

  await font.embed(writer, 'IBMPlexSans-Regular', fontId);
  writer.set(pagesId, `<< /Type /Pages /Kids [${pageIds.map(ref).join(' ')}] /Count ${pageIds.length} >>`);
  const catalog = writer.add(`<< /Type /Catalog /Pages ${ref(pagesId)} /PageLayout /SinglePage >>`);
  const info = writer.add(
    `<< /Title ${textString(`${name} - ${tr('pdf.title')}`)} /Creator ${textString('Toile')} /Producer ${textString('Toile pattern PDF')} /CreationDate (${pdfDate(date)}) >>`,
  );
  return writer.finish(catalog, info, fileId(`${name}${date.toISOString()}${pageIds.length}`));
}

/** 32 hex digits from a text (the file's ID; it need not be secret). */
function fileId(text: string): string {
  let [a, b] = [0x811c9dc5, 0x01000193];
  let out = '';
  for (let round = 0; round < 4; round++) {
    for (let i = 0; i < text.length; i++) {
      a = Math.imul(a ^ text.charCodeAt(i), 16777619) >>> 0;
      b = Math.imul(b + a + round, 2246822519) >>> 0;
    }
    out += a.toString(16).padStart(8, '0');
    a = (a + b) >>> 0;
  }
  return out;
}
