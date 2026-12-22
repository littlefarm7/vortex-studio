import "@fontsource-variable/archivo/wdth.css";
import "@fontsource-variable/source-serif-4/index.css";
import "@fontsource/anton/index.css";
import { Composition, type CalculateMetadataFunction } from "remotion";
import type { Plan } from "./types";
import { sceneFrames, Video } from "./Video";

const metadata: CalculateMetadataFunction<{ plan: Plan }> = ({ props: { plan } }) => ({
  width: plan.width,
  height: plan.height,
  fps: plan.fps,
  durationInFrames: Math.max(1, plan.scenes.reduce((sum, s) => sum + sceneFrames(s, plan.fps), 0)),
});

const EMPTY: Plan = {
  width: 1920, height: 1080, fps: 30, background: "#000000",
  caption_color: "#ffffff", caption_background: "#000000", scenes: [],
};

export const Root = () => (
  <Composition
    id="video"
    component={Video}
    width={1920}
    height={1080}
    fps={30}
    durationInFrames={1}
    defaultProps={{ plan: EMPTY }}
    calculateMetadata={metadata}
  />
);
