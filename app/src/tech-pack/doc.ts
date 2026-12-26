// What a tech pack says, in the language in use (v2 ticket 13): the engine's data (`TechPack`) as a
// list of blocks, which `pdf.ts` lays out on pages. Pure.
import { WEIGHT_WORD } from '../interfacing/interfacing.js';
import type { MessageValues } from '@toile/ui';
import type { FlatView, TechPack, TechPackMeasure, TechPackPiece, TechPackSide } from '../generated/toile_web.js';
import type { MessageKey } from '../i18n/i18n.svelte.js';

/** The texts and the number formats of the language in use. */
export interface Texts {
  t: (key: MessageKey, values?: MessageValues) => string;
  /** The text of a key that the engine gives (`designPiece.front`). */
  key: (key: string) => string;
  /** A number with this many decimals ("3.4" or "3,4"). */
  number: (value: number, decimals: number) => string;
}

export interface DocInput {
  pack: TechPack;
  texts: Texts;
  /** The date of the file, as written. */
  date: string;
  /** The fabric of a piece that has none. */
  defaultFabric: { name: string; color: string };
}

export interface Cell {
  text: string;
  /** A square of this color (`#rrggbb`) before the text. */
  swatch?: string;
  bold?: boolean;
}

export interface Column {
  title: string;
  /** The width as a share of the table's. */
  width: number;
  align?: 'left' | 'right';
}

export type Block =
  | { kind: 'heading'; text: string; level?: 2 }
  | { kind: 'text'; text: string; muted?: boolean }
  /** `head: false`: no title row. `shade`: the index of a column with a gray ground. */
  | { kind: 'table'; columns: Column[]; rows: (Cell | string)[][]; head?: boolean; shade?: number }
  | { kind: 'flats'; views: { caption: string; view: FlatView }[]; measures: TechPackMeasure[] }
  | { kind: 'pageBreak' };

export interface TechPackDoc {
  /** The design's name. */
  title: string;
  /** "Tech pack · Size M". */
  subtitle: string;
  page: (page: number, pages: number) => string;
  blocks: Block[];
}

/** The pieces of a list, each once. */
const unique = (list: readonly string[]): string[] => [...new Set(list)];

