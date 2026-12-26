// Export › mockup images and 360° video (v2 ticket 10) without a GPU or an encoder: the plan of a
// set, the wait for the cloth, the images from a fake canvas, the zip, the share sheet, and the
// video files' structure. The pictures themselves are checked in the browser (browser-test-mockup.mjs).
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ColorwaySnapshot, Engine } from '../generated/toile_web.js';
import { makeImages, type Progress } from '../mockup/images.js';
import { colorBytes, imagePlans, mockupFileName, turnYaws } from '../mockup/plan.js';
import { MockupError, renderShot, waitForRest, type MockupHost, type StillCanvas } from '../mockup/render.js';
import { canShare, downloadFiles, shareFiles } from '../mockup/save.js';
import { VIDEO_FORMATS, encodeVideo, videoFormat } from '../mockup/video/encode.js';
import { muxMp4, type VideoSample } from '../mockup/video/mp4.js';
import { muxWebm } from '../mockup/video/webm.js';
import { crc32, zip } from '../mockup/zip.js';
import type { SimulationState } from '../viewport/simulation.svelte.js';

const signal = () => new AbortController().signal;

const colorways: ColorwaySnapshot[] = [
  { id: 1, name: 'Ecru', active: true, pieces: [{ piece: 7 }] },
  { id: 2, name: 'Navy', active: false, pieces: [{ piece: 7, fabric: 3 }] },
];

/** A canvas that records the images it is asked to draw; each needs two polls. */
function fakeCanvas() {
  const drawn: { size: number; view: number[]; avatar: boolean; background: number[] | null; colorway: number[] | null }[] = [];
  const freed: number[] = [];
  const ends: number[] = [];
  const canvas: StillCanvas = {
    hasCloth: true,
    clothSync: () => 'current',
    readClothPositions: async () => new Float32Array(8),
    mockupFraming: () => Float64Array.of(0, 1, 0, 4),
    renderMockup(size, view, avatar, background, colorway) {
      const n = drawn.push({ size, view: [...view], avatar, background: background && [...background], colorway: colorway && [...colorway] });
      let polls = 0;
      return { poll: () => (++polls < 2 ? undefined : new Uint8Array(4)), free: () => freed.push(n) };
    },
    endMockups: () => ends.push(drawn.length),
    studioSupported: false,
    studioDrape: async () => true,
    renderFinal: () => ({ poll: () => new Uint8Array(4), free: () => {} }),
    fineNeedsWorker: false,
    startFine: () => 0,
    stepFine: () => Float64Array.of(1, 1),
    keepFine: async () => true,
    dropFine: () => {},
  };
  return { canvas, drawn, freed, ends };
}

function host(canvas: StillCanvas, states: SimulationState[] = ['rest']) {
  const played = vi.fn();
  let at = 0;
  const value: MockupHost = {
    canvas: () => canvas,
    engine: () => ({}) as Engine,
    imagesReady: () => true,
    simulation: {
      get state() {
        return states[Math.min(at++, states.length - 1)];
      },
      errorKey: null,
      play: played,
    },
  };
  return { value, played };
}

describe('the plan of a set', () => {
  it('a turn is 180 frames of 2 degrees, and loops', () => {
    const yaws = turnYaws();
    expect(yaws).toHaveLength(180);
    expect([yaws[0], yaws[1], yaws[179]]).toEqual([0, 2, 358]);
  });

  it('three views in each colorway, or in the look of the view', () => {
    expect(imagePlans(colorways, true).map((p) => `${p.colorway?.name} ${p.view}`)).toEqual(['Ecru front', 'Ecru back', 'Ecru side', 'Navy front', 'Navy back', 'Navy side']);
    expect(imagePlans(colorways, false).map((p) => p.colorway)).toEqual([null, null, null]);
    expect(imagePlans(colorways.slice(0, 1), true)).toHaveLength(3);
  });

  it('makes safe file names', () => {
    expect(mockupFileName('Áo thun / hè', ['Xanh: đậm', 'Mặt trước'], 'png')).toBe('Áo thun - hè - Xanh- đậm - Mặt trước.png');
    expect(mockupFileName('', ['', '360'], 'mp4')).toBe('Untitled - 360.mp4');
  });

  it('reads the colors that a browser computes', () => {
    expect(colorBytes('rgb(245, 240, 230)')).toEqual([245, 240, 230]);
    expect(colorBytes('rgba(1.4 2 3 / 0.5)')).toEqual([1, 2, 3]);
    expect(colorBytes('#F5f0E6')).toEqual([245, 240, 230]);
    expect(() => colorBytes('ecru')).toThrow();
  });
});

