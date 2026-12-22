// The line sheet as a PDF (v2 ticket 12): the pages of layout.ts with the embedded font of the
// pattern PDF (selectable text) and each picture as a JPEG.
import { PdfFont } from '../pattern-pdf/font.js';
import { num, PdfWriter, pdfDate, ref, textString, type ObjectId } from '../pattern-pdf/pdf.js';
import { PAGE, type Item, type Sheet, layout } from './layout.js';

/** A picture as a JPEG file and its size, px. */
export interface Jpeg {
  data: Uint8Array;
  width: number;
  height: number;
}

const INK = '0.11 0.11 0.11';
const MUTED = '0.38 0.38 0.38';
const LINE = '0.8 0.8 0.8';

/** The PDF of a sheet; `pictures[i]` is the picture of cell i, or null. */
export async function sheetPdf(sheet: Sheet, pictures: (Jpeg | null)[], fontBytes: Uint8Array, date: Date): Promise<Uint8Array> {
  const font = new PdfFont(fontBytes);
  const pages = layout(sheet, (text, size) => font.width(text, size));
  const writer = new PdfWriter();
  const catalog = writer.reserve();
  const tree = writer.reserve();
  const fontId = writer.reserve();
  const images = new Map<number, ObjectId>();
  for (const [i, picture] of pictures.entries()) {
    if (!picture) continue;
    images.set(
      i,
      await writer.addStream(
        `/Type /XObject /Subtype /Image /Width ${picture.width} /Height ${picture.height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode`,
        picture.data,
        false,
      ),
    );
  }
  const y = (top: number) => num(PAGE.height - top);
  const kids: ObjectId[] = [];
  for (const items of pages) {
    const xobjects: string[] = [];
    const content = items.map((item: Item) => {
      if (item.kind === 'text') {
        const color = item.tone === 'ink' ? INK : MUTED;
        return `BT /F1 ${num(item.size)} Tf ${color} rg ${num(item.x)} ${y(item.y)} Td ${font.hex(item.text)} Tj ET`;
      }
      if (item.kind === 'rule') return `0.75 w ${LINE} RG ${num(item.x)} ${y(item.y)} m ${num(item.x + item.width)} ${y(item.y)} l S`;
      const image = images.get(item.entry);
      const box = `${num(item.x)} ${y(item.y + item.side)} ${num(item.side)} ${num(item.side)}`;
      if (image === undefined) {
        const label = sheet.noPicture;
        const x = item.x + (item.side - font.width(label, 9)) / 2;
        return `0.75 w ${LINE} RG ${box} re S BT /F1 9 Tf ${MUTED} rg ${num(x)} ${y(item.y + item.side / 2)} Td ${font.hex(label)} Tj ET`;
      }
      xobjects.push(`/Im${item.entry} ${ref(image)}`);
      return `q ${num(item.side)} 0 0 ${num(item.side)} ${num(item.x)} ${y(item.y + item.side)} cm /Im${item.entry} Do Q`;
    });
    const stream = await writer.addStream('', content.join('\n'));
    kids.push(
      writer.add(
        `<< /Type /Page /Parent ${ref(tree)} /MediaBox [0 0 ${num(PAGE.width)} ${num(PAGE.height)}] /Resources << /Font << /F1 ${ref(fontId)} >> /XObject << ${xobjects.join(' ')} >> >> /Contents ${ref(stream)} >>`,
      ),
    );
  }
  await font.embed(writer, 'IBMPlexSans', fontId);
  writer.set(tree, `<< /Type /Pages /Kids [${kids.map(ref).join(' ')}] /Count ${kids.length} >>`);
  writer.set(catalog, `<< /Type /Catalog /Pages ${ref(tree)} >>`);
  const info = writer.add(`<< /Title ${textString(sheet.title)} /Producer (Toile) /CreationDate (${pdfDate(date)}) >>`);
  const id = [...new TextEncoder().encode(`${sheet.title}${date.getTime()}`)].reduce((hash, byte) => (hash * 33 + byte) >>> 0, 5381);
  return writer.finish(catalog, info, id.toString(16).padStart(8, '0').repeat(4));
}
