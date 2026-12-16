/** The zoom for the status bar: "145 %", or "8.5 %" below 10 %. */
export function formatZoom(zoom: number): string {
  const percent = zoom * 100;
  return `${percent < 10 ? percent.toFixed(1) : Math.round(percent).toString()} %`;
}