describe('the wait for the cloth', () => {
  it('starts a cloth that does not run, and resolves when it rests', async () => {
    const { value, played } = host(fakeCanvas().canvas, ['off', 'off', 'running', 'running', 'rest']);
    await waitForRest(value, signal(), 1);
    expect(played).toHaveBeenCalled();
  });

  it('gives the text of a cloth that cannot run', async () => {
    const { value } = host(fakeCanvas().canvas, ['running']);
    (value.simulation as { errorKey: string }).errorKey = 'sim.failed';
    await expect(waitForRest(value, signal(), 1)).rejects.toEqual(new MockupError('sim.failed' as never));
  });

  it('does not take the inner garment alone while it drapes first (v2 ticket 34)', async () => {
    const { value } = host(fakeCanvas().canvas, ['rest']);
    const simulation = value.simulation as { under: string | null };
    simulation.under = 'Tee';
    let done = false;
    const wait = waitForRest(value, signal(), 1).then(() => (done = true));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(done).toBe(false);
    simulation.under = null;
    await wait;
  });

  it('gives a text when the inner garment does not drape (v2 ticket 34)', async () => {
    const { value } = host(fakeCanvas().canvas, ['waiting']);
    (value.simulation as { underFailed: string | null }).underFailed = 'Tee';
    await expect(waitForRest(value, signal(), 1)).rejects.toEqual(new MockupError('mockup.underFailed' as never));
  });

  it('stops when the user cancels', async () => {
    const { value } = host(fakeCanvas().canvas, ['running']);
    const run = new AbortController();
    const wait = waitForRest(value, run.signal, 1);
    setTimeout(() => run.abort(), 10);
    await expect(wait).rejects.toHaveProperty('name', 'AbortError');
  });
});

describe('the images', () => {
  const request = { project: 'Tee', colorways, choice: { avatar: false, background: null, size: 512, allColorways: true, final: null }, viewNames: { front: 'Front', back: 'Back', side: 'Side' } };
  const encode = async () => new Blob(['png'], { type: 'image/png' });

  it('draws each view in each colorway, then frees the GPU memory', async () => {
    const { canvas, drawn, freed, ends } = fakeCanvas();
    const progress: Progress[] = [];
    const images = await makeImages(host(canvas).value, request, signal(), (p) => progress.push(p), encode);
    expect(images.map((i) => i.file.name)).toEqual([
      'Tee - Ecru - Front.png',
      'Tee - Ecru - Back.png',
      'Tee - Ecru - Side.png',
      'Tee - Navy - Front.png',
      'Tee - Navy - Back.png',
      'Tee - Navy - Side.png',
    ]);
    // The active colorway is the view's own look; the other one is given piece by piece.
    expect(drawn[0]).toEqual({ size: 512, view: [0, 1, 0, 4, 0], avatar: false, background: null, colorway: null });
    expect(drawn[4]).toEqual({ size: 512, view: [0, 1, 0, 4, 180], avatar: false, background: null, colorway: [7, 3, -1] });
    expect(freed).toEqual([1, 2, 3, 4, 5, 6]);
    expect(ends).toEqual([6]);
    expect(progress.at(0)).toEqual({ phase: 'waiting' });
    expect(progress.at(-1)).toEqual({ phase: 'working', done: 6, total: 6 });
  });

  it('has no colorway in the names of a project with one', async () => {
    const images = await makeImages(host(fakeCanvas().canvas).value, { ...request, colorways: [] }, signal(), () => {}, encode);
    expect(images.map((i) => i.file.name)).toEqual(['Tee - Front.png', 'Tee - Back.png', 'Tee - Side.png']);
  });

  it('frees the read of an image and the GPU memory when the user cancels', async () => {
    const { canvas, freed, ends } = fakeCanvas();
    const run = new AbortController();
    const made = makeImages(host(canvas).value, request, run.signal, (p) => p.phase === 'working' && p.done === 1 && run.abort(), encode);
    await expect(made).rejects.toHaveProperty('name', 'AbortError');
    expect(freed).toHaveLength(1);
    expect(ends).toHaveLength(1);
    await expect(renderShot(host(canvas).value, { size: 1, yaw: 0, framing: new Float64Array(4), avatar: true, background: [1, 2, 3], colorway: null, final: null }, run.signal)).rejects.toHaveProperty('name', 'AbortError');
  });
});

