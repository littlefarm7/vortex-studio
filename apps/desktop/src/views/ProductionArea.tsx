import { useEffect, useState } from "react";
import { api, type Channel, type EngineStatus, type Format, type Project } from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, formatDate, Page, useAction, videoNumber } from "../ui";
import { VideoPage } from "./VideoPage";

export function ProductionArea({ channel, projects, onChanged, onAsk }: {
  channel: Channel;
  projects: Project[];
  onChanged: () => Promise<void>;
  onAsk: (text: string) => void;
}) {
  const [open, setOpen] = useState<string | null>(null);
  const [title, setTitle] = useState("");
  const [format, setFormat] = useState<Format>("16:9");
  const { busy, error, run } = useAction();
  const project = projects.find((p) => p.id === open);
  if (project) {
    return <VideoPage key={project.id} channel={channel} project={project} onBack={() => setOpen(null)} onAsk={onAsk} />;
  }
  return (
    <Page title="Produção">
      <EnginePanel />
      <ErrorNote message={error} />
      {projects.length === 0 && <p>Nenhum vídeo. Escreva um roteiro e clique em Criar vídeo.</p>}
      <ul className="rows">
        {projects.map((p) => (
          <li key={p.id}>
            <span className={p.format === "9:16" ? "clip portrait" : "clip"}>{videoNumber(p.number)}</span>
            <div className="row-main">
              <strong>{p.title}</strong>
              <span className="path">Projects/{p.dir_name}</span>
              <span className="muted">{p.format}, criado em {formatDate(p.created_at)}</span>
            </div>
            <div className="actions">
              <button className="button primary" aria-label={`Produzir ${p.title}`} onClick={() => setOpen(p.id)}>Produzir</button>
              <button className="button" disabled={busy} onClick={() => run(() => api.openProjectFolder(p.id))}>Abrir pasta</button>
            </div>
          </li>
        ))}
      </ul>
      <details>
        <summary>Criar um vídeo sem roteiro</summary>
        <p className="muted">Cria só a pasta, para organizar um projeto feito fora do aplicativo.</p>
        <form
          className="new-video"
          onSubmit={(e) => {
            e.preventDefault();
            void run(async () => {
              await api.createProject(channel.id, title, format);
              setTitle("");
              await onChanged();
            });
          }}
        >
          <label className="field">
            Título do vídeo
            <input value={title} onChange={(e) => setTitle(e.target.value)} />
          </label>
          <fieldset className="field">
            <legend>Proporção</legend>
            <div className="checks">
              {(["16:9", "9:16"] as const).map((f) => (
                <label key={f} className="check">
                  <input type="radio" name="format" checked={format === f} onChange={() => setFormat(f)} />
                  {f}
                </label>
              ))}
            </div>
          </fieldset>
          <button className="button" disabled={busy || !title.trim() || channel.folder_status !== "available"}>Criar vídeo</button>
        </form>
      </details>
    </Page>
  );
}

/** Aparece só enquanto o motor não está pronto. */
export function EnginePanel({ onReady }: { onReady?: () => void }) {
  const job = useJobs().engine;
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [license, setLicense] = useState(false);
  const { error, run } = useAction();
  const running = job?.running === true;
  useEffect(
    () =>
      void run(async () => {
        const now = await api.engineStatus();
        setStatus(now);
        if (now === "ready") onReady?.();
      }),
    [running],
  );
  if (status === null || status === "ready") return <ErrorNote message={error} />;
  return (
    <section className="problem" aria-label="Motor de vídeo">
      <strong>Instale o motor de vídeo</strong>
      {status === "missing_node" ? (
        <>
          <p>Primeiro, instale o Node.js 22 ou mais novo. Depois, volte aqui.</p>
          <button className="button" onClick={() => run(async () => setStatus(await api.engineStatus()))}>Verificar de novo</button>
        </>
      ) : (
        <>
          <p>
            O aplicativo usa o Remotion para desenhar os vídeos. A instalação baixa da internet as bibliotecas e um
            navegador, ocupa cerca de 400 MB e é feita uma vez.
          </p>
          <label className="check">
            <input type="checkbox" checked={license} disabled={running} onChange={(e) => setLicense(e.target.checked)} />
            Sou pessoa física, organização sem fins lucrativos ou empresa com até 3 funcionários, ou tenho a licença paga
            do Remotion (remotion.dev/license)
          </label>
          <div className="actions">
            <button
              className="button primary"
              disabled={!license || running}
              onClick={() => startJob("engine", "Preparando", (step) => api.installEngine(license, (s) => step(s.step, s.percent)))}
            >
              Instalar motor
            </button>
            {running && <button className="button" onClick={() => run(() => api.cancelProduction("engine"))}>Parar</button>}
          </div>
          {running && <p className="muted" role="status">{job.step}…</p>}
        </>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
    </section>
  );
}
