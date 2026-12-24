// Espelha production/engine/src/plan.rs. Posições e tamanhos são em % do quadro,
// para que o mesmo plano sirva em 16:9 e 9:16.

export type Enter = "none" | "fade" | "rise" | "wipe";

interface Base {
  start: number;
  /** Nulo: até o fim da cena. */
  end: number | null;
  enter: Enter;
  opacity: number;
}

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type Layer = Base &
  (
    | { type: "fill"; color: string; color2: string | null; angle: number; glow: string | null }
    | (Box & { type: "image"; src: string; fit: "cover" | "contain"; motion: Motion })
    | (Box & { type: "video"; src: string; fit: "cover" | "contain"; from: number })
    | (Box & {
        type: "text";
        text: string;
        size: number;
        color: string;
        font: FontName;
        align: "left" | "center" | "right";
        reveal: "block" | "words" | "typing";
      })
    | (Box & { type: "shape"; shape: "rect" | "ellipse" | "line"; color: string; color2: string | null; angle: number; thickness: number; radius: number })
    | (Box & { type: "svg"; markup: string })
    | (Box & {
        type: "code";
        tech: "three" | "canvas" | "d3" | "anime" | "shader";
        code: string;
        images: string[];
        colors: { background: string; text: string; accent: string };
      })
    | {
        type: "map";
        center: [number, number];
        zoom: number;
        to_center: [number, number] | null;
        to_zoom: number | null;
        highlight: string[];
        labels: boolean;
        routes: [number, number][][];
        points: { at: [number, number]; label: string }[];
        land: string;
        water: string;
        accent: string;
        text: string;
      }
    | (Box & { type: "chart"; kind: "bar" | "line"; data: { label: string; value: number }[]; unit: string; color: string; text: string })
    | (Box & { type: "counter"; from: number; to: number; prefix: string; suffix: string; decimals: number; size: number; color: string; font: FontName })
  );

export type Motion = "none" | "zoom_in" | "zoom_out" | "pan_left" | "pan_right" | "pan_up" | "pan_down";
export type FontName = "display" | "sans" | "serif";

export interface Scene {
  number: number;
  duration: number;
  transition: "cut" | "fade" | "wipe" | "slide";
  layers: Layer[];
  captions: { start: number; end: number; text: string }[];
}

export interface Plan {
  width: number;
  height: number;
  fps: number;
  background: string;
  caption_color: string;
  caption_background: string;
  scenes: Scene[];
  /** Só nas prévias: confere se cada código desenha o mesmo quadro duas vezes. */
  check?: boolean;
}

export type Of<T extends Layer["type"]> = Extract<Layer, { type: T }>;