export function techPackDoc(input: DocInput): TechPackDoc {
  const { pack, texts, date, defaultFabric } = input;
  const { t, key, number } = texts;
  const cm = (mm: number) => number(mm / 10, 1);
  const sizeName = (size: string | null) => size ?? t('techPack.ownSize');
  const columns = pack.sizes.map(sizeName);
  const own = columns[pack.size];
  const views = pack.views.map((view) => ({ caption: t(view.view === 'front' ? 'techPack.front' : 'techPack.back'), view }));
  const fabricName = (name: string | null) => name ?? defaultFabric.name;
  const pieceNames = (piece: TechPackPiece) => piece.names.join(', ');

  const option = (o: TechPack['options'][number]) =>
    `${key(`designOption.${o.name}`)}: ${o.choice !== null ? key(`designChoice.${o.name}.${o.choice}`) : t(o.unit === '%' ? 'techPack.percentValue' : 'techPack.cmValue', { value: number(o.number ?? 0, 1) })}`;

  const blocks: Block[] = [];
  blocks.push({
    kind: 'table',
    head: false,
    columns: [
      { title: '', width: 1 },
      { title: '', width: 3 },
    ],
    rows: [
      [t('techPack.template'), key(`template.${pack.template}`)],
      [t('techPack.size'), own],
      [t('techPack.sizes'), columns.join(' · ')],
      [t('techPack.details'), pack.details.map((id) => key(`detail.${id}`)).join(', ') || t('techPack.none')],
      [t('techPack.options'), pack.options.map(option).join(' · ') || t('techPack.none')],
      [t('techPack.date'), date],
    ],
  });
  blocks.push({ kind: 'flats', views, measures: [] });

  blocks.push({ kind: 'pageBreak' });
  blocks.push({ kind: 'heading', text: t('techPack.measures') });
  blocks.push({ kind: 'flats', views, measures: pack.measures });
  blocks.push({
    kind: 'table',
    shade: 2 + pack.size,
    columns: [
      { title: t('techPack.letter'), width: 0.5 },
      { title: t('techPack.point'), width: 3 },
      ...columns.map((title) => ({ title, width: 0.8, align: 'right' as const })),
    ],
    rows: pack.measures.map((m) => [
      { text: m.letter, bold: true },
      key(`pom.${m.name}`),
      ...m.values.map((value) => (value === null ? '–' : number(value, 1))),
    ]),
  });
  blocks.push({ kind: 'text', muted: true, text: t('techPack.measuresNote', { size: own }) });

  blocks.push({ kind: 'heading', text: t('techPack.fabrics') });
  blocks.push({
    kind: 'table',
    shade: 2 + pack.size,
    columns: [
      { title: t('techPack.fabric'), width: 2.2 },
      { title: t('techPack.color'), width: 1.2 },
      ...columns.map((size) => ({ title: t('techPack.areaOf', { size }), width: 1, align: 'right' as const })),
    ],
    rows: pack.fabrics.map((fabric) => {
      const color = fabric.color ?? defaultFabric.color;
      return [fabricName(fabric.name), { text: color, swatch: color }, ...fabric.area.map((area) => number(area, 2))];
    }),
  });
  blocks.push({ kind: 'text', muted: true, text: t('techPack.areaNote') });

  if (pack.prints.length > 0) {
    blocks.push({ kind: 'heading', level: 2, text: t('techPack.prints') });
    blocks.push({
      kind: 'table',
      columns: [
        { title: t('techPack.print'), width: 2 },
        { title: t('techPack.repeat'), width: 1.4 },
        { title: t('techPack.angle'), width: 0.7, align: 'right' },
        { title: t('techPack.on'), width: 3 },
      ],
      rows: pack.prints.map((p) => [
        p.name,
        t('techPack.cmSize', { width: cm(p.width), height: cm(p.height) }),
        t('techPack.degrees', { value: number(p.angle, 0) }),
        p.pieces.join(', ') || '–',
      ]),
    });
  }
  if (pack.logos.length > 0) {
    blocks.push({ kind: 'heading', level: 2, text: t('techPack.logos') });
    blocks.push({
      kind: 'table',
      columns: [
        { title: t('techPack.image'), width: 2 },
        { title: t('techPack.on'), width: 2 },
        { title: t('techPack.size'), width: 1.4 },
        { title: t('techPack.place'), width: 2.6 },
        { title: t('techPack.angle'), width: 0.7, align: 'right' },
      ],
      rows: pack.logos.map((l) => [
        l.image,
        l.piece,
        t('techPack.cmSize', { width: cm(l.width), height: cm(l.height) }),
        t(l.x < 0 ? 'techPack.logoPlaceLeft' : 'techPack.logoPlaceRight', { x: cm(Math.abs(l.x)), y: cm(l.y) }),
        t('techPack.degrees', { value: number(l.angle, 0) }),
      ]),
    });
  }
  if (pack.colorways.length > 0) {
    blocks.push({ kind: 'heading', level: 2, text: t('techPack.colorways') });
    const names = unique(pack.colorways.flatMap((c) => c.pieces.map((p) => p.piece)));
    // At most four colorways beside each other.
    for (let first = 0; first < pack.colorways.length; first += 4) {
      const group = pack.colorways.slice(first, first + 4);
      blocks.push({
        kind: 'table',
        columns: [{ title: t('techPack.piece'), width: 1 }, ...group.map((c) => ({ title: c.name, width: 1.2 }))],
        rows: names.map((piece) => [
          piece,
          ...group.map((colorway) => {
            const look = colorway.pieces.find((p) => p.piece === piece);
            if (!look) return '–';
            const text = [fabricName(look.fabric), look.print].filter(Boolean).join(' · ');
            return { text, swatch: look.color ?? defaultFabric.color };
          }),
        ]),
      });
    }
  }

  blocks.push({ kind: 'heading', text: t('techPack.trims') });
  if (pack.trims.length === 0) blocks.push({ kind: 'text', text: t('techPack.noTrims') });
  else {
    blocks.push({
      kind: 'table',
      columns: [
        { title: t('techPack.trim'), width: 1.8 },
        { title: t('techPack.on'), width: 2.6 },
        { title: t('techPack.quantity'), width: 2 },
        { title: t('techPack.color'), width: 1.2 },
      ],
      rows: pack.trims.map((trim) => {
        const name = trim.key ? key(`designTrim.${trim.key}`) : key(`trim.kind.${trim.kind}`);
        const quantity =
          trim.kind === 'buttons'
            ? t('techPack.buttons', { count: trim.count, size: number(trim.size, 1) })
            : trim.kind === 'zip'
              ? t('techPack.zips', { count: trim.count, size: cm(trim.size) })
              : t('techPack.stitches', { rows: trim.count, offset: cm(trim.size), length: number(trim.length / 1000, 2) });
        return [name, trim.pieces.join(', '), quantity, { text: trim.color, swatch: trim.color }];
      }),
    });
    blocks.push({ kind: 'text', muted: true, text: t('techPack.trimsNote', { size: own }) });
  }

  if (pack.elastics.length > 0) {
    blocks.push({ kind: 'heading', text: t('techPack.elastic') });
    blocks.push({
      kind: 'table',
      columns: [
        { title: t('techPack.piece'), width: 2.4 },
        { title: t('techPack.elasticEdge'), width: 1.2 },
        { title: t('techPack.elasticRatio'), width: 0.8, align: 'right' },
        ...columns.map((title) => ({ title, width: 0.8, align: 'right' as const })),
      ],
      rows: pack.elastics.map((elastic) => [
        elastic.names.join(', '),
        key(`designEdge.${elastic.edge}`),
        `${number(elastic.ratio * 100, 0)} %`,
        ...elastic.lengths.map((length) => (length === null ? '–' : cm(length))),
      ]),
    });
    blocks.push({ kind: 'text', muted: true, text: t('techPack.elasticNote') });
  }

  blocks.push({ kind: 'heading', text: t('techPack.pieces') });
  blocks.push({
    kind: 'table',
    columns: [
      { title: t('techPack.piece'), width: 2.2 },
      { title: t('techPack.cut'), width: 0.5, align: 'right' },
      { title: t('techPack.fabric'), width: 1.5 },
      { title: t('techPack.how'), width: 1.8 },
      { title: t('techPack.allowance'), width: 2.6 },
    ],
    rows: pack.pieces.map((piece) => {
      const how = [
        piece.onFold ? t('techPack.onFold') : '',
        piece.mirrored ? t('techPack.mirrored') : '',
        piece.darts > 0 ? t('techPack.darts', { count: piece.darts }) : '',
        piece.interfacing ? t('pdf.interfacing', { weight: t(WEIGHT_WORD[piece.interfacing]) }) : '',
        ...piece.strips.map((s) => t('pdf.interfacingStrip', { width: Math.round(s.width), weight: t(WEIGHT_WORD[s.weight]) })),
      ];
      return [pieceNames(piece), String(piece.cut), fabricName(pack.fabrics[piece.fabric]?.name ?? null), how.filter(Boolean).join(' · ') || '–', allowances(piece, texts)];
    }),
  });

  blocks.push({ kind: 'heading', text: t('techPack.construction') });
  blocks.push({ kind: 'text', muted: true, text: t('techPack.constructionNote') });
  const side = (s: TechPackSide) => `${s.piece}: ${s.edges.map((edge) => key(`designEdge.${edge}`)).join(' + ')}`;
  blocks.push({
    kind: 'table',
    columns: [
      { title: t('techPack.seam'), width: 0.6 },
      { title: t('techPack.sideA'), width: 2.8 },
      { title: t('techPack.sideB'), width: 2.8 },
      { title: t('techPack.seamLength'), width: 1, align: 'right' },
      { title: t('techPack.ease'), width: 1.2, align: 'right' },
    ],
    rows: pack.seams.filter((seam) => !seam.closure).map((seam, i) => [
      `S${i + 1}`,
      side(seam.a),
      side(seam.b),
      cm(seam.length),
      seam.ease === null ? '–' : seam.ease[0] === seam.ease[1] ? cm(seam.ease[0]) : t('techPack.range', { from: cm(seam.ease[0]), to: cm(seam.ease[1]) }),
    ]),
  });

  for (const [text, pieces] of [['techPack.stitchedOn', pack.stitchedOn], ['techPack.inSeam', pack.inSeam]] as const) {
    if (pieces.length > 0) blocks.push({ kind: 'text', text: t(text, { pieces: pieces.join(', ') }) });
  }

  // A button front is not a seam: a sample room that sewed it would close the garment.
  const closures = pack.seams.filter((seam) => seam.closure);
  if (closures.length > 0) {
    blocks.push({ kind: 'heading', level: 2, text: t('techPack.closures') });
    blocks.push({
      kind: 'table',
      columns: [
        { title: t('techPack.sideA'), width: 2.8 },
        { title: t('techPack.sideB'), width: 2.8 },
        { title: t('techPack.seamLength'), width: 1, align: 'right' },
      ],
      rows: closures.map((seam) => [side(seam.a), side(seam.b), cm(seam.length)]),
    });
  }

  return {
    title: pack.name,
    subtitle: t('techPack.subtitle', { size: own }),
    page: (page, pages) => t('techPack.page', { page, pages }),
    blocks,
  };
}

/** "1 cm · Hem 2 cm": the width that most edges have, then the others by their names. */
export function allowances(piece: Pick<TechPackPiece, 'edges'>, texts: Texts): string {
  const { t, key, number } = texts;
  const cm = (mm: number) => number(mm / 10, 1);
  const counts = new Map<number, number>();
  for (const edge of piece.edges) counts.set(edge.allowance, (counts.get(edge.allowance) ?? 0) + 1);
  const usual = [...counts].sort((a, b) => b[1] - a[1] || a[0] - b[0])[0]?.[0];
  if (usual === undefined) return '–';
  const others = piece.edges.filter((edge) => edge.allowance !== usual).map((edge) => t('techPack.edgeAllowance', { edge: key(`designEdge.${edge.edge}`), value: cm(edge.allowance) }));
  return [t('techPack.cmValue', { value: cm(usual) }), ...unique(others)].join(' · ');
}
