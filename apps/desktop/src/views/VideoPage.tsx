import { useEffect, useState } from "react";
import {
  api, mediaUrl,
  type Asset, type Channel, type Finding, type Format, type Layer, type PackageDoc, type PlanDoc, type PlanScene,
  type ProductionView, type Project, type Render,
} from "../api";
import { useChat } from "../assistant";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, formatDate, Page, useAction, videoNumber } from "../ui";
import { FileActions, fileName, FolderButton } from "./FileActions";
import { EnginePanel } from "./ProductionArea";
import { clock } from "./ScriptsView";

const TONE = { ok: "ok", warning: "warn", error: "bad" } as const;
const TRANSITIONS: Record<PlanScene["transition"], string> = { cut: "Corte", fade: "Fusão", wipe: "Revelação", slide: "Deslizar" };
const LAYERS: Record<string, string> = {
  fill: "fundo", text: "texto", image: "imagem", video: "vídeo", map: "mapa", chart: "gráfico", counter: "contador", shape: "forma", svg: "desenho", code: "cena em código",
};

export function VideoPage({ channel, project, onBack, onAsk }: {
  channel: Channel;
  project: Project;
  onBack: () => void;
  onAsk: (text: string) => void;
}) {
  const { running } = useChat(channel.id);
  const job = useJobs()[project.id];
  const [view, setView] = useState<ProductionView | null>(null);
  const [version, setVersion] = useState<number | null>(null);
  const [draft, setDraft] = useState<PlanDoc | null>(null);
  const [assets, setAssets] = useState<Asset[]>([]);
  const [ready, setReady] = useState(false);
  const [message, setMessage] = useState("");
  const { busy, error, run } = useAction();

  const load = async (v: number | null = version) => setView(await api.getProduction(channel.id, project.id, v));
  useEffect(() => void run(() => load()), [channel, version, job?.running]);
  useEffect(() => void api.listAssets(channel.id).then(setAssets, () => setAssets([])), [channel]);

  const name = `Vídeo ${videoNumber(project.number)}`;
  const back = <button className="button" onClick={onBack}>Voltar à produção</button>;
  if (!view) {
    return (
      <Page title={project.title} actions={back}>
        <ErrorNote message={error} />
        <FolderButton onOpen={() => run(() => api.openProjectFolder(project.id))} />
      </Page>
    );
  }
  const plan = draft ?? view.plan;
  const old = view.version !== view.current;
  const stale = view.script_version !== null && view.script_version !== view.plan.script_version;
  const act = (action: () => Promise<string>) =>
    run(async () => {
      setMessage("");
      const done = await action();
      setVersion(null);
      await load(null);
      setMessage(done);
    });
  const save = (content: PlanDoc, notes: string, done: string) =>
    act(async () => {
      await api.saveProduction(channel.id, project.id, content, notes);
      setDraft(null);
      return done;
    });
  const setScene = (index: number, scene: PlanScene) =>
    setDraft({ ...plan, scenes: plan.scenes.map((s, i) => (i === index ? scene : s)) });

  return (
    <Page title={project.title} actions={back}>
      <p className="muted">{name}, plano versão {view.version}{old ? `. O atual é o ${view.current}` : ""}</p>
      <EnginePanel onReady={() => setReady(true)} />
      <ErrorNote message={error} />
      <p role="status" className={message ? "toast ok" : undefined}>{message}</p>
      {stale && !old && (
        <div className="problem">
          <strong>O roteiro mudou depois deste plano</strong>
          <p>Atualizar traz a narração e as durações novas e mantém o visual das cenas.</p>
          <button
            className="button"
            disabled={busy || draft !== null}
            onClick={() => act(async () => { await api.refreshProduction(channel.id, project.id); return "Plano atualizado com o roteiro"; })}
          >
            Atualizar com o roteiro
          </button>
        </div>
      )}
      <Renders channel={channel} project={project} renders={view.renders} />
      <RenderForm channel={channel} project={project} plan={view.plan} disabled={!ready || draft !== null || old} />

      <section>
        <h2>Cenas</h2>
        <div className="actions">
          {draft ? (
            <>
              <button className="button primary" disabled={busy} onClick={() => save(draft, "", "Nova versão do plano salva")}>Salvar plano</button>
              <button className="button" disabled={busy} onClick={() => setDraft(null)}>Descartar</button>
            </>
          ) : old ? (
            <button
              className="button primary"
              disabled={busy}
              onClick={() => save(view.plan, `Restaurado da versão ${view.version}`, `Versão ${view.version} restaurada`)}
            >
              Restaurar esta versão
            </button>
          ) : (
            <>
            <button
              className="button primary"
              disabled={running || !ready}
              onClick={() => onAsk(`Produza o vídeo ${project.number}, "${project.title}", até o fim, com as Skills video-production e content-packaging: visual de todas as cenas, renderização e pacote de publicação. Se o canal tiver uma Skill de produção, siga o estilo dela. Não pare para perguntar.`)}
            >
              Produzir até o fim
            </button>
            <button
              className="button"
              disabled={running}
              onClick={() => onAsk(`Produza o visual do vídeo ${project.number}, "${project.title}", com a Skill video-production. Se o canal tiver uma Skill de produção, siga o estilo dela. Confira as cenas antes de terminar.`)}
            >
              Pedir visual ao assistente
            </button>
            </>
          )}
        </div>
        {!draft && view.findings.length > 0 && <Findings items={view.findings} />}
        <Scenes
          channel={channel}
          project={project}
          plan={plan}
          unsaved={draft}
          assets={assets}
          canDraw={ready}
          readOnly={old}
          onScene={setScene}
        />
      </section>
      {!old && <StyleForm plan={plan} assets={assets} onChange={setDraft} />}
      <Package channel={channel} project={project} canDraw={ready} renders={view.renders.length} onAsk={onAsk} />
      <section>
        <h2>Versões do plano</h2>
        <ul className="rows">
          {view.versions.map((v) => (
            <li key={v.number}>
              <div className="row-main">
                <strong>Versão {v.number}{v.number === view.current ? ", atual" : ""}</strong>
                <span className="muted">
                  {{ agent: "Do agente", user: "Sua", app: "Do aplicativo" }[v.author]}, em {formatDate(v.created_at)}
                </span>
                {v.notes && <span>{v.notes}</span>}
              </div>
              <button
                className="button"
                aria-label={`Ver versão ${v.number} do plano`}
                disabled={v.number === view.version || draft !== null}
                onClick={() => setVersion(v.number === view.current ? null : v.number)}
              >
                {v.number === view.version ? "Aberta" : "Ver"}
              </button>
            </li>
          ))}
        </ul>
      </section>
    </Page>
  );
}

