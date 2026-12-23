// The line sheet as PNG images (v2 ticket 12), one for each page of layout.ts, at 150 dpi, in the
// app's own font (IBM Plex Sans; the browser does not take the cut font of the PDF).
import { PAGE, layout, type Sheet } from './layout.js';

const SCALE = 150 / 72;
const INK = '#1c1c1c';
const MUTED = '#616161';
const LINE = '#cccccc';
const FAMILY = 'IBM Plex Sans';

/** The pages of a sheet as PNG images; `pictures[i]` is the picture of cell i, or null. */
export async function sheetPng(sheet: Sheet, pictures: (CanvasImageSource | null)[]): Promise<Blob[]> {
  // The files of the font that have the letters of this sheet (latin, Vietnamese).
  const words = [sheet.title, sheet.subtitle, sheet.noPicture, sheet.page(1, 1), ...sheet.cells.flatMap((cell) => Object.values(cell) as string[])];
  await document.fonts.load(`16px "${FAMILY}"`, `${words.join('')}…0123456789`);
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(PAGE.width * SCALE);
  canvas.height = Math.round(PAGE.height * SCALE);
  const context = canvas.getContext('2d');
  if (!context) throw new Error('The browser has no 2D canvas.');
  const font = (size: number) => `${size}px "${FAMILY}", sans-serif`;
  const measure = (text: string, size: number) => {
    context.font = font(size);
    return context.measureText(text).width;
  };
  const blobs: Blob[] = [];
  for (const items of layout(sheet, measure)) {
    context.setTransform(SCALE, 0, 0, SCALE, 0, 0);
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, PAGE.width, PAGE.height);
    context.textBaseline = 'alphabetic';
    context.lineWidth = 0.75;
    context.strokeStyle = LINE;
    for (const item of items) {
      if (item.kind === 'text') {
        context.font = font(item.size);
        context.fillStyle = item.tone === 'ink' ? INK : MUTED;
        context.fillText(item.text, item.x, item.y);
      } else if (item.kind === 'rule') {
        context.beginPath();
        context.moveTo(item.x, item.y);
        context.lineTo(item.x + item.width, item.y);
        context.stroke();
      } else {
        const picture = pictures[item.entry];
        if (picture) context.drawImage(picture, item.x, item.y, item.side, item.side);
        else {
          context.strokeRect(item.x, item.y, item.side, item.side);
          context.font = font(9);
          context.fillStyle = MUTED;
          context.fillText(sheet.noPicture, item.x + (item.side - measure(sheet.noPicture, 9)) / 2, item.y + item.side / 2);
        }
      }
    }
    blobs.push(await toBlob(canvas, 'image/png'));
  }
  return blobs;
}

export function toBlob(canvas: HTMLCanvasElement, type: string, quality?: number): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error('The browser cannot make the image.'))), type, quality);
  });
}
