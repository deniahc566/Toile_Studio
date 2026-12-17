// A canvas that draws with WebGL2 (ticket 40) has its own context, and the browser can take it away
// (GPU reset, too many contexts, memory pressure). A lost WebGPU device goes to GpuStore instead.

/** Calls `lost` once if the canvas's WebGL2 context is lost. Returns a function that stops listening. */
export function onContextLost(element: HTMLCanvasElement, lost: () => void): () => void {
  const listener = () => {
    element.removeEventListener('webglcontextlost', listener);
    lost();
  };
  element.addEventListener('webglcontextlost', listener);
  return () => element.removeEventListener('webglcontextlost', listener);
}
