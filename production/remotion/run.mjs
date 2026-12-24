// Ponte entre o Vortex Studio e o Remotion. Uso: node run.mjs <pedido.json>
// Escreve uma linha JSON por evento na saída padrão.
import { bundle } from "@remotion/bundler";
import { ensureBrowser, openBrowser, renderMedia, renderStill, selectComposition } from "@remotion/renderer";
import { build } from "esbuild";
import { execFile } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { dirname, join } from "node:path";
import { promisify } from "node:util";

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

/** Cena em que cai um quadro, para dizer onde o desenho parou. */
const sceneAt = (frame) => {
  let end = 0;
  for (const scene of job.plan.scenes) if (frame < (end += Math.max(1, Math.round(scene.duration * job.plan.fps)))) return scene.number;
  return job.plan.scenes.at(-1).number;
};
/** O navegador aberto impediria o programa de terminar, e um código sem fim continuaria rodando. */
const leave = async (code) => {
  await Promise.race([browser?.close({ silent: true }), new Promise((r) => setTimeout(r, 3000))]).catch(() => {});
  process.exit(code);
};
let browser;
const drawing = (frame, work) =>
  work.catch((e) => {
    const stuck = /timeout|timed out/i.test(`${e?.name} ${e?.message}`);
    console.error(stuck
      ? `Error: a cena ${sceneAt(frame)} não terminou de desenhar. Se ela tem uma camada code, procure um laço sem fim ou simplifique o código.`
      : `Error: cena ${sceneAt(frame)}: ${e?.message ?? e}`);
    return leave(1);
  });

