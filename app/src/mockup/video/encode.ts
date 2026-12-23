// Frames to a video file (v2 ticket 10) with WebCodecs: each frame has its own time, so a slow
// device makes a smooth video, only later. MP4 with H.264 where the browser can encode it (Safari
// 16.4+, Chrome with a H.264 encoder), else WebM with VP9 or VP8. MediaRecorder is not used: it
// records in real time, so a slow device drops frames.
import { muxMp4, type VideoSample } from './mp4.js';
import { muxWebm } from './webm.js';

export interface VideoFormat {
  codec: string;
  container: 'mp4' | 'webm';
  mime: 'video/mp4' | 'video/webm';
}

const mp4 = (codec: string): VideoFormat => ({ codec, container: 'mp4', mime: 'video/mp4' });
const webm = (codec: string): VideoFormat => ({ codec, container: 'webm', mime: 'video/webm' });
/** The best first. H.264 High, Main, Constrained Baseline, level 4.0 (1080 × 1080 at 30 fps). */
export const VIDEO_FORMATS: readonly VideoFormat[] = [mp4('avc1.640028'), mp4('avc1.4d0028'), mp4('avc1.42e028'), webm('vp09.00.40.08'), webm('vp8')];

export interface VideoSize {
  width: number;
  height: number;
  fps: number;
}

export function encoderConfig(format: VideoFormat, { width, height, fps }: VideoSize): VideoEncoderConfig {
  return {
    codec: format.codec,
    width,
    height,
    framerate: fps,
    // 0.23 bit per pixel: 8 Mbit/s at 1080 × 1080.
    bitrate: Math.round(width * height * fps * 0.23),
    latencyMode: 'quality',
    ...(format.container === 'mp4' ? { avc: { format: 'avc' as const } } : {}),
  };
}

/** The best format that this browser can encode at `size`, or null. */
export async function videoFormat(size: VideoSize): Promise<VideoFormat | null> {
  if (typeof VideoEncoder === 'undefined' || typeof VideoFrame === 'undefined') return null;
  for (const format of VIDEO_FORMATS) {
    try {
      if ((await VideoEncoder.isConfigSupported(encoderConfig(format, size))).supported) return format;
    } catch {
      // A browser that does not know the codec string.
    }
  }
  return null;
}

/**
 * Encodes `count` frames; `frame(i)` draws frame i on the canvas that it returns. Throws the
 * signal's reason when it aborts, and the encoder's error.
 */
export async function encodeVideo(
  format: VideoFormat,
  size: VideoSize,
  count: number,
  frame: (index: number) => Promise<CanvasImageSource>,
  signal: AbortSignal,
): Promise<Blob> {
  const samples: VideoSample[] = [];
  let decoder: VideoDecoderConfig | undefined;
  let failure: Error | null = null;
  const encoder = new VideoEncoder({
    output: (chunk, metadata) => {
      const data = new Uint8Array(chunk.byteLength);
      chunk.copyTo(data);
      samples.push({ data, key: chunk.type === 'key', frame: Math.round((chunk.timestamp * size.fps) / 1e6) });
      decoder = metadata?.decoderConfig ?? decoder;
    },
    error: (error) => (failure = error),
  });
  const check = () => {
    signal.throwIfAborted();
    if (failure) throw failure;
  };
  try {
    encoder.configure(encoderConfig(format, size));
    for (let i = 0; i < count; i++) {
      const source = await frame(i);
      check();
      const video = new VideoFrame(source, { timestamp: Math.round((i * 1e6) / size.fps), duration: Math.round(1e6 / size.fps), alpha: 'discard' });
      // A key frame each second, to seek.
      encoder.encode(video, { keyFrame: i % size.fps === 0 });
      video.close();
      // Do not let frames pile up in the encoder.
      while (encoder.encodeQueueSize > 4) {
        await new Promise((resolve) => setTimeout(resolve, 5));
        check();
      }
    }
    await encoder.flush();
    check();
  } finally {
    if (encoder.state !== 'closed') encoder.close();
  }
  return new Blob([mux(format, size, samples, decoder)], { type: format.mime });
}

function mux(format: VideoFormat, size: VideoSize, samples: VideoSample[], decoder: VideoDecoderConfig | undefined): Uint8Array<ArrayBuffer> {
  if (format.container === 'webm') return muxWebm({ ...size, samples, codecId: format.codec === 'vp8' ? 'V_VP8' : 'V_VP9' });
  const description = decoder?.description;
  if (!description) throw new Error('The H.264 encoder gave no configuration (avcC).');
  const bytes = ArrayBuffer.isView(description)
    ? new Uint8Array(description.buffer, description.byteOffset, description.byteLength)
    : new Uint8Array(description);
  return muxMp4({ ...size, samples, description: bytes, colorSpace: decoder?.colorSpace });
}