describe('the zip', () => {
  it('stores the files with their CRC-32, and gives two files of one name two names', () => {
    expect(crc32(new TextEncoder().encode('123456789'))).toBe(0xcbf43926);
    const data = new TextEncoder().encode('hello');
    const bytes = Buffer.concat(zip([{ name: 'é.png', data }, { name: 'é.png', data }], new Date(2026, 11, 22, 10, 30, 0)));
    expect(bytes.readUInt32LE(0)).toBe(0x04034b50);
    expect(bytes.readUInt16LE(6)).toBe(0x0800);
    expect(bytes.readUInt32LE(14)).toBe(crc32(data));
    expect(bytes.toString('utf8', 30, 36)).toBe('é.png');
    expect(bytes.toString('utf8', 36, 41)).toBe('hello');
    expect(bytes.includes(Buffer.from('é 2.png'))).toBe(true);
    // The end record: 2 files, and where their directory is.
    const end = bytes.length - 22;
    expect(bytes.readUInt32LE(end)).toBe(0x06054b50);
    expect(bytes.readUInt16LE(end + 10)).toBe(2);
    expect(bytes.readUInt32LE(bytes.readUInt32LE(end + 16))).toBe(0x02014b50);
  });
});

describe('the share sheet', () => {
  const files = [new File(['a'], 'a.png', { type: 'image/png' }), new File(['b'], 'b.png', { type: 'image/png' })];
  const fakeWindow = (touches: number, share: () => Promise<void> = async () => {}) => {
    const clicked: string[] = [];
    const link = { click: () => clicked.push(link.download), remove: () => {}, download: '', href: '', style: {} };
    const win = {
      navigator: { maxTouchPoints: touches, canShare: () => true, share: vi.fn(share) },
      document: { createElement: () => link, body: { appendChild: () => {} } },
      setTimeout: (run: () => void) => run(),
      URL: { createObjectURL: () => 'blob:x', revokeObjectURL: () => {} },
    } as unknown as Window;
    return { win, clicked };
  };
  afterEach(() => vi.restoreAllMocks());

  it('is for a touch device that can share the files', () => {
    expect(canShare(files, fakeWindow(5).win)).toBe(true);
    expect(canShare(files, fakeWindow(0).win)).toBe(false);
  });

  it('shares all the files at once; a closed sheet is not a failure', async () => {
    const shared = fakeWindow(5);
    expect(await shareFiles(files, 'x.zip', shared.win)).toBe('shared');
    expect(shared.win.navigator.share).toHaveBeenCalledWith({ files });
    const closed = fakeWindow(5, () => Promise.reject(Object.assign(new Error('closed'), { name: 'AbortError' })));
    expect(await shareFiles(files, 'x.zip', closed.win)).toBe('cancelled');
    expect(closed.clicked).toEqual([]);
  });

  it('downloads one file as it is, and several as one zip', async () => {
    vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:x');
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
    const names: string[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
      names.push(this.download);
    });
    await downloadFiles([files[0]], 'x.zip');
    await downloadFiles(files, 'x.zip');
    expect(names).toEqual(['a.png', 'x.zip']);
  });
});