/** Desenha cenas seguidas em um arquivo só e o separa, uma parte por cena. */
async function drawTogether(run, draw) {
  const { from, output } = run[0];
  const cuts = run.slice(1).map((p) => p.from - from);
  const folder = mkdtempSync(join(dirname(output), "junto-"));
  try {
    const whole = join(folder, "tudo.mp4");
    await draw({ from, to: run.at(-1).to, output: whole }, cuts);
    const split = (command, args) => promisify(execFile)(command, ["-v", "error", ...args]);
    await split("ffmpeg", ["-i", whole, "-c", "copy", "-f", "segment", "-segment_frames", cuts.join(","), "-reset_timestamps", "1",
      // A mesma unidade de tempo de uma cena desenhada sozinha: com outra, a emenda sai com o tempo errado.
      "-segment_format_options", "video_track_timescale=90000", join(folder, "%d.mp4")]);
    const count = async (i) => Number((await split("ffprobe", ["-count_packets", "-show_entries", "stream=nb_read_packets", "-of", "csv=p=0", join(folder, `${i}.mp4`)])).stdout.trim().split(",")[0]);
    const frames = await Promise.all(run.map((_, i) => count(i)));
    if (run.some((p, i) => frames[i] !== p.to - p.from)) return false;
    run.forEach((p, i) => renameSync(join(folder, `${i}.mp4`), p.output));
    return true;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

if (job.action === "setup") {
  emit({ step: "Preparando o navegador de renderização" });
  await ensureBrowser({ browserExecutable, logLevel: "error" });
  emit({ step: "Montando o motor" });
  // Bibliotecas das cenas em código, cada uma em um arquivo que a caixa executa.
  const open = join(here, "public");
  const pack = (name) =>
    build({
      entryPoints: [join(here, "src/libs", `${name}.js`)], bundle: true, minify: true, format: "iife", write: false,
      legalComments: "inline", logLevel: "silent", charset: "utf8",
    }).then(({ outputFiles: [file] }) => file.text);
  mkdirSync(join(open, "lib"), { recursive: true });
  mkdirSync(join(open, "fontes"), { recursive: true });
  for (const name of ["base", "three", "anime"]) writeFileSync(join(open, "lib", `${name}.js`), await pack(name));
  const box = (await pack("caixa")).replaceAll("</script", "<\\/script");
  writeFileSync(join(open, "caixa.html"), readFileSync(join(here, "src/libs/caixa.html"), "utf8").replace("/*CAIXA*/", () => box));
  for (const [name, file] of [
    ["display", "@fontsource/anton/files/anton-latin-400-normal.woff2"],
    ["sans", "@fontsource-variable/archivo/files/archivo-latin-wght-normal.woff2"],
    ["serif", "@fontsource-variable/source-serif-4/files/source-serif-4-latin-wght-normal.woff2"],
  ]) copyFileSync(join(here, "node_modules", file), join(open, "fontes", `${name}.woff2`));
  rmSync(serveUrl, { recursive: true, force: true });
  await bundle({ entryPoint: join(here, "src/index.ts"), outDir: serveUrl, publicDir: join(here, "public") });
} else {
  const inputProps = { plan: { ...job.plan, check: job.action === "stills" } };
  // WebGL só quando há cena em código: ligá-lo sempre atrasa os outros vídeos. No Linux
  // é calculado por software; no Windows e no macOS, o sistema usa a placa, se houver.
  const code = job.plan.scenes.some((s) => s.layers.some((l) => l.type === "code"));
  const chromiumOptions = { gl: !code ? null : process.platform === "linux" ? "swangle" : "angle" };
  const common = { chromiumOptions, serveUrl, inputProps, browserExecutable, onBrowserLog, logLevel: "error" };
  // Um navegador só para tudo: abrir um por imagem era o mais demorado.
  common.puppeteerInstance = browser = await openBrowser("chrome", { chromiumOptions, browserExecutable, logLevel: "error" });
  const cores = cpus().length;
  const tabs = Math.min(8, cores > 4 ? cores - 2 : cores);
  const composition = await selectComposition({ ...common, id: "video" });
  if (job.action === "stills") {
    const queue = [...job.stills];
    const worker = async () => {
      for (let still = queue.shift(); still; still = queue.shift()) {
        const frame = Math.min(Math.max(0, Math.round(still.at * composition.fps)), composition.durationInFrames - 1);
        await drawing(frame, renderStill({
          ...common, composition, output: still.output, scale: job.scale, imageFormat: still.output.endsWith(".png") ? "png" : "jpeg", frame,
        }));
      }
    };
    await Promise.all(Array.from({ length: Math.min(queue.length, tabs) }, worker));
  } else if (job.action === "video") {
    // Cada parte é um trecho de quadros gravado em um arquivo próprio.
    const total = job.parts.reduce((sum, p) => sum + p.to - p.from, 0);
    let before = 0;
    let last = -1;
    const draw = ({ from, to, output }, cuts = []) => {
      const size = to - from;
      return renderMedia({
        ...common, composition, outputLocation: output, frameRange: [from, to - 1], scale: job.scale,
        codec: "h264", crf: 18, x264Preset: "veryfast", pixelFormat: "yuv420p", muted: true, concurrency: Math.min(tabs, size),
        // Um quadro completo no começo de cada cena, e nenhum que dependa do seguinte: dá para separar sem
        // recodificar. Vale também para uma cena sozinha: as partes só se emendam se forem iguais nisso.
        ffmpegOverride: ({ type, args }) =>
          type !== "pre-stitcher"
            ? args
            : [...args.slice(0, -1), "-bf", "0", ...(cuts.length ? ["-force_key_frames", cuts.map((c) => c / composition.fps).join(",")] : []), args.at(-1)],
        onProgress: ({ progress }) => {
          const percent = Math.floor(((before + progress * size) / total) * 100);
          if (percent > last) emit({ progress: (last = percent) });
        },
      });
    };
    // Cenas vizinhas são desenhadas de uma vez: preparar as abas para cada uma levava meio segundo.
    const runs = [];
    for (const part of job.parts) {
      if (runs.at(-1)?.at(-1).to === part.from) runs.at(-1).push(part);
      else runs.push([part]);
    }
    for (const run of runs) {
      const { from } = run[0];
      const size = run.at(-1).to - from;
      const together = run.length > 1 && await drawTogether(run, draw).catch(() => false);
      // Uma por uma, o erro diz em que cena está.
      for (const part of together ? [] : run) {
        await drawing(part.from, draw(part));
        before += part.to - part.from;
      }
      if (together) before += size;
    }
  } else throw new Error(`Ação desconhecida: ${job.action}`);
}
emit({ done: true });
process.stdout.write("", () => void leave(0));
