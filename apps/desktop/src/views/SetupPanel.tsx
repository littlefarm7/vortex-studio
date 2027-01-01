import { useEffect, useState } from "react";
import { api, errorMessage, type SetupStatus, type Step } from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, useAction } from "../ui";

type Item = keyof Pick<SetupStatus, "ffmpeg" | "node" | "engine" | "voicebox" | "piper" | "listener" | "yt_dlp">;

const ITEMS: { id: Item; name: string; about: string; size: string; optional?: boolean }[] = [
  { id: "ffmpeg", name: "FFmpeg", about: "Corta, junta e mede vídeo e som.", size: "60 MB" },
  { id: "node", name: "Node.js", about: "Faz o motor de vídeo funcionar.", size: "57 MB" },
  { id: "engine", name: "Motor de vídeo", about: "Desenha as cenas. Precisa do Node.js.", size: "400 MB" },
  { id: "voicebox", name: "Voz natural, Voicebox", about: "Narra os vídeos em português e em outras 22 línguas.", size: "5 GB; com placa NVIDIA, até 9 GB" },
  { id: "piper", name: "Voz leve, Piper", about: "Narra quase na hora, mesmo em computador simples.", size: "270 MB", optional: true },
  { id: "listener", name: "Ouvir as referências", about: "Ouve os vídeos de referência com o Hex (Parakeet v3) e mede o ritmo da fala, para a sua narração seguir igual.", size: "900 MB", optional: true },
  { id: "yt_dlp", name: "yt-dlp", about: "Baixa vídeos de referência por link, quando permitido.", size: "35 MB", optional: true },
];

const install = (id: Item, step: (s: Step) => void) => {
  if (id === "engine") return api.installEngine(true, step);
  if (id === "voicebox" || id === "piper" || id === "listener") return api.installNarrator(id, step);
  return api.installProgram(id === "yt_dlp" ? "yt-dlp" : id, step);
};

/** Mostra o que falta e instala tudo com um clique. Some quando não falta nada. */
export function SetupPanel({ always, onDone, onModels }: { always?: boolean; onDone?: () => void; onModels?: () => void }) {
  const job = useJobs().setup;
  const running = job?.running === true;
  const [status, setStatus] = useState<SetupStatus | null>(null);
  const [skipped, setSkipped] = useState<Item[]>([]);
  const [license, setLicense] = useState(false);
  const { error, run } = useAction();
  const load = async () => setStatus(await api.setupStatus());
  useEffect(() => void run(load), [running]);
  if (!status) return <ErrorNote message={error} />;

  // Quem já usa outra voz natural não precisa do Voicebox para começar.
  const lacks = ITEMS.filter((i) => !status[i.id]);
  const needed = lacks.filter((i) => !i.optional && !(i.id === "voicebox" && status.voice));
  if (!always && !running && needed.length === 0 && (status.model || !onModels)) return <ErrorNote message={job?.error ?? null} />;
  const chosen = lacks.filter((i) => !skipped.includes(i.id));
  const wantsEngine = chosen.some((i) => i.id === "engine");

  const all = () =>
    startJob("setup", "Preparando", async (step) => {
      const failed: string[] = [];
      for (const [n, item] of chosen.entries()) {
        const where = chosen.length > 1 ? `${n + 1} de ${chosen.length}: ` : "";
        step(`${where}${item.name}`);
        try {
          await install(item.id, (s) => step(`${where}${s.step}`, s.percent));
        } catch (e) {
          // Um que falha não impede os outros.
          failed.push(`${item.name}: ${errorMessage(e)}`);
          if ((e as { code?: string }).code === "cancelled") break;
        }
        await load();
      }
      onDone?.();
      if (failed.length > 0) throw new Error(failed.join(" "));
    });

  return (
    <section className={always ? undefined : "problem"} aria-label="Preparar o computador">
      <h2>{lacks.length === 0 ? "Tudo pronto neste computador" : "Prepare o computador"}</h2>
      {lacks.length > 0 && (
        <p>O Vortex baixa e instala o que falta, na pasta dele. Não pede senha nem muda o seu sistema.</p>
      )}
      <ul className="setup">
        {ITEMS.map((i) => (
          <li key={i.id}>
            {status[i.id] ? (
              <span className="state ok">{i.name}</span>
            ) : (
              <label className="check">
                <input
                  type="checkbox"
                  checked={!skipped.includes(i.id)}
                  disabled={running}
                  onChange={(e) => setSkipped(e.target.checked ? skipped.filter((x) => x !== i.id) : [...skipped, i.id])}
                />
                <span><strong>{i.name}</strong> <span className="muted">{i.about} Baixa {i.size}.</span></span>
              </label>
            )}
          </li>
        ))}
      </ul>
      {wantsEngine && !running && (
        <label className="check">
          <input type="checkbox" checked={license} onChange={(e) => setLicense(e.target.checked)} />
          <span>
            O motor usa o Remotion. Sou pessoa física, organização sem fins lucrativos ou empresa com até 3 funcionários, ou tenho
            a licença paga dele (remotion.dev/license)
          </span>
        </label>
      )}
      {lacks.length > 0 && (
        <div className="actions">
          <button className="button primary" disabled={running || chosen.length === 0 || (wantsEngine && !license)} onClick={() => void all()}>
            {chosen.length === 1 ? `Instalar ${chosen[0].name}` : "Instalar tudo o que falta"}
          </button>
          {running && (
            <button
              className="button"
              onClick={() => run(async () => void (await Promise.all(["program", "engine", "narrator"].map((id) => api.cancelProduction(id)))))}
            >
              Parar
            </button>
          )}
        </div>
      )}
      {running && (
        <>
          <p className="muted" role="status">{job.step}{job.percent === null ? "…" : `, ${job.percent}%`}</p>
          <progress max={100} value={job.percent ?? undefined} aria-label="Instalação" />
        </>
      )}
      {onModels && !status.model && (
        <div className="setup-ai">
          <p><strong>Conecte uma IA.</strong> Ela escreve o roteiro e planeja o vídeo. Use seu plano do ChatGPT, Claude ou OpenCode Go, ou baixe uma IA grátis para este computador.</p>
          <button className="button" onClick={onModels}>Conectar IA</button>
        </div>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
    </section>
  );
}
