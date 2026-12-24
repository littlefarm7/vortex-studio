import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { continueRender, delayRender, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { report } from "./layers";
import type { Of, Plan, Scene } from "./types";

const LIBS = { three: ["base", "three"], canvas: ["base"], d3: ["base"], anime: ["base", "anime"], shader: [] } as const;
const FACES = [
  { family: "display", file: "display", weight: "400" },
  { family: "sans", file: "sans", weight: "100 900" },
  { family: "serifada", file: "serif", weight: "200 900" },
];
/** Um código que não termina não pode prender a renderização. */
const PATIENCE = 20_000;

const cache = new Map<string, Promise<ArrayBuffer>>();
function load(path: string): Promise<ArrayBuffer> {
  let found = cache.get(path);
  if (!found) {
    found = fetch(staticFile(path)).then((r) => {
      if (!r.ok) throw new Error(`${path}: ${r.status}`);
      return r.arrayBuffer();
    });
    cache.set(path, found);
  }
  return found;
}

const encoded = new Map<string, Promise<string>>();
/** Um SVG mostrado como imagem não enxerga as fontes da página: vão dentro dele as que ele usa. */
async function embed(svg: string): Promise<string> {
  const used = FACES.filter((f) => svg.includes(f.family)).map((f) => {
    let face = encoded.get(f.family);
    if (!face) {
      face = load(`fontes/${f.file}.woff2`).then((buffer) => {
        const bytes = new Uint8Array(buffer);
        let binary = "";
        for (let i = 0; i < bytes.length; i += 8192) binary += String.fromCharCode(...bytes.subarray(i, i + 8192));
        return `@font-face{font-family:${f.family};font-weight:${f.weight};src:url(data:font/woff2;base64,${btoa(binary)})}`;
      });
      encoded.set(f.family, face);
    }
    return face;
  });
  const style = `<style>${(await Promise.all(used)).join("")}</style>`;
  return svg.replace(">", () => `>${style}`);
}

type Answer = { image?: ImageBitmap | string; error?: string; unstable?: boolean };

/** Conversa com o iframe isolado onde o código da cena roda. */
class Box {
  private frame = document.createElement("iframe");
  private waiting = new Map<number, (a: Answer) => void>();
  private next = 1;
  private ready: Promise<void>;
  private open!: () => void;

  constructor() {
    // Sem allow-same-origin: o código não alcança esta página, arquivos nem a rede.
    this.frame.setAttribute("sandbox", "allow-scripts");
    this.frame.style.cssText = "position:absolute;left:0;top:0;width:10px;height:10px;border:0;opacity:0;pointer-events:none";
    this.ready = new Promise((r) => (this.open = r));
    addEventListener("message", this.hear);
    this.frame.src = staticFile("caixa.html");
    document.body.append(this.frame);
  }

  private hear = ({ source, data }: MessageEvent) => {
    if (source !== this.frame.contentWindow) return;
    if (data.ready) return this.open();
    this.waiting.get(data.id)?.(data);
    this.waiting.delete(data.id);
  };

  async ask(message: object): Promise<Answer> {
    await this.ready;
    const id = this.next++;
    return new Promise((resolve) => {
      const timer = setTimeout(() => resolve({ error: "demorou mais de 20 segundos para desenhar um quadro." }), PATIENCE);
      this.waiting.set(id, (a) => {
        clearTimeout(timer);
        resolve(a);
      });
      this.frame.contentWindow?.postMessage({ ...message, id }, "*");
    });
  }

  close() {
    removeEventListener("message", this.hear);
    this.frame.remove();
    for (const done of this.waiting.values()) done({});
  }
}

export function CodeView({ layer, scene, index, plan }: { layer: Of<"code">; scene: Scene; index: number; plan: Plan }) {
  const frame = useCurrentFrame();
  const { fps, width: full, height: tall } = useVideoConfig();
  const width = Math.max(1, Math.round((full * layer.w) / 100));
  const height = Math.max(1, Math.round((tall * layer.h) / 100));
  const canvas = useRef<HTMLCanvasElement>(null);
  const picture = useRef<HTMLImageElement>(null);
  const box = useRef<Box | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "broken">("loading");
  const [starting] = useState(() => delayRender("código", { timeoutInMilliseconds: 60_000 }));
  const vector = layer.tech === "d3" || layer.tech === "anime";
  const broken = (why: string) => {
    report(scene.number, `A camada ${index + 1}, em ${layer.tech}, não foi desenhada: ${why}`);
    setState("broken");
  };

  useEffect(() => {
    const own = new Box();
    box.current = own;
    let gone = false;
    void (async () => {
      const text = new TextDecoder();
      const libs = await Promise.all(LIBS[layer.tech].map(async (l) => text.decode(await load(`lib/${l}.js`))));
      const fonts = await Promise.all(FACES.map(async (f) => ({ family: f.family, weight: f.weight, bytes: await load(`fontes/${f.file}.woff2`) })));
      const images = await Promise.all(layer.images.map(async (src) => createImageBitmap(new Blob([await load(src)]))));
      const duration = (layer.end ?? scene.duration) - layer.start;
      const job = {
        tech: layer.tech, code: layer.code, width, height, ratio: devicePixelRatio, duration, fps, libs, fonts, images,
        colors: layer.colors, check: plan.check === true,
      };
      const { error, unstable } = await own.ask({ job });
      if (gone) return;
      if (error) return broken(error);
      if (unstable) {
        report(scene.number, `A camada ${index + 1}, em ${layer.tech}, muda conforme a ordem dos quadros e vai tremer no vídeo. Calcule tudo a partir de t e faça os sorteios no preparo, com random(1).`);
      }
      setState("ready");
    })()
      .catch((e) => !gone && broken(String(e)))
      .finally(() => continueRender(starting));
    return () => {
      gone = true;
      own.close();
      continueRender(starting);
    };
  }, []);

  useLayoutEffect(() => {
    if (state !== "ready") return;
    const handle = delayRender("quadro em código");
    let stale = false;
    void (async () => {
      const { image, error } = (await box.current?.ask({ t: frame / fps })) ?? {};
      if (stale) return;
      if (error) return broken(error);
      if (typeof image === "string" && picture.current) {
        // Como imagem, o navegador não executa scripts nem busca arquivos externos.
        picture.current.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(await embed(image))}`;
        await picture.current.decode();
      } else if (image instanceof ImageBitmap && canvas.current) {
        const c = canvas.current;
        c.width = image.width;
        c.height = image.height;
        c.getContext("bitmaprenderer")?.transferFromImageBitmap(image);
      }
    })()
      .catch((e) => !stale && broken(String(e)))
      .finally(() => continueRender(handle));
    return () => {
      stale = true;
      continueRender(handle);
    };
  }, [frame, state]);

  if (state !== "ready") return null;
  const style = { position: "absolute", left: `${layer.x}%`, top: `${layer.y}%`, width: `${layer.w}%`, height: `${layer.h}%` } as const;
  return vector ? <img ref={picture} style={style} /> : <canvas ref={canvas} style={style} />;
}
