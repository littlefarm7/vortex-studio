import { useEffect, useState } from "react";
import { api, allDeleteOptions, type Channel, type DeleteOptions, type EngineStatus, type Format, type Project } from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, formatDate, Page, useAction, videoNumber } from "../ui";
import { ActionMenu, MenuItem } from "./ActionMenu";
import { FolderButton } from "./FileActions";
import { VideoPage } from "./VideoPage";

export function ProductionArea({ channel, projects, open, onOpen, onCreate, onChanged, onAsk }: {
  channel: Channel;
  projects: Project[];
  open: string | null;
  onOpen: (id: string | null) => void;
  onCreate: () => void;
  onChanged: () => Promise<void>;
  onAsk: (text: string) => void;
}) {
  const [title, setTitle] = useState("");
  const [format, setFormat] = useState<Format>("16:9");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [removing, setRemoving] = useState<{ ids: string[]; options: DeleteOptions } | null>(null);
  const [renaming, setRenaming] = useState<Project | null>(null);
  const [newTitle, setNewTitle] = useState("");
  const { busy, error, run } = useAction();
  const project = projects.find((p) => p.id === open);
  if (project) {
    return <VideoPage key={project.id} channel={channel} project={project} onBack={() => onOpen(null)} onAsk={onAsk} />;
  }
  const toggle = (id: string) => setSelected((current) => {
    const next = new Set(current);
    if (next.has(id)) next.delete(id); else next.add(id);
    return next;
  });
  const after = async () => { setSelected(new Set()); await onChanged(); };
  const openRemove = (ids: string[]) => setRemoving({ ids, options: allDeleteOptions() });
  const optionsLabels: [keyof DeleteOptions, string][] = [
    ["final_file", "Arquivo final renderizado"], ["source", "Código-fonte da produção"],
    ["editable", "Projeto editável"], ["scenes", "Cenas intermediárias"], ["narration", "Narração"],
    ["soundtrack", "Trilha sonora"], ["sfx", "Efeitos sonoros"], ["assets", "Assets exclusivos"],
    ["thumbnail", "Thumbnail"], ["script", "Roteiro"], ["description", "Descrição"],
    ["metadata", "Metadados"], ["cache", "Cache"], ["history", "Histórico de execução"],
  ];
  return (
    <Page title="Produção" actions={<button className="button primary" onClick={onCreate}>Novo vídeo</button>}>
      <EnginePanel />
      <ErrorNote message={error} />
      {selected.size > 0 && (
        <div className="actions">
          <span className="muted">{selected.size} vídeo(s) selecionado(s)</span>
          <button className="button danger" disabled={busy} onClick={() => openRemove([...selected])}>Excluir selecionados…</button>
          <button className="button" onClick={() => setSelected(new Set())}>Limpar seleção</button>
        </div>
      )}
      {removing && (
        <form className="form" role="dialog" aria-label="Excluir vídeos" onSubmit={(e) => {
          e.preventDefault();
          if (!window.confirm(`Mover ${removing.ids.length} vídeo(s) para a lixeira com as partes marcadas? Publicações externas não serão alteradas.`)) return;
          void run(async () => {
            await api.deleteProjects(removing.ids, removing.options);
            setRemoving(null);
            await after();
          });
        }}>
          <h2>Excluir {removing.ids.length} vídeo(s)</h2>
          <p className="muted">Marque o que deve ser removido. O que ficar desmarcado permanece no disco. Publicações no YouTube, TikTok ou outras plataformas exigem exclusão separada e autorizada.</p>
          <div className="checks">
            {optionsLabels.map(([key, label]) => (
              <label key={key} className="check">
                <input type="checkbox" checked={removing.options[key]} onChange={(e) => setRemoving({
                  ...removing, options: { ...removing.options, [key]: e.target.checked },
                })} />
                {label}
              </label>
            ))}
          </div>
          <div className="actions">
            <button className="button danger" disabled={busy}>Mover para a lixeira</button>
            <button type="button" className="button" onClick={() => setRemoving(null)}>Cancelar</button>
          </div>
        </form>
      )}
      {renaming && (
        <form className="form" onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            await api.updateProject(channel.id, renaming.id, newTitle, renaming.format);
            setRenaming(null);
            await onChanged();
          });
        }}>
          <h2>Editar vídeo</h2>
          <label className="field">Título<input value={newTitle} onChange={(e) => setNewTitle(e.target.value)} /></label>
          <div className="actions">
            <button className="button primary" disabled={busy || !newTitle.trim()}>Salvar</button>
            <button type="button" className="button" onClick={() => setRenaming(null)}>Cancelar</button>
          </div>
        </form>
      )}
      {projects.length === 0 && <p>Nenhum vídeo. Clique em Novo vídeo e escreva um tema.</p>}
      <ul className="rows">
        {projects.map((p) => (
          <li key={p.id}>
            <input type="checkbox" aria-label={`Selecionar ${p.title}`} checked={selected.has(p.id)} onChange={() => toggle(p.id)} />
            <span className={p.format === "9:16" ? "clip portrait" : "clip"}>{videoNumber(p.number)}</span>
            <div className="row-main">
              <strong>{p.title}</strong>
              <span className="path">Projects/{p.dir_name}</span>
              <span className="muted">{p.format}, criado em {formatDate(p.created_at)}</span>
            </div>
            <div className="actions">
              <button className="button primary" aria-label={`Produzir ${p.title}`} onClick={() => onOpen(p.id)}>Produzir</button>
              <FolderButton disabled={busy} onOpen={() => run(() => api.openProjectFolder(p.id))} />
              <ActionMenu label={`Ações de ${p.title}`}>
                <MenuItem onSelect={() => onOpen(p.id)}>Abrir</MenuItem>
                <MenuItem onSelect={() => { setRenaming(p); setNewTitle(p.title); }}>Renomear / editar</MenuItem>
                <MenuItem onSelect={() => run(async () => { await api.duplicateProject(channel.id, p.id); await onChanged(); })}>Duplicar</MenuItem>
                <MenuItem onSelect={() => run(() => api.openProjectFolder(p.id))}>Abrir pasta</MenuItem>
                <MenuItem danger onSelect={() => openRemove([p.id])}>Excluir…</MenuItem>
              </ActionMenu>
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
          <p>O motor usa o Node.js 22, que falta neste computador. O Vortex o instala na pasta dele, sem mudar o sistema.</p>
          <div className="actions">
            <button
              className="button primary"
              disabled={running}
              onClick={() => startJob("engine", "Baixando o Node.js", (step) => api.installProgram("node", (s) => step(s.step, s.percent)))}
            >
              Instalar Node.js
            </button>
          </div>
          {running && <p className="muted" role="status">{job.step}…</p>}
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