function Findings({ items }: { items: Finding[] }) {
  return (
    <ul className="checks-list">
      {items.map((f, i) => <li key={i} className={TONE[f.level]}>{f.scene ? `Cena ${f.scene}: ` : ""}{f.message}</li>)}
    </ul>
  );
}

function Renders({ channel, project, renders }: { channel: Channel; project: Project; renders: Render[] }) {
  const [selected, setSelected] = useState<number | null>(null);
  const [src, setSrc] = useState<string | null>(null);
  const [poster, setPoster] = useState<string | null>(null);
  const [broken, setBroken] = useState(false);
  const { error, run } = useAction();
  const render = renders.find((r) => r.id === selected) ?? renders[0];
  useEffect(() => {
    setBroken(false);
    setSrc(null);
    if (!render) return;
    void run(async () => {
      setPoster(await mediaUrl("poster", channel.id, String(render.id)));
      setSrc(await mediaUrl("render", channel.id, String(render.id)));
    });
  }, [channel.id, render?.id]);
  if (!render) return null;
  return (
    <section aria-label="Resultado">
      <h2>Resultado</h2>
      {renders.length > 1 && (
        <label className="field">
          Renderização
          <select value={render.id} onChange={(e) => setSelected(Number(e.target.value))}>
            {renders.map((r) => (
              <option key={r.id} value={r.id}>{r.file.slice(8, 18)}, {r.format}, {r.height}p, {formatDate(r.created_at)}</option>
            ))}
          </select>
        </label>
      )}
      <div className="player">
        {src && <video key={src} src={src} poster={poster ?? undefined} controls preload="metadata" onError={() => setBroken(true)} />}
        {broken && <p className="error">Este computador não conseguiu tocar o vídeo aqui. Abra a pasta e use outro player.</p>}
      </div>
      <span className={`state ${render.report.approved ? "ok" : "bad"}`}>
        {render.report.approved ? "Aprovado na inspeção" : "Reprovado na inspeção"}
      </span>
      <Findings items={render.report.findings} />
      <p className="path">{render.file}, {clock(render.seconds)}, do plano {render.plan_version}</p>
      <ErrorNote message={error} />
      <div className="actions">
        <FileActions url={src} name={fileName(project.title, `-${render.format.replace(":", "x")}.mp4`)} />
        <FolderButton onOpen={() => run(() => api.openProjectFolder(project.id))} />
      </div>
    </section>
  );
}

