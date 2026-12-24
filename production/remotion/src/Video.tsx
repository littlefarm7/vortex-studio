import { useEffect, useState } from "react";
import { AbsoluteFill, continueRender, delayRender, Easing, interpolate, Sequence, useCurrentFrame, useVideoConfig } from "remotion";
import { LayerView, FONTS } from "./layers";
import type { Plan, Scene } from "./types";

export const sceneFrames = (scene: Scene, fps: number) => Math.max(1, Math.round(scene.duration * fps));

const TRANSITION = 0.5;
export const EASE = Easing.bezier(0.16, 1, 0.3, 1);
export const CLAMP = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

/** Nada é desenhado antes das fontes: o texto sairia com outra e seria medido errado. */
function useFonts(): boolean {
  const [ready, setReady] = useState(false);
  const [handle] = useState(() => delayRender("fontes"));
  useEffect(() => {
    const families = Object.values(FONTS).map((f) => document.fonts.load(`${f.weight} 40px ${f.family}`, "Ação 123"));
    Promise.all(families)
      .catch((e) => console.log(`VORTEX_ISSUE ${JSON.stringify({ scene: null, message: `Fonte não carregada: ${e}` })}`))
      .finally(() => setReady(true));
  }, []);
  // Libera só depois de desenhar o conteúdo com as fontes certas.
  useEffect(() => {
    if (ready) continueRender(handle);
  }, [ready, handle]);
  return ready;
}

export const Video = ({ plan }: { plan: Plan }) => {
  const ready = useFonts();
  const { fps } = useVideoConfig();
  let from = 0;
  return (
    <AbsoluteFill style={{ backgroundColor: plan.background }}>
      {ready && plan.scenes.map((scene, i) => {
        const start = from;
        const frames = sceneFrames(scene, fps);
        from += frames;
        // A cena anterior fica por baixo enquanto a próxima entra.
        const next = plan.scenes[i + 1];
        const hold = next && next.transition !== "cut" ? Math.round(TRANSITION * fps) : 0;
        return (
          <Sequence key={i} from={start} durationInFrames={frames + hold} name={`Cena ${scene.number}`}>
            <SceneView scene={scene} plan={plan} first={i === 0} />
          </Sequence>
        );
      })}
    </AbsoluteFill>
  );
};

function SceneView({ scene, plan, first }: { scene: Scene; plan: Plan; first: boolean }) {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = first || scene.transition === "cut"
    ? 1
    : interpolate(frame, [0, TRANSITION * fps], [0, 1], { ...CLAMP, easing: EASE });
  const style = {
    cut: {},
    fade: { opacity: t },
    wipe: { clipPath: `inset(0 ${(1 - t) * 100}% 0 0)` },
    slide: { translate: `${(1 - t) * 100}% 0` },
  }[scene.transition];
  return (
    <AbsoluteFill style={{ backgroundColor: plan.background, overflow: "hidden", ...style }}>
      {scene.layers.map((layer, i) => {
        const start = Math.round(layer.start * fps);
        const end = layer.end === null ? Infinity : Math.round(layer.end * fps);
        if (frame < start || frame >= end) return null;
        return (
          <Sequence key={i} from={start} layout="none">
            <LayerView layer={layer} scene={scene} index={i} plan={plan} />
          </Sequence>
        );
      })}
      <Captions scene={scene} plan={plan} time={frame / fps} />
    </AbsoluteFill>
  );
}

function Captions({ scene, plan, time }: { scene: Scene; plan: Plan; time: number }) {
  const { width, height } = useVideoConfig();
  const caption = scene.captions.find((c) => time >= c.start && time < c.end);
  if (!caption) return null;
  const portrait = height > width;
  return (
    <div
      style={{
        position: "absolute", left: "8%", right: "8%", bottom: portrait ? "18%" : "7%",
        display: "flex", justifyContent: "center", textAlign: "center",
      }}
    >
      <span
        style={{
          fontFamily: FONTS.sans.family, fontWeight: 650, fontSize: Math.min(width, height) * (portrait ? 0.056 : 0.042),
          lineHeight: 1.3, padding: "0.12em 0.5em", color: plan.caption_color, backgroundColor: `${plan.caption_background}cc`,
        }}
      >
        {caption.text}
      </span>
    </div>
  );
}
