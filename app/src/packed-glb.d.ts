// `?packed` on a .glb import (vite/packed-glb-plugin.ts): the URL of the mesh, packed and gzipped.
declare module '*.glb?packed' {
  const url: string;
  export default url;
}
