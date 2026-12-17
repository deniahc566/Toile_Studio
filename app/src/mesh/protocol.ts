// The messages between the app (worker-runner.ts) and the mesh worker (mesh-worker.ts).
// The worker meshes one piece at a time, in the order the requests come.

export type MeshRequest =
  /** The first message: the compiled engine module (the page downloaded it once). */
  | { type: 'init'; module: WebAssembly.Module }
  /** `input` is a MeshJob.input (transferred). */
  | { type: 'mesh'; id: number; input: Float64Array };

export type MeshResponse =
  /** The mesh bytes for Engine.acceptMesh (transferred). */
  | { type: 'mesh'; id: number; bytes: Uint8Array }
  /** The piece cannot be meshed: `error` is the key of the message for the user (ticket 39). `crashed`: the module stopped (a Rust panic); the worker cannot mesh again. */
  | { type: 'error'; id: number; error: string; crashed: boolean }
  /** The module did not start in the worker. */
  | { type: 'failed'; error: string };