/** The boxes of an MP4: type → contents (the first of each type), through the containers. */
function boxes(bytes: Buffer, found: Record<string, Buffer> = {}): Record<string, Buffer> {
  for (let at = 0; at + 8 <= bytes.length; ) {
    const size = bytes.readUInt32BE(at);
    const type = bytes.toString('latin1', at + 4, at + 8);
    const body = bytes.subarray(at + 8, at + size);
    found[type] ??= body;
    if (['moov', 'trak', 'mdia', 'minf', 'stbl'].includes(type)) boxes(body, found);
    at += size;
  }
  return found;
}

const samples: VideoSample[] = [0, 1, 2, 3].map((frame) => ({ data: new Uint8Array([frame, frame, frame]), key: frame % 2 === 0, frame }));

describe('the video files', () => {
  it('MP4: moov before mdat, the sample tables, and the frames where they say', () => {
    const bytes = Buffer.from(muxMp4({ width: 720, height: 720, fps: 30, samples, description: new Uint8Array([1, 100, 0, 40]), colorSpace: { primaries: 'bt709', transfer: 'bt709', matrix: 'bt709', fullRange: false } }));
    const found = boxes(bytes);
    expect(Object.keys(found)).toEqual(['ftyp', 'moov', 'mvhd', 'trak', 'tkhd', 'mdia', 'mdhd', 'hdlr', 'minf', 'vmhd', 'dinf', 'stbl', 'stsd', 'stts', 'stss', 'stsc', 'stsz', 'stco', 'mdat']);
    // 4 frames of 1000 ticks at 30 000 a second.
    expect([found.mvhd.readUInt32BE(12), found.mvhd.readUInt32BE(16)]).toEqual([30_000, 4000]);
    // Key frames 1 and 3 (from 1).
    expect([found.stss.readUInt32BE(4), found.stss.readUInt32BE(8), found.stss.readUInt32BE(12)]).toEqual([2, 1, 3]);
    expect(found.stsd.includes(Buffer.from('avc1'))).toBe(true);
    expect(found.stsd.includes(Buffer.from('avcC'))).toBe(true);
    expect(found.stsd.includes(Buffer.from('colrnclx'))).toBe(true);
    const data = bytes.readUInt32BE(found.stco.byteOffset - bytes.byteOffset + 8);
    expect([...bytes.subarray(data, data + 6)]).toEqual([0, 0, 0, 1, 1, 1]);
  });

  it('MP4: reordered frames have composition offsets', () => {
    const reordered = [0, 2, 1].map((frame, i) => ({ data: new Uint8Array([frame]), key: i === 0, frame }));
    const found = boxes(Buffer.from(muxMp4({ width: 2, height: 2, fps: 30, samples: reordered, description: new Uint8Array([1]) })));
    expect([found.ctts.readInt32BE(12), found.ctts.readInt32BE(20), found.ctts.readInt32BE(28)]).toEqual([0, 1000, -1000]);
  });

  it('WebM: a cluster from each key frame, and cues that point at them', () => {
    const bytes = Buffer.from(muxWebm({ width: 720, height: 720, fps: 30, codecId: 'V_VP9', samples }));
    expect(bytes.readUInt32BE(0)).toBe(0x1a45dfa3);
    expect(bytes.includes(Buffer.from('webm'))).toBe(true);
    expect(bytes.includes(Buffer.from('V_VP9'))).toBe(true);
    const segment = bytes.indexOf(Buffer.from([0x18, 0x53, 0x80, 0x67])) + 8;
    const positions: number[] = [];
    // CueClusterPosition: ID F1, size 8 (4-byte form), 8 bytes.
    for (let at = segment; (at = bytes.indexOf(Buffer.from([0xf1, 0x10, 0, 0, 8]), at)) >= 0; at += 13) positions.push(Number(bytes.readBigUInt64BE(at + 5)));
    expect(positions).toHaveLength(2);
    for (const position of positions) expect(bytes.readUInt32BE(segment + position)).toBe(0x1f43b675);
  });
});

