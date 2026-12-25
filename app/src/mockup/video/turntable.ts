// Export › Video (v2 ticket 10): one turn around the draped garment, 6 s at 30 frames a second.
import type { Progress } from '../images.js';
import { TURN_FPS, mockupFileName, turnYaws } from '../plan.js';
import { Clock } from '../clock.js';
import { MockupError, framingOf, keepDrape, paint, renderShot, waitForRest, type FinalLook, type MockupHost, type MockupShot } from '../render.js';
import { encodeVideo, videoFormat } from './encode.js';

export interface VideoChoice {
  avatar: boolean;
  /** sRGB bytes (a video has no transparency). */
  background: [number, number, number];
  /** Width and height, px. */
  size: number;
  /** Final pictures (v2 ticket 32), or null: quick ones. */
  final: FinalLook | null;
}

/**
 * Waits for the cloth, then draws and encodes each frame of the turn, on `canvas` (the dialog
 * shows it: the user sees the turn as it is made). Returns the video file.
 */
export async function makeVideo(
  host: MockupHost,
  choice: VideoChoice,
  project: string,
  canvas: HTMLCanvasElement,
  signal: AbortSignal,
  onprogress: (progress: Progress) => void,
): Promise<File> {
  const size = { width: choice.size, height: choice.size, fps: TURN_FPS };
  const format = await videoFormat(size);
  if (!format) throw new MockupError('video.unsupported');
  onprogress({ phase: 'waiting' });
  await waitForRest(host, signal);
  const yaws = turnYaws();
  onprogress({ phase: 'working', done: 0, total: yaws.length });
  const framing = await framingOf(host, choice.avatar, yaws, signal);
  let clock = new Clock();
  try {
    if (choice.final) {
      // No time for this part: how long the cloth takes to come to rest is not known.
      if (!(await keepDrape(host, choice.final.fine, signal, (part) => onprogress({ phase: 'fine', part })))) onprogress({ phase: 'coarse' });
      clock = new Clock();
    }
    const blob = await encodeVideo(
      format,
      size,
      yaws.length,
      async (i) => {
        const shot: MockupShot = { size: choice.size, yaw: yaws[i], framing, avatar: choice.avatar, background: choice.background, colorway: null, final: choice.final };
        const pixels = await renderShot(host, shot, signal, (sample) => {
          const part = sample / choice.final!.samples;
          onprogress({ phase: 'working', done: i, total: yaws.length, part, secondsLeft: clock.left((i + part) / yaws.length) });
        });
        paint(canvas, pixels, choice.size);
        onprogress({ phase: 'working', done: i + 1, total: yaws.length, secondsLeft: choice.final ? clock.left((i + 1) / yaws.length) : undefined });
        return canvas;
      },
      signal,
    );
    return new File([blob], mockupFileName(project, ['360'], format.container), { type: format.mime });
  } finally {
    host.canvas()?.endMockups();
  }
}
