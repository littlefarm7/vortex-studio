import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { AbsoluteFill, continueRender, delayRender, Img, interpolate, OffthreadVideo, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { CodeView } from "./Code";
import { MapView } from "./Map";
import type { FontName, Layer, Of, Plan, Scene } from "./types";
import { CLAMP, EASE } from "./Video";

export const FONTS: Record<FontName, { family: string; weight: number; line: number }> = {
  display: { family: "'Anton'", weight: 400, line: 1.12 },
  sans: { family: "'Archivo Variable'", weight: 650, line: 1.2 },
  serif: { family: "'Source Serif 4 Variable'", weight: 600, line: 1.2 },
};

/** Problema visto ao desenhar. O aplicativo lê estas linhas e avisa o usuário. */
export function report(scene: number, message: string) {
  console.log(`VORTEX_ISSUE ${JSON.stringify({ scene, message })}`);
}

const ENTER = 0.6;

export function LayerView({ layer, scene, index, plan }: { layer: Layer; scene: Scene; index: number; plan: Plan }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = layer.enter === "none" ? 1 : interpolate(frame, [0, ENTER * fps], [0, 1], { ...CLAMP, easing: EASE });
  const enter: CSSProperties = {
    none: {},
    fade: { opacity: t },
    rise: { opacity: t, translate: `0 ${(1 - t) * 6}%` },
    wipe: { clipPath: `inset(0 ${(1 - t) * 100}% 0 0)` },
  }[layer.enter];
  return (
    <AbsoluteFill style={{ opacity: layer.opacity }}>
      <AbsoluteFill style={enter}>{draw(layer, scene, index, plan)}</AbsoluteFill>
    </AbsoluteFill>
  );
}

function draw(layer: Layer, scene: Scene, index: number, plan: Plan): ReactNode {
  switch (layer.type) {
    case "fill":
      return (
        <AbsoluteFill style={{ background: paint(layer) }}>
          {layer.glow && (
            <AbsoluteFill style={{ background: `radial-gradient(ellipse 62% 62% at 50% 48%, ${layer.glow}cc 0%, ${layer.glow}40 45%, ${layer.glow}00 100%)` }} />
          )}
        </AbsoluteFill>
      );
    case "image":
      return <ImageView layer={layer} scene={scene} />;
    case "video":
      return <VideoView layer={layer} />;
    case "text":
      return <TextView layer={layer} scene={scene} />;
    case "shape":
      return <ShapeView layer={layer} />;
    case "svg":
      return <SvgView layer={layer} scene={scene} index={index} />;
    case "code":
      return <CodeView layer={layer} scene={scene} index={index} plan={plan} />;
    case "map":
      return <MapView layer={layer} duration={scene.duration} />;
    case "chart":
      return <ChartView layer={layer} />;
    case "counter":
      return <CounterView layer={layer} scene={scene} />;
  }
}

const paint = (l: { color: string; color2: string | null; angle: number }) =>
  l.color2 ? `linear-gradient(${l.angle}deg, ${l.color}, ${l.color2})` : l.color;

const box = (l: { x: number; y: number; w: number; h: number }): CSSProperties => ({
  position: "absolute", left: `${l.x}%`, top: `${l.y}%`, width: `${l.w}%`, height: `${l.h}%`,
});

function ImageView({ layer, scene }: { layer: Of<"image">; scene: Scene }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = interpolate(frame, [0, scene.duration * fps], [0, 1], CLAMP);
  const at = (a: number, b: number) => a + (b - a) * t;
  const motion: CSSProperties = {
    none: {},
    zoom_in: { scale: String(at(1, 1.12)) },
    zoom_out: { scale: String(at(1.12, 1)) },
    pan_left: { scale: "1.12", translate: `${at(5, -5)}% 0` },
    pan_right: { scale: "1.12", translate: `${at(-5, 5)}% 0` },
    pan_up: { scale: "1.12", translate: `0 ${at(5, -5)}%` },
    pan_down: { scale: "1.12", translate: `0 ${at(-5, 5)}%` },
  }[layer.motion];
  return (
    <div style={{ ...box(layer), overflow: "hidden" }}>
      <Img src={staticFile(layer.src)} style={{ width: "100%", height: "100%", objectFit: layer.fit, ...motion }} />
    </div>
  );
}

function VideoView({ layer }: { layer: Of<"video"> }) {
  const { fps } = useVideoConfig();
  return (
    <div style={{ ...box(layer), overflow: "hidden" }}>
      <OffthreadVideo
        muted
        src={staticFile(layer.src)}
        trimBefore={Math.round(layer.from * fps)}
        style={{ width: "100%", height: "100%", objectFit: layer.fit }}
      />
    </div>
  );
}

/** Diminui o texto até caber na caixa; abaixo de 55% do tamanho pedido, avisa. */
function useFit(size: number, text: string, scene: number) {
  const outer = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const warned = useRef(false);
  useLayoutEffect(() => {
    const a = outer.current;
    const b = inner.current;
    if (!a || !b) return;
    const fits = () => b.scrollWidth <= a.clientWidth + 1 && b.scrollHeight <= a.clientHeight + 1;
    let scale = 1;
    b.style.fontSize = `${size}px`;
    while (!fits() && scale > 0.55) {
      scale -= 0.05;
      b.style.fontSize = `${size * scale}px`;
    }
    if (!fits() && !warned.current) {
      warned.current = true;
      report(scene, `O texto "${text.slice(0, 40)}" não cabe na área e sai cortado.`);
    }
  });
  return { outer, inner };
}

function TextView({ layer, scene }: { layer: Of<"text">; scene: Scene }) {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const font = FONTS[layer.font];
  const size = (Math.min(width, height) * layer.size) / 100;
  const { outer, inner } = useFit(size, layer.text, scene.number);
  // Todas as palavras ocupam lugar desde o início, para o texto não se mover.
  const words = layer.text.split(/(\s+)/);
  const typed = Math.floor((frame / fps) * 22);
  let count = 0;
  return (
    <div ref={outer} style={{ ...box(layer), display: "flex", alignItems: "center", overflow: "hidden" }}>
      <div
        ref={inner}
        style={{
          width: "100%", textAlign: layer.align, color: layer.color, fontFamily: font.family, fontWeight: font.weight,
          lineHeight: font.line, whiteSpace: "pre-wrap", overflowWrap: "break-word",
        }}
      >
        {layer.reveal === "block" && layer.text}
        {layer.reveal === "typing" && (
          <>
            {layer.text.slice(0, typed)}
            <span style={{ opacity: 0 }}>{layer.text.slice(typed)}</span>
          </>
        )}
        {layer.reveal === "words" &&
          words.map((word, i) => {
            if (!word.trim()) return word;
            const delay = count++ * 0.09 * fps;
            const t = interpolate(frame, [delay, delay + 0.4 * fps], [0, 1], { ...CLAMP, easing: EASE });
            return <span key={i} style={{ display: "inline-block", opacity: t, translate: `0 ${(1 - t) * 0.35}em` }}>{word}</span>;
          })}
      </div>
    </div>
  );
}

function ShapeView({ layer }: { layer: Of<"shape"> }) {
  const { width, height } = useVideoConfig();
  const thickness = (Math.min(width, height) * layer.thickness) / 100;
  if (layer.shape === "line") {
    return <div style={{ ...box(layer), height: thickness, background: paint(layer) }} />;
  }
  const filled = layer.thickness === 0;
  return (
    <div
      style={{
        ...box(layer),
        borderRadius: layer.shape === "ellipse" ? "50%" : (Math.min(width, height) * layer.radius) / 100,
        background: filled ? paint(layer) : undefined,
        border: filled ? undefined : `${thickness}px solid ${layer.color}`,
      }}
    />
  );
}

/** Dentro de `<img>`, o navegador não executa scripts nem busca arquivos externos. */
function SvgView({ layer, scene, index }: { layer: Of<"svg">; scene: Scene; index: number }) {
  const src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(layer.markup)}`;
  // Um desenho inválido vira aviso; com <Img>, ele interromperia a renderização.
  const [state, setState] = useState<"loading" | "ready" | "broken">("loading");
  const [handle] = useState(() => delayRender("svg"));
  useEffect(() => {
    const image = new Image();
    image.src = src;
    image
      .decode()
      .then(() => setState("ready"))
      .catch(() => {
        report(scene.number, `O desenho SVG da camada ${index + 1} é inválido e não aparece.`);
        setState("broken");
      })
      .finally(() => continueRender(handle));
  }, [src]);
  return state === "ready" ? <img src={src} style={{ ...box(layer), objectFit: "contain" }} /> : null;
}

const number = (v: number, decimals = 1) =>
  v.toLocaleString("pt-BR", { minimumFractionDigits: 0, maximumFractionDigits: decimals });

function ChartView({ layer }: { layer: Of<"chart"> }) {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const unit = Math.min(width, height) / 100;
  const max = Math.max(...layer.data.map((d) => d.value), 0) || 1;
  const grow = (i: number) => interpolate(frame, [i * 0.12 * fps, (i * 0.12 + 0.9) * fps], [0, 1], { ...CLAMP, easing: EASE });
  const base: CSSProperties = { ...box(layer), color: layer.text, fontFamily: FONTS.sans.family, fontWeight: 600 };
  const value = (v: number) => `${number(v)}${layer.unit ? ` ${layer.unit}` : ""}`;

  if (layer.kind === "bar") {
    return (
      <div style={{ ...base, display: "flex", flexDirection: "column", justifyContent: "space-evenly" }}>
        {layer.data.map((d, i) => (
          <div key={i}>
            <div style={{ display: "flex", justifyContent: "space-between", fontSize: unit * 3.6, lineHeight: 1.4 }}>
              <span>{d.label}</span>
              <span style={{ fontVariantNumeric: "tabular-nums" }}>{value(d.value * grow(i))}</span>
            </div>
            <div style={{ height: unit * 3, width: `${(Math.max(d.value, 0) / max) * 100 * grow(i)}%`, backgroundColor: layer.color }} />
          </div>
        ))}
      </div>
    );
  }
  const min = Math.min(...layer.data.map((d) => d.value), 0);
  const x = (i: number) => (i / Math.max(layer.data.length - 1, 1)) * 100;
  const y = (v: number) => 100 - ((v - min) / (max - min || 1)) * 100;
  const t = interpolate(frame, [0, 1.4 * fps], [0, 1], { ...CLAMP, easing: EASE });
  const last = layer.data.at(-1);
  return (
    <div style={{ ...base, display: "flex", flexDirection: "column", gap: unit * 1.5 }}>
      <div style={{ fontSize: unit * 5 }}>{last && value(last.value)}</div>
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" style={{ flex: 1, width: "100%", minHeight: 0, clipPath: `inset(-5% ${(1 - t) * 100}% -5% 0)` }}>
        <polyline
          points={layer.data.map((d, i) => `${x(i)},${y(d.value)}`).join(" ")}
          fill="none" stroke={layer.color} strokeWidth={unit * 0.7} vectorEffect="non-scaling-stroke" strokeLinejoin="round"
        />
      </svg>
      <div style={{ display: "flex", justifyContent: "space-between", fontSize: unit * 3.2 }}>
        <span>{layer.data[0]?.label}</span>
        <span>{last?.label}</span>
      </div>
    </div>
  );
}

function CounterView({ layer, scene }: { layer: Of<"counter">; scene: Scene }) {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const seconds = Math.min(2, scene.duration * 0.6);
  const v = interpolate(frame, [0, seconds * fps], [layer.from, layer.to], { ...CLAMP, easing: EASE });
  const show = (n: number) =>
    `${layer.prefix}${n.toLocaleString("pt-BR", { minimumFractionDigits: layer.decimals, maximumFractionDigits: layer.decimals })}${layer.suffix}`;
  // O ajuste usa o valor mais largo, para o tamanho não mudar durante a contagem.
  const widest = [show(layer.from), show(layer.to)].sort((a, b) => b.length - a.length)[0];
  const { outer, inner } = useFit((Math.min(width, height) * layer.size) / 100, widest, scene.number);
  const font = FONTS[layer.font];
  return (
    <div ref={outer} style={{ ...box(layer), display: "flex", alignItems: "center", justifyContent: "center", overflow: "hidden" }}>
      <div
        ref={inner}
        style={{ position: "relative", color: layer.color, fontFamily: font.family, fontWeight: font.weight, lineHeight: font.line, whiteSpace: "nowrap", fontVariantNumeric: "tabular-nums" }}
      >
        <span style={{ visibility: "hidden" }}>{widest}</span>
        <span style={{ position: "absolute", inset: 0, textAlign: "center" }}>{show(v)}</span>
      </div>
    </div>
  );
}