function RenderForm({ channel, project, plan, disabled }: { channel: Channel; project: Project; plan: PlanDoc; disabled: boolean }) {
  const job = useJobs()[project.id];
  const [format, setFormat] = useState<Format>(plan.format);
  const [lines, setLines] = useState(1080);
  const { error, run } = useAction();
  const running = job?.running === true;
  return (
    <section>
      <h2>Renderizar</h2>
      <form
        className="provider"
        onSubmit={(e) => {
          e.preventDefault();
          void startJob(project.id, "Preparando", (step) =>
            api.renderVideo(channel.id, project.id, format, lines, (s) => step(s.step, s.percent)),
          );
        }}
      >
        <label className="field">
          Proporção
          <select value={format} disabled={running} onChange={(e) => setFormat(e.target.value as Format)}>
            <option value="16:9">16:9</option>
            <option value="9:16">9:16</option>
          </select>
        </label>
        <label className="field">
          Resolução
          <select value={lines} disabled={running} onChange={(e) => setLines(Number(e.target.value))}>
            <option value={540}>540p, rascunho</option>
            <option value={720}>720p</option>
            <option value={1080}>1080p</option>
            <option value={1440}>1440p</option>
            <option value={2160}>2160p (4K)</option>
          </select>
        </label>
        {running ? (
          <button type="button" className="button" onClick={() => run(() => api.cancelProduction(project.id))}>Parar</button>
        ) : (
          <button className="button primary" disabled={disabled}>Renderizar vídeo</button>
        )}
      </form>
      {running && (
        <div className="player">
          <p className="muted" role="status">{job.step}{job.percent === null ? "…" : `, ${job.percent}%`}</p>
          {job.percent !== null && <progress max={100} value={job.percent} aria-label="Renderização" />}
        </div>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
    </section>
  );
}

const describe = (l: Layer) => {
  const detail = l.text ?? l.src ?? (Array.isArray(l.highlight) ? l.highlight.join(", ") : "");
  return `${LAYERS[l.type] ?? l.type}${detail ? `: ${String(detail).slice(0, 60)}` : ""}`;
};

function Scenes({ channel, project, plan, unsaved, assets, canDraw, readOnly, onScene }: {
  channel: Channel;
  project: Project;
  plan: PlanDoc;
  unsaved: PlanDoc | null;
  assets: Asset[];
  canDraw: boolean;
  readOnly: boolean;
  onScene: (index: number, scene: PlanScene) => void;
}) {
  const [images, setImages] = useState<Record<number, string>>({});
  const [findings, setFindings] = useState<Finding[]>([]);
  const [editing, setEditing] = useState<number | null>(null);
  // Só o Qwen varia a interpretação do mesmo texto.
  const [varies, setVaries] = useState(false);
  useEffect(() => {
    void (async () => {
      const voice = (await api.getVoice(channel.id)) ?? (await api.getVoice(null));
      setVaries(voice?.engine === "voicebox" || voice?.engine === "qwen" || voice?.engine === "voicestudio");
    })().catch(() => setVaries(false));
  }, [channel.id]);
  const { busy, error, run } = useAction();
  const draw = (scenes: number[]) =>
    run(async () => {
      const drawn = await api.previewScenes(channel.id, project.id, unsaved ?? (readOnly ? plan : null), scenes, null);
      setImages((all) => ({ ...all, ...Object.fromEntries(drawn.images) }));
      setFindings((all) => [...all.filter((f) => !scenes.includes(f.scene ?? 0)), ...drawn.findings]);
    });
  return (
    <>
      <button className="button" disabled={busy || !canDraw} onClick={() => draw(plan.scenes.map((s) => s.number))}>
        {busy ? "Desenhando…" : "Desenhar todas as cenas"}
      </button>
      <ErrorNote message={error} />
      <Findings items={findings} />
      <div>
        {plan.scenes.map((scene, i) => (
          <article key={i} className="scene" aria-label={`Cena ${scene.number}`}>
            <div className="scene-head">
              <h3>Cena {scene.number}, {scene.duration_seconds} s, {TRANSITIONS[scene.transition].toLowerCase()}</h3>
              <div className="actions">
                <button className="button" aria-label={`Desenhar cena ${scene.number}`} disabled={busy || !canDraw} onClick={() => draw([scene.number])}>
                  Desenhar
                </button>
                {!readOnly && (
                  <button
                    className="button"
                    aria-label={`${editing === i ? "Fechar" : "Editar"} cena ${scene.number}`}
                    onClick={() => setEditing(editing === i ? null : i)}
                  >
                    {editing === i ? "Fechar" : "Editar"}
                  </button>
                )}
              </div>
            </div>
            <div className="shot">
              <div className="shot-image">
                {images[scene.number] ? <img src={images[scene.number]} alt={`Cena ${scene.number}`} /> : "Ainda não desenhada"}
              </div>
              <div className="row-main">
                <p>{scene.narration || <span className="muted">Sem narração</span>}</p>
                {scene.narration && (
                  <Narration
                    channel={channel}
                    project={project}
                    scene={scene}
                    plan={unsaved ?? (readOnly ? plan : null)}
                    full={plan}
                    onScene={readOnly || !varies ? undefined : (s) => onScene(i, s)}
                  />
                )}
                {scene.narration_file && <span className="path">Gravação: {scene.narration_file}</span>}
                <ul className="bullets muted">{scene.layers.map((l, n) => <li key={n}>{describe(l)}</li>)}</ul>
              </div>
            </div>
            {editing === i && <SceneEditor scene={scene} assets={assets} onChange={(s) => onScene(i, s)} />}
          </article>
        ))}
      </div>
    </>
  );
}

function Narration({ channel, project, scene, plan, full, onScene }: {
  channel: Channel;
  project: Project;
  scene: PlanScene;
  plan: PlanDoc | null;
  full: PlanDoc;
  onScene?: (scene: PlanScene) => void;
}) {
  const [sound, setSound] = useState("");
  const [step, setStep] = useState("");
  const { busy, error, run } = useAction();
  useEffect(() => setSound(""), [scene.narration, scene.narration_file, scene.narration_take]);
  const speak = (content: PlanDoc | null) =>
    run(async () => {
      setStep("Preparando a voz");
      setSound(await api.speakScene(channel.id, project.id, content, scene.number, (s) => setStep(s.step)));
    });
  const again = async () => {
    const next = { ...scene, narration_take: (scene.narration_take ?? 0) + 1 };
    onScene?.(next);
    await speak({ ...full, scenes: full.scenes.map((s) => (s.number === scene.number ? next : s)) });
  };
  return (
    <>
      <div className="actions">
        <button className="button" disabled={busy} aria-label={`Ouvir narração da cena ${scene.number}`} onClick={() => speak(plan)}>
          Ouvir narração
        </button>
        {onScene && !scene.narration_file && (
          <button className="button" disabled={busy} aria-label={`Refazer narração da cena ${scene.number}`} onClick={again}>
            Refazer narração
          </button>
        )}
      </div>
      {busy && <p className="muted" role="status">{step}…</p>}
      {sound && <audio controls autoPlay src={sound} />}
      <ErrorNote message={error} />
    </>
  );
}

function SceneEditor({ scene, assets, onChange }: { scene: PlanScene; assets: Asset[]; onChange: (s: PlanScene) => void }) {
  const [json, setJson] = useState(() => JSON.stringify(scene.layers, null, 2));
  const [invalid, setInvalid] = useState<string | null>(null);
  const audio = assets.filter((a) => a.kind === "audio");
  const images = assets.filter((a) => a.kind === "image");
  const setLayers = (layers: Layer[]) => {
    setJson(JSON.stringify(layers, null, 2));
    setInvalid(null);
    onChange({ ...scene, layers });
  };
  return (
    <div className="plain">
      <div className="field-row">
        <label className="field">
          Duração mínima em segundos
          <input
            type="number" min={0.5} max={600} step={0.5}
            value={scene.duration_seconds || ""}
            onChange={(e) => onChange({ ...scene, duration_seconds: Number(e.target.value) })}
          />
        </label>
        <label className="field">
          Entrada da cena
          <select value={scene.transition} onChange={(e) => onChange({ ...scene, transition: e.target.value as PlanScene["transition"] })}>
            {Object.entries(TRANSITIONS).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </select>
        </label>
        <label className="field">
          Narração gravada
          <select value={scene.narration_file ?? ""} onChange={(e) => onChange({ ...scene, narration_file: e.target.value || null })}>
            <option value="">Usar a voz configurada</option>
            {audio.map((a) => <option key={a.path} value={a.path}>{a.path.split("/").at(-1)}</option>)}
          </select>
        </label>
        <label className="field">
          Efeito sonoro no início
          <select
            value={scene.sound_effects[0]?.file ?? ""}
            onChange={(e) => {
              const rest = scene.sound_effects.slice(1);
              onChange({
                ...scene,
                sound_effects: e.target.value ? [{ ...(scene.sound_effects[0] ?? { at: 0, volume: 1 }), file: e.target.value }, ...rest] : rest,
              });
            }}
          >
            <option value="">Nenhum</option>
            {audio.map((a) => <option key={a.path} value={a.path}>{a.path.split("/").at(-1)}</option>)}
          </select>
        </label>
      </div>
      <div className="actions">
        <button
          type="button"
          className="button"
          onClick={() =>
            setLayers([...scene.layers, { type: "text", text: "Novo texto", x: 8, y: 30, w: 84, h: 30, size: 11, font: "display", align: "center", reveal: "words" }])
          }
        >
          Adicionar texto
        </button>
        {images.length > 0 && (
          <select
            aria-label="Adicionar imagem"
            value=""
            onChange={(e) => {
              // A imagem entra logo acima do fundo, para não cobrir os textos.
              const at = scene.layers.findLastIndex((l) => l.type === "fill") + 1;
              const layers = [...scene.layers];
              layers.splice(at, 0, { type: "image", src: e.target.value, fit: "cover", motion: "zoom_in" });
              setLayers(layers);
            }}
          >
            <option value="" disabled>Adicionar imagem</option>
            {images.map((a) => <option key={a.path} value={a.path}>{a.path.split("/").at(-1)}</option>)}
          </select>
        )}
      </div>
      <label className="field">
        Camadas, de trás para a frente
        <textarea
          className="code"
          rows={14}
          spellCheck={false}
          value={json}
          onChange={(e) => {
            setJson(e.target.value);
            try {
              const layers = JSON.parse(e.target.value);
              if (!Array.isArray(layers)) throw new Error("use uma lista entre colchetes");
              setInvalid(null);
              onChange({ ...scene, layers });
            } catch (err) {
              setInvalid(`JSON incompleto ou inválido: ${err instanceof Error ? err.message : err}. A última versão válida foi mantida.`);
            }
          }}
        />
      </label>
      <p className="muted">O formato das camadas está na Skill Video Production, na biblioteca global.</p>
      <ErrorNote message={invalid} />
    </div>
  );
}

const PACES: [number, string][] = [[230, "Rápido"], [260, "Acelerado"], [300, "Muito acelerado"]];

function StyleForm({ plan, assets, onChange }: { plan: PlanDoc; assets: Asset[]; onChange: (p: PlanDoc) => void }) {
  const audio = assets.filter((a) => a.kind === "audio");
  const color = (key: keyof PlanDoc["style"], label: string) => (
    <label className="field">
      {label}
      <input type="color" value={plan.style[key]} onChange={(e) => onChange({ ...plan, style: { ...plan.style, [key]: e.target.value } })} />
    </label>
  );
  return (
    <section>
      <h2>Estilo e som</h2>
      <div className="form">
        <div className="field-row">
          {color("background", "Fundo")}
          {color("text", "Texto")}
          {color("accent", "Destaque")}
        </div>
        <label className="check">
          <input type="checkbox" checked={plan.captions} onChange={(e) => onChange({ ...plan, captions: e.target.checked })} />
          Mostrar legendas da narração
        </label>
        <label className="field">
          Ritmo da narração
          <select value={plan.pace ?? ""} onChange={(e) => onChange({ ...plan, pace: e.target.value ? Number(e.target.value) : null })}>
            <option value="">Natural da voz</option>
            {plan.pace && !PACES.some(([pace]) => pace === plan.pace) && (
              <option value={plan.pace}>Como no molde, {Math.round(plan.pace)} palavras por minuto</option>
            )}
            {PACES.map(([pace, name]) => <option key={pace} value={pace}>{name}, {pace} palavras por minuto</option>)}
          </select>
        </label>
        <label className="field">
          Trilha
          <select
            value={plan.music?.file ?? ""}
            onChange={(e) =>
              onChange({ ...plan, music: e.target.value ? { file: e.target.value, volume: plan.music?.volume ?? 0.25 } : null })
            }
          >
            <option value="">{audio.length === 0 ? "Nenhuma. Adicione áudio em Assets" : "Nenhuma"}</option>
            {audio.map((a) => <option key={a.path} value={a.path}>{a.path.split("/").at(-1)}</option>)}
          </select>
        </label>
        {plan.music && (
          <label className="field">
            Volume da trilha, {Math.round(plan.music.volume * 100)}%
            <input
              type="range" min={0} max={1} step={0.05} value={plan.music.volume}
              onChange={(e) => onChange({ ...plan, music: { ...plan.music!, volume: Number(e.target.value) } })}
            />
          </label>
        )}
      </div>
    </section>
  );
}

function Package({ channel, project, canDraw, renders, onAsk }: {
  channel: Channel;
  project: Project;
  canDraw: boolean;
  renders: number;
  onAsk: (text: string) => void;
}) {
  const { running } = useChat(channel.id);
  const [doc, setDoc] = useState<PackageDoc | null>(null);
  const [saved, setSaved] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [tags, setTags] = useState("");
  const [image, setImage] = useState<string | null>(null);
  const [findings, setFindings] = useState<Finding[]>([]);
  const [message, setMessage] = useState("");
  const { busy, error, run } = useAction();

  useEffect(() => {
    if (dirty) return;
    void run(async () => {
      const view = await api.getPackage(channel.id, project.id);
      setDoc(view.doc);
      setTags(view.doc.tags.join(", "));
      setSaved(view.version !== null);
      // O número no fim evita a imagem antiga guardada pelo navegador.
      setImage(`${await mediaUrl("thumbnail", channel.id, project.id)}?${Date.now()}`);
    });
  }, [channel, renders]);
  if (!doc) return <ErrorNote message={error} />;

  const change = (next: Partial<PackageDoc>) => {
    setDirty(true);
    setMessage("");
    setDoc({ ...doc, ...next });
  };
  const full = (): PackageDoc => ({ ...doc, tags: tags.split(",").map((t) => t.trim()).filter(Boolean) });
  const draw = (keep: boolean) => async () => {
    const drawn = await api.drawThumbnail(channel.id, project.id, full(), keep);
    setImage(drawn.images[0][1]);
    setFindings(drawn.findings);
  };
  return (
    <section aria-label="Publicação">
      <h2>Publicação</h2>
      <p className="muted">{saved ? "Título, descrição e thumbnail do vídeo." : "Sugestão a partir do roteiro. Revise e salve."}</p>
      <div className="actions">
        <button
          className="button"
          disabled={running}
          onClick={() => onAsk(`Prepare o pacote de publicação do vídeo ${project.number}, "${project.title}", com a Skill content-packaging.`)}
        >
          Pedir ao assistente
        </button>
      </div>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            await api.savePackage(channel.id, project.id, full());
            setDirty(false);
            setSaved(true);
            setMessage("Pacote salvo");
            if (canDraw) await draw(true)();
          });
        }}
      >
        <label className="field">
          Título para publicar
          <input value={doc.title} maxLength={100} onChange={(e) => change({ title: e.target.value })} />
        </label>
        {doc.alternatives.length > 0 && (
          <label className="field">
            Outras opções
            <select value="" onChange={(e) => change({ title: e.target.value, alternatives: [doc.title, ...doc.alternatives.filter((a) => a !== e.target.value)] })}>
              <option value="" disabled>Trocar o título</option>
              {doc.alternatives.map((a) => <option key={a} value={a}>{a}</option>)}
            </select>
          </label>
        )}
        <label className="field">
          Descrição para publicar
          <textarea rows={6} maxLength={5000} value={doc.description} onChange={(e) => change({ description: e.target.value })} />
        </label>
        <label className="field">
          Tags
          <input
            value={tags}
            onChange={(e) => {
              setTags(e.target.value);
              change({});
            }}
          />
        </label>
        {doc.chapters.map((c, i) => (
          <label key={i} className="field">
            Capítulo em {clock(c.seconds)}
            <input
              value={c.label}
              onChange={(e) => change({ chapters: doc.chapters.map((x, n) => (n === i ? { ...x, label: e.target.value } : x)) })}
            />
          </label>
        ))}
        {image && <img className="thumb" src={image} alt="Thumbnail" onError={() => setImage(null)} />}
        <div className="actions"><FileActions url={image} name={fileName(doc.title, "-thumbnail.png")} /></div>
        <Findings items={findings} />
        <ErrorNote message={error} />
        <div className="actions">
          <button className="button primary" disabled={busy || !doc.title.trim()}>{busy ? "Trabalhando…" : "Salvar pacote"}</button>
          <button type="button" className="button" disabled={busy || !canDraw} onClick={() => run(draw(false))}>Ver thumbnail</button>
          <button
            type="button"
            className="button"
            disabled={busy || renders === 0 || dirty}
            onClick={() =>
              run(async () => {
                const files = await api.exportVideo(channel.id, project.id);
                setMessage(`Exportado: ${files.join(", ")}`);
              })
            }
          >
            Exportar
          </button>
        </div>
        {message && <p role="status" className="ok">{message}</p>}
      </form>
    </section>
  );
}
