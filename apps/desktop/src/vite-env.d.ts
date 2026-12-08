/// <reference types="vite/client" />

// shortcut: cal-heatmap's package "exports" hides its own typings; declare only what we call. Drop once upstream maps "types".
declare module "cal-heatmap" {
  export default class CalHeatmap {
    paint(options: Record<string, unknown>): Promise<unknown>;
    destroy(): Promise<unknown>;
  }
}
