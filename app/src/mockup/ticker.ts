// A clock for an export in a hidden tab (render.ts, `turn`): each message is a wait in ms and a
// port to answer on.
self.onmessage = ({ data, ports }: MessageEvent<number>) => {
  setTimeout(() => ports[0].postMessage(null), data);
};
