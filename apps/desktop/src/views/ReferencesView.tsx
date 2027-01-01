import { useEffect, useState } from "react";
import { api, pickFile, type Channel, type ToolStatus, type VideoRef } from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, Page, useAction } from "../ui";
import { ActionMenu, MenuItem } from "./ActionMenu";

const VIDEO = ["mp4", "mov", "mkv", "webm", "avi", "m4v", "mpg", "mpeg", "ts", "wmv"];

export function ReferencesView({ channel, onAnalysis }: { channel: Channel; onAnalysis: () => void }) {
  const jobs = useJobs();
  const [refs, setRefs] = useState<VideoRef[] | null>(null);
  const [tools, setTools] = useState<ToolStatus[]>([]);
  /** Nulo enquanto não se sabe. */
  const [listens, setListens] = useState<boolean | null>(null);
  const [url, setUrl] = useState("");
  const { busy, error, run } = useAction();
  const available = channel.folder_status === "available";
  const has = (id: string) => tools.some((t) => t.id === id && t.version !== null);

  const load = async () => setRefs(await api.listReferences(channel.id));
  const running = Object.values(jobs).filter((j) => j.running).length;
  useEffect(() => void run(load), [channel, running]);
  useEffect(() => void api.narratorStatus().then((s) => setListens(s.listener), () => {}), []);
  useEffect(() => void api.detectTools().then(setTools, () => setTools([])), []);

  return (
    <Page
      title="Referências"
      actions={
        <button
          className="button primary"
          disabled={busy || !available}
          onClick={() =>
            run(async () => {
              const path = await pickFile("Vídeo de referência", "Vídeos", VIDEO);
              if (!path) return;
              await api.addReferenceFile(channel.id, path);
              await load();
            })
          }
        >
          {busy ? "Trabalhando…" : "Adicionar arquivo"}
        </button>
      }
    >
      <p className="muted">
        Vídeos para estudar a técnica, não para copiar o conteúdo. O arquivo é copiado para a pasta do canal.
      </p>
      <form
        className="provider"
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            await api.addReferenceLink(channel.id, url);
            setUrl("");
            await load();
          });
        }}
      >
        <label className="field">
          Link do vídeo
          <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" />
        </label>
        <button className="button" disabled={busy || !url.trim()}>Adicionar link</button>
      </form>
      <ErrorNote message={error} />
      {listens === false && refs?.some((r) => !r.transcript) && (
        <p className="muted">Para a sua narração seguir o ritmo da fala delas, instale “Ouvir as referências” em Ferramentas.</p>
      )}
      {refs?.length === 0 && <p>Nenhuma referência.</p>}
      <ul className="rows">
        {refs?.map((r) => (
          <Reference
            key={r.id}
            channel={channel}
            reference={r}
            canDownload={has("yt-dlp")}
            canTranscribe={listens === true || has("whisper")}
            listening={listens === true}
            onChanged={load}
            onAnalysis={onAnalysis}
          />
        ))}
      </ul>
    </Page>
  );
}

function Reference({ channel, reference: r, canDownload, canTranscribe, listening, onChanged, onAnalysis }: {
  channel: Channel;
  reference: VideoRef;
  canDownload: boolean;
  canTranscribe: boolean;
  listening: boolean;
  onChanged: () => Promise<void>;
  onAnalysis: () => void;
}) {
  const job = useJobs()[r.id];
  const [rights, setRights] = useState(false);
  const { busy, error, run } = useAction();
  const working = busy || job?.running === true;
  const available = channel.folder_status === "available";

  const attach = () =>
    run(async () => {
      const path = await pickFile(`Arquivo de ${r.title}`, "Vídeos", VIDEO);
      if (!path) return;
      await api.attachReferenceFile(channel.id, r.id, path);
      await onChanged();
    });

  return (
    <li>
      <span className="source-ref">{r.id}</span>
      <div className="row-main">
        <strong>{r.title}</strong>
        {(r.author || r.url) && <span className="path">{[r.author, r.url].filter(Boolean).join(", ")}</span>}
        <span className={`state ${r.measurements ? "ok" : r.file ? "off" : "warn"}`}>
          {r.measurements ? "Analisada" : r.file ? "Pronta para analisar" : "Falta o arquivo de vídeo"}
          {r.transcript ? ", com transcrição" : ""}
        </span>
        {!r.file && (
          <>
            <p className="muted">
              {canDownload
                ? "Adicione o arquivo ou baixe pelo link com o yt-dlp. Alguns sites, como o YouTube, só permitem baixar com autorização."
                : "Adicione o arquivo de vídeo. Para obter pelo link, instale o yt-dlp."}
            </p>
            {canDownload && r.url && (
              <label className="check">
                <input type="checkbox" checked={rights} onChange={(e) => setRights(e.target.checked)} />
                Tenho permissão para baixar e estudar este vídeo
              </label>
            )}
          </>
        )}
        <div className="actions">
          {!r.file && (
            <>
              <button className="button" disabled={working || !available} onClick={attach}>Escolher arquivo</button>
              {canDownload && r.url && (
                <button
                  className="button"
                  disabled={working || !rights || !available}
                  onClick={() =>
                    startJob(r.id, "Baixando o vídeo", async () => {
                      await api.downloadReference(channel.id, r.id, rights);
                    })
                  }
                >
                  Baixar pelo link
                </button>
              )}
            </>
          )}
          {r.file && (
            <>
              {r.measurements ? (
                <button className="button" onClick={onAnalysis}>Ver análise</button>
              ) : (
                <button
                  className="button primary"
                  disabled={working || !available}
                  onClick={() => startJob(r.id, "Preparando", (step) => api.analyzeReference(channel.id, r.id, (s) => step(s)))}
                >
                  Analisar
                </button>
              )}
              <button
                className="button"
                disabled={working}
                onClick={() =>
                  run(async () => {
                    const path = await pickFile("Legenda ou transcrição", "Legendas", ["srt", "vtt", "json"]);
                    if (!path) return;
                    await api.importReferenceTranscript(channel.id, r.id, path);
                    await onChanged();
                  })
                }
              >
                Importar legenda
              </button>
              {canTranscribe && !r.transcript && (
                <button
                  className="button"
                  disabled={working}
                  onClick={() =>
                    startJob(r.id, listening ? "Transcrevendo com o Hex" : "Transcrevendo. Na primeira vez, o Whisper baixa o modelo dele", () =>
                      api.transcribeReference(channel.id, r.id),
                    )
                  }
                >
                  Transcrever
                </button>
              )}
              <button className="button" disabled={working || !available} onClick={attach}>Trocar arquivo</button>
            </>
          )}
          {job?.running && (
            <button className="button" onClick={() => run(() => api.cancelReferenceJob(r.id))}>Parar</button>
          )}
          <ActionMenu label={`Ações de ${r.title}`}>
            <MenuItem danger disabled={working} onSelect={() => {
              if (window.confirm(`Mover a referência “${r.title}” para a lixeira?`)) {
                void run(async () => { await api.deleteReference(channel.id, r.id); await onChanged(); });
              }
            }}>Mover para a lixeira</MenuItem>
          </ActionMenu>
        </div>
        {job?.running && <p className="muted" role="status">{job.step}…</p>}
        <ErrorNote message={error ?? job?.error ?? null} />
      </div>
    </li>
  );
}
