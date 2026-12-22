// Ponte entre o Vortex Studio e o Remotion. Uso: node run.mjs <pedido.json>
// Escreve uma linha JSON por evento na saída padrão.
import { bundle } from "@remotion/bundler";
import { ensureBrowser, renderMedia, renderStill, selectComposition } from "@remotion/renderer";
import { readFileSync, rmSync } from "node:fs";
import { join } from "node:path";

const emit = (event) => process.stdout.write(`${JSON.stringify(event)}\n`);
const here = import.meta.dirname;
const job = JSON.parse(readFileSync(process.argv[2], "utf8"));
const browserExecutable = job.browser ?? null;
const serveUrl = join(here, "bundle");

const seen = new Set();
const onBrowserLog = ({ text }) => {
  const [, json] = text.match(/^VORTEX_ISSUE (.*)$/s) ?? [];
  // Várias abas desenham a mesma cena: cada problema é avisado uma vez.
  if (json && !seen.has(json)) {
    seen.add(json);
    emit({ issue: JSON.parse(json) });
  }
};

if (job.action === "setup") {
  emit({ step: "Preparando o navegador de renderização" });
  await ensureBrowser({ browserExecutable, logLevel: "error" });
  emit({ step: "Montando o motor" });
  rmSync(serveUrl, { recursive: true, force: true });
  await bundle({ entryPoint: join(here, "src/index.ts"), outDir: serveUrl, publicDir: join(here, "public") });
} else {
  const inputProps = { plan: job.plan };
  const common = { serveUrl, inputProps, browserExecutable, onBrowserLog, logLevel: "error" };
  const composition = await selectComposition({ ...common, id: "video" });
  if (job.action === "stills") {
    for (const still of job.stills) {
      await renderStill({
        ...common, composition, output: still.output, scale: job.scale, imageFormat: still.output.endsWith(".png") ? "png" : "jpeg",
        frame: Math.min(Math.max(0, Math.round(still.at * composition.fps)), composition.durationInFrames - 1),
      });
    }
  } else if (job.action === "video") {
    let last = -1;
    await renderMedia({
      ...common, composition, outputLocation: job.output, scale: job.scale, codec: "h264", crf: 18, pixelFormat: "yuv420p", muted: true,
      onProgress: ({ progress }) => {
        const percent = Math.floor(progress * 100);
        if (percent !== last) emit({ progress: (last = percent) });
      },
    });
  } else throw new Error(`Ação desconhecida: ${job.action}`);
}
emit({ done: true });