describe('the encoder', () => {
  afterEach(() => vi.unstubAllGlobals());

  /** A VideoEncoder that makes one byte for each frame. */
  function stub(supports: (codec: string) => boolean) {
    const keys: boolean[] = [];
    class Encoder {
      static isConfigSupported = async (config: VideoEncoderConfig) => ({ supported: supports(config.codec) });
      state = 'unconfigured';
      encodeQueueSize = 0;
      constructor(private init: VideoEncoderInit) {}
      configure() {
        this.state = 'configured';
      }
      encode(frame: { timestamp: number }, { keyFrame }: { keyFrame: boolean }) {
        keys.push(keyFrame);
        const chunk = { byteLength: 1, type: keyFrame ? 'key' : 'delta', timestamp: frame.timestamp, copyTo: (to: Uint8Array) => to.set([1]) };
        this.init.output(chunk as unknown as EncodedVideoChunk, { decoderConfig: { codec: 'x', description: new Uint8Array([1]) } });
      }
      async flush() {}
      close() {
        this.state = 'closed';
      }
    }
    class Frame {
      timestamp: number;
      constructor(_source: unknown, init: { timestamp: number }) {
        this.timestamp = init.timestamp;
      }
      close() {}
    }
    vi.stubGlobal('VideoEncoder', Encoder);
    vi.stubGlobal('VideoFrame', Frame);
    return keys;
  }

  const size = { width: 720, height: 720, fps: 30 };

  it('takes MP4 where the browser encodes H.264, else WebM, else nothing', async () => {
    expect(await videoFormat(size)).toBeNull();
    stub(() => true);
    expect((await videoFormat(size))?.mime).toBe('video/mp4');
    stub((codec) => codec.startsWith('vp'));
    expect((await videoFormat(size))?.codec).toBe('vp09.00.40.08');
    stub(() => false);
    expect(await videoFormat(size)).toBeNull();
  });

  it('encodes every frame with a key frame each second', async () => {
    const keys = stub(() => true);
    const drawn: number[] = [];
    const video = await encodeVideo(VIDEO_FORMATS[0], size, 61, async (i) => (drawn.push(i), {} as CanvasImageSource), signal());
    expect(video.type).toBe('video/mp4');
    expect(drawn).toHaveLength(61);
    expect(keys.flatMap((key, i) => (key ? [i] : []))).toEqual([0, 30, 60]);
  });

  it('does not take the inner garment alone while it drapes first (v2 ticket 34)', async () => {
    const { value } = host(fakeCanvas().canvas, ['rest']);
    const simulation = value.simulation as { under: string | null };
    simulation.under = 'Tee';
    let done = false;
    const wait = waitForRest(value, signal(), 1).then(() => (done = true));
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(done).toBe(false);
    simulation.under = null;
    await wait;
  });

  it('gives a text when the inner garment does not drape (v2 ticket 34)', async () => {
    const { value } = host(fakeCanvas().canvas, ['waiting']);
    (value.simulation as { underFailed: string | null }).underFailed = 'Tee';
    await expect(waitForRest(value, signal(), 1)).rejects.toEqual(new MockupError('mockup.underFailed' as never));
  });

  it('stops when the user cancels', async () => {
    stub(() => true);
    const run = new AbortController();
    const video = encodeVideo(VIDEO_FORMATS[0], size, 10, async (i) => (i === 3 && run.abort(), {} as CanvasImageSource), run.signal);
    await expect(video).rejects.toHaveProperty('name', 'AbortError');
  });
});
