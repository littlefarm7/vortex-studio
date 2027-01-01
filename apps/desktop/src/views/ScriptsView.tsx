import { useEffect, useState } from "react";
import { api, type Channel, type Claim, type Format, type Scene, type Script, type ScriptDoc, type ScriptView, type Section, type StoryboardView } from "../api";
import { useChat } from "../assistant";
import { ErrorNote, formatDate, Page, useAction } from "../ui";
import { ActionMenu, MenuItem } from "./ActionMenu";

const SECTIONS: Record<Section, string> = {
  hook: "Gancho",
  intro: "Introdução",
  development: "Desenvolvimento",
  climax: "Clímax",
  ending: "Encerramento",
};

const newScene = (section: Section): Scene => ({
  number: 0, section, narration: "", on_screen_text: "", visual: "", direction: "",
  duration_seconds: 6, sound_effects: [], music: "", assets: [], claims: [],
});

export const clock = (seconds: number) =>
  `${Math.floor(Math.round(seconds) / 60)}:${String(Math.round(seconds) % 60).padStart(2, "0")}`;

type Open = { id: number } | { doc: ScriptDoc } | null;

export function ScriptsView({ channel, onChanged, onAsk }: {
  channel: Channel;
  onChanged: () => Promise<void>;
  onAsk: (text: string) => void;
}) {
  const { running } = useChat(channel.id);
  const [scripts, setScripts] = useState<Script[] | null>(null);
  const [open, setOpen] = useState<Open>(null);
  const [creating, setCreating] = useState(false);
  const { error, run } = useAction();
  useEffect(() => void run(async () => setScripts(await api.listScripts(channel.id))), [channel, open]);

  if (open) {
    return (
      <ScriptPage
        key={"id" in open ? open.id : "novo"}
        channel={channel}
        id={"id" in open ? open.id : null}
        initial={"doc" in open ? open.doc : null}
        onCreated={(id) => setOpen({ id })}
        onChanged={onChanged}
        onAsk={onAsk}
        onBack={() => setOpen(null)}
      />
    );
  }
  if (creating) {
    return (
      <NewScript
        running={running}
        onCancel={() => setCreating(false)}
        onManual={(doc) => {
          setCreating(false);
          setOpen({ doc });
        }}
        onAsk={(text) => {
          setCreating(false);
          onAsk(text);
        }}
      />
    );
  }
  return (
    <Page title="Roteiros" actions={<button className="button primary" onClick={() => setCreating(true)}>Novo roteiro</button>}>
      <ErrorNote message={error} />
      {scripts?.length === 0 && <p>Nenhum roteiro. Crie um ou peça o roteiro de uma pauta aprovada.</p>}
      <ul className="rows">
        {scripts?.map((s) => (
          <li key={s.id}>
            <div className="row-main">
              <strong>{s.title}</strong>
              <span className="muted">
                Versão {s.version}, alterada em {formatDate(s.updated_at)}{s.project_id ? ". Ligado a um vídeo" : ""}
              </span>
              <span className="path">Scripts/{s.dir_name}</span>
            </div>
            <button className="button" aria-label={`Abrir ${s.title}`} onClick={() => setOpen({ id: s.id })}>Abrir</button>
            <ActionMenu label={`Ações de ${s.title}`}>
              <MenuItem onSelect={() => setOpen({ id: s.id })}>Abrir</MenuItem>
              <MenuItem danger onSelect={() => {
                if (window.confirm(`Mover o roteiro “${s.title}” para a lixeira?`)) {
                  void run(async () => {
                    await api.deleteScript(channel.id, s.id);
                    setScripts(await api.listScripts(channel.id));
                  });
                }
              }}>Mover para a lixeira</MenuItem>
            </ActionMenu>
          </li>
        ))}
      </ul>
    </Page>
  );
}

function NewScript({ running, onCancel, onManual, onAsk }: {
  running: boolean;
  onCancel: () => void;
  onManual: (doc: ScriptDoc) => void;
  onAsk: (text: string) => void;
}) {
  const [title, setTitle] = useState("");
  const [format, setFormat] = useState<Format>("16:9");
  const [minutes, setMinutes] = useState("8");
  const [story, setStory] = useState("");
  const seconds = Math.round(Number(minutes.replace(",", ".")) * 60);
  const valid = title.trim() !== "" && seconds >= 5 && seconds <= 14400;
  const hasStory = story.trim().length > 0;
  return (
    <Page title="Novo roteiro">
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          if (hasStory) {
            onAsk(`Transforme a história abaixo em um roteiro em cenas curtas para vídeo, em ${format}, com cerca de ${seconds} segundos, usando a Skill scriptwriting. Divida a história em gancho, introdução, desenvolvimento, clímax e encerramento. Em cada cena, escreva a narração, o texto na tela, uma descrição visual concreta (o que aparece no quadro), a direção de câmera e a duração. Grave com save_script para que o Vortex gere também o storyboard visual em storyboard.json e storyboard.html. No fim, diga o título, o número de cenas e que o storyboard está disponível no roteiro.\n\nHistória:\n${story.trim()}`);
            return;
          }
          onAsk(`Escreva um roteiro sobre "${title.trim()}", em ${format}, com ${seconds} segundos, com a Skill scriptwriting.`);
        }}
      >
        <label className="field">
          Tema ou título
          <input value={title} maxLength={200} onChange={(e) => setTitle(e.target.value)} />
        </label>
        <div className="field-row">
          <label className="field">
            Proporção
            <select value={format} onChange={(e) => setFormat(e.target.value as Format)}>
              <option value="16:9">16:9</option>
              <option value="9:16">9:16</option>
            </select>
          </label>
          <label className="field">
            Duração em minutos
            <input inputMode="decimal" value={minutes} onChange={(e) => setMinutes(e.target.value)} />
          </label>
        </div>
        <label className="field">
          História pronta (opcional)
          <textarea
            rows={6}
            value={story}
            onChange={(e) => setStory(e.target.value)}
            placeholder="Cole ou escreva a história que será transformada em cenas e em um storyboard visual."
          />
        </label>
        <p className="muted">Com uma história pronta, o assistente a divide em cenas e o Vortex desenha o storyboard visual de cada uma.</p>
        <div className="actions">
          <button className="button primary" disabled={!valid || running}>{hasStory ? "Fazer storyboard da história" : "Pedir ao assistente"}</button>
          <button
            type="button"
            className="button"
            disabled={!valid}
            onClick={() => onManual({ title: title.trim(), format, target_seconds: seconds, summary: story.trim(), scenes: [newScene("hook")] })}
          >
            Escrever manualmente
          </button>
          <button type="button" className="button" onClick={onCancel}>Cancelar</button>
        </div>
      </form>
    </Page>
  );
}

function ScriptPage({ channel, id, initial, onCreated, onChanged, onAsk, onBack }: {
  channel: Channel;
  id: number | null;
  initial: ScriptDoc | null;
  onCreated: (id: number) => void;
  onChanged: () => Promise<void>;
  onAsk: (text: string) => void;
  onBack: () => void;
}) {
  const { running } = useChat(channel.id);
  const [view, setView] = useState<ScriptView | null>(null);
  const [version, setVersion] = useState<number | null>(null);
  const [draft, setDraft] = useState<ScriptDoc | null>(initial);
  const [editing, setEditing] = useState<number | null>(initial ? 0 : null);
  const [board, setBoard] = useState<StoryboardView | null>(null);
  const [message, setMessage] = useState("");
  const { busy, error, run } = useAction();

  const load = async (v: number | null = version) => {
    if (id !== null) setView(await api.getScript(channel.id, id, v));
  };
  // Atualiza quando o agente grava uma versão. O rascunho em edição não se perde.
  useEffect(() => void run(() => load()), [channel, version]);

  const doc = draft ?? view?.doc;
  if (!doc) {
    return (
      <Page title="Roteiro" actions={<button className="button" onClick={onBack}>Voltar aos roteiros</button>}>
        <ErrorNote message={error} />
      </Page>
    );
  }
  const script = view?.script;
  if (board) {
    return <StoryboardPage channel={channel} view={board} onBack={() => setBoard(null)} />;
  }
  const old = view !== null && script !== undefined && view.version !== script.version;
  const total = doc.scenes.reduce((sum, s) => sum + s.duration_seconds, 0);

  const save = (content: ScriptDoc, notes: string, done: string) =>
    run(async () => {
      setMessage("");
      const saved = await api.saveScript(channel.id, { id, topic_id: script?.topic_id ?? null, doc: content, notes });
      setDraft(null);
      setEditing(null);
      if (id === null) return onCreated(saved.script.id);
      setVersion(null);
      await load(null);
      setMessage(done);
    });
  const setScene = (index: number, scene: Scene) =>
    setDraft({ ...doc, scenes: doc.scenes.map((s, i) => (i === index ? scene : s)) });
  const move = (index: number, by: number) => {
    const scenes = [...doc.scenes];
    const [scene] = scenes.splice(index, 1);
    scenes.splice(index + by, 0, scene);
    setDraft({ ...doc, scenes });
    setEditing(null);
  };

  return (
    <Page title={doc.title} actions={<button className="button" onClick={onBack}>Voltar aos roteiros</button>}>
      <p>
        {doc.format}, {doc.scenes.length} {doc.scenes.length === 1 ? "cena" : "cenas"}, {clock(total)} de {clock(doc.target_seconds)} pretendidos
        {script && `. Versão ${view!.version}${old ? `, a atual é a ${script.version}` : ""}`}
      </p>
      <div className="beats">
        {doc.scenes.map((s, i) => (
          <button
            key={i}
            style={{ flexGrow: Math.max(s.duration_seconds, 0.1) }}
            aria-label={`Ir para a cena ${i + 1}`}
            title={`Cena ${i + 1}: ${SECTIONS[s.section]}, ${s.duration_seconds} s`}
            onClick={() => document.getElementById(`cena-${i}`)?.scrollIntoView({ block: "start" })}
          />
        ))}
      </div>
      {doc.summary && <p className="lead">{doc.summary}</p>}
      <ErrorNote message={error} />
      <p role="status" className={message ? "toast ok" : undefined}>{message}</p>
      <div className="actions">
        {draft && (
          <>
            <button className="button primary" disabled={busy} onClick={() => save(draft, "", "Nova versão salva")}>
              {id === null ? "Salvar roteiro" : "Salvar nova versão"}
            </button>
            <button
              className="button"
              disabled={busy}
              onClick={() => {
                if (id === null) return onBack();
                setDraft(null);
                setEditing(null);
              }}
            >
              Descartar
            </button>
          </>
        )}
        {old && !draft && (
          <button className="button primary" disabled={busy} onClick={() => save(view.doc, `Restaurada da versão ${view.version}`, `Versão ${view.version} restaurada`)}>
            Restaurar esta versão
          </button>
        )}
        {script && !draft && (
          <button
            className="button primary"
            disabled={busy || running}
            onClick={() => run(async () => setBoard(await api.getStoryboard(channel.id, script.id, view!.version)))}
          >
            {busy ? "Montando storyboard…" : "Ver storyboard"}
          </button>
        )}
        {script && !draft && !old && (
          <>
            <button
              className="button"
              disabled={running}
              onClick={() => onAsk(`Revise o roteiro ${script.id}, "${script.title}", com a Skill scriptwriting. Corrija os problemas e grave uma nova versão.`)}
            >
              Pedir revisão ao assistente
            </button>
            {script.project_id === null && (
              <button
                className="button"
                disabled={busy || channel.folder_status !== "available"}
                onClick={() =>
                  run(async () => {
                    const video = await api.createScriptVideo(channel.id, script.id);
                    await onChanged();
                    await load();
                    setMessage(`Vídeo criado em Projects/${video.dir_name}`);
                  })
                }
              >
                Criar vídeo
              </button>
            )}
          </>
        )}
      </div>
      {!draft && view && view.issues.length > 0 && (
        <section>
          <h2>Pontos a conferir</h2>
          <ul className="bullets">
            {view.issues.map((i, n) => (
              <li key={n} className={i.severity === "error" ? "bad" : "warn"}>{i.scene ? `Cena ${i.scene}: ` : ""}{i.message}</li>
            ))}
          </ul>
        </section>
      )}

      <div>
        {doc.scenes.map((scene, i) => (
          <article key={i} className="scene" id={`cena-${i}`} aria-label={`Cena ${i + 1}`}>
            <div className="scene-head">
              <h3>Cena {i + 1}: {SECTIONS[scene.section]}, {scene.duration_seconds} s</h3>
              {!old && (
                <div className="actions">
                  <button className="button" aria-label={`Subir cena ${i + 1}`} disabled={i === 0} onClick={() => move(i, -1)}>Subir</button>
                  <button className="button" aria-label={`Descer cena ${i + 1}`} disabled={i === doc.scenes.length - 1} onClick={() => move(i, 1)}>Descer</button>
                  <button className="button" aria-label={`${editing === i ? "Fechar" : "Editar"} cena ${i + 1}`} onClick={() => setEditing(editing === i ? null : i)}>
                    {editing === i ? "Fechar" : "Editar"}
                  </button>
                  <button
                    className="button"
                    aria-label={`Excluir cena ${i + 1}`}
                    disabled={doc.scenes.length === 1}
                    onClick={() => {
                      setDraft({ ...doc, scenes: doc.scenes.filter((_, n) => n !== i) });
                      setEditing(null);
                    }}
                  >
                    Excluir
                  </button>
                </div>
              )}
            </div>
            {editing === i && !old ? <SceneForm scene={scene} onChange={(s) => setScene(i, s)} /> : <SceneText scene={scene} />}
          </article>
        ))}
      </div>
      {!old && (
        <button
          className="button"
          onClick={() => {
            setDraft({ ...doc, scenes: [...doc.scenes, newScene("development")] });
            setEditing(doc.scenes.length);
          }}
        >
          Adicionar cena
        </button>
      )}

      {view && (
        <section>
          <h2>Versões</h2>
          <ul className="rows">
            {view.versions.map((v) => (
              <li key={v.number}>
                <div className="row-main">
                  <strong>Versão {v.number}{v.number === script?.version ? ", atual" : ""}</strong>
                  <span className="muted">{v.author === "agent" ? "Escrita pelo agente" : "Escrita por você"} em {formatDate(v.created_at)}</span>
                  {v.notes && <span>{v.notes}</span>}
                </div>
                <button
                  className="button"
                  aria-label={`Ver versão ${v.number}`}
                  disabled={v.number === view.version || draft !== null}
                  onClick={() => setVersion(v.number === script?.version ? null : v.number)}
                >
                  {v.number === view.version ? "Aberta" : "Ver"}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Page>
  );
}

function StoryboardPage({ channel, view, onBack }: {
  channel: Channel;
  view: StoryboardView;
  onBack: () => void;
}) {
  const { busy, error, run } = useAction();
  const panels = view.board.storyboard.panels;
  return (
    <Page
      title={`Storyboard — ${view.doc.title}`}
      actions={
        <>
          <button className="button" onClick={onBack}>Voltar ao roteiro</button>
          <button
            className="button primary"
            disabled={busy}
            onClick={() => run(() => api.openScriptStoryboard(channel.id, view.script.id))}
          >
            Abrir página do storyboard
          </button>
        </>
      }
    >
      <p>
        {view.doc.format}, {panels.length} {panels.length === 1 ? "quadro" : "quadros"}, {clock(view.board.total_seconds)} · roteiro versão {view.version}.
        Cada quadro é desenhado a partir da descrição visual e da direção da cena. A página HTML também permite imprimir.
      </p>
      <ErrorNote message={error} />
      <div className="storyboard-grid">
        {panels.map((panel) => (
          <article key={panel.number} className="storyboard-panel" aria-label={`Quadro ${panel.number}`}>
            <div className="storyboard-sketch" dangerouslySetInnerHTML={{ __html: panel.sketch_svg }} />
            <div className="storyboard-info">
              <h3>Quadro {panel.number} · {panel.section_label}</h3>
              <div className="storyboard-badges">
                <span>{panel.shot}</span><span>{panel.camera}</span><span>{panel.transition}</span>
                <span>{clock(panel.start_seconds)} – {clock(panel.end_seconds)}</span>
              </div>
              {panel.narration && <p className="storyboard-narration">{panel.narration}</p>}
              {panel.on_screen_text && <p><b>Texto na tela:</b> {panel.on_screen_text}</p>}
              {panel.visual && <p><b>Visual:</b> {panel.visual}</p>}
              {panel.direction && <p><b>Direção:</b> {panel.direction}</p>}
              {panel.assets.length > 0 && <p><b>Materiais:</b> {panel.assets.join(", ")}</p>}
              <details>
                <summary>Prompt para gerar este quadro</summary>
                <p className="muted">{panel.image_prompt}</p>
              </details>
            </div>
          </article>
        ))}
      </div>
    </Page>
  );
}

function SceneText({ scene }: { scene: Scene }) {
  const facts: [string, string][] = [
    ["Texto na tela", scene.on_screen_text],
    ["Visual", scene.visual],
    ["Direção", scene.direction],
    ["Efeitos", scene.sound_effects.join(", ")],
    ["Trilha", scene.music],
    ["Materiais", scene.assets.join(", ")],
  ];
  return (
    <>
      {scene.narration ? <p className="narration">{scene.narration}</p> : <p className="muted">Sem narração</p>}
      <dl>
        {facts.filter(([, v]) => v).map(([label, value]) => (
          <div key={label} className="fact"><dt>{label}</dt><dd>{value}</dd></div>
        ))}
        {scene.claims.map((c, i) => (
          <div key={i} className="fact">
            <dt>{c.status === "confirmed" ? "Fato confirmado" : "Fato incerto"}</dt>
            <dd>{c.text} ({c.sources.length > 0 ? `fontes: ${c.sources.join(", ")}` : "sem fonte"})</dd>
          </div>
        ))}
      </dl>
    </>
  );
}

const list = (text: string) => text.split(",").map((t) => t.trim()).filter(Boolean);

/** Campo de lista: guarda o texto digitado para não apagar a vírgula no meio da digitação. */
function ListInput({ label, value, onChange }: { label: string; value: string[]; onChange: (v: string[]) => void }) {
  const [text, setText] = useState(value.join(", "));
  return (
    <label className="field">
      {label}
      <input
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          onChange(list(e.target.value));
        }}
      />
    </label>
  );
}

function SceneForm({ scene, onChange }: { scene: Scene; onChange: (s: Scene) => void }) {
  const set = (change: Partial<Scene>) => onChange({ ...scene, ...change });
  const setClaim = (index: number, change: Partial<Claim>) =>
    set({ claims: scene.claims.map((c, i) => (i === index ? { ...c, ...change } : c)) });
  return (
    <div className="plain">
      <div className="field-row">
        <label className="field">
          Parte
          <select value={scene.section} onChange={(e) => set({ section: e.target.value as Section })}>
            {Object.entries(SECTIONS).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </select>
        </label>
        <label className="field">
          Duração em segundos
          <input
            type="number" min={0.5} max={600} step={0.5}
            value={scene.duration_seconds || ""}
            onChange={(e) => set({ duration_seconds: Number(e.target.value) })}
          />
        </label>
      </div>
      <label className="field">
        Narração
        <textarea rows={3} value={scene.narration} onChange={(e) => set({ narration: e.target.value })} />
      </label>
      <label className="field">
        Texto na tela
        <input value={scene.on_screen_text} onChange={(e) => set({ on_screen_text: e.target.value })} />
      </label>
      <label className="field">
        Descrição visual
        <textarea rows={2} value={scene.visual} onChange={(e) => set({ visual: e.target.value })} />
      </label>
      <label className="field">
        Direção audiovisual
        <textarea rows={2} value={scene.direction} onChange={(e) => set({ direction: e.target.value })} />
      </label>
      <div className="field-row">
        <ListInput label="Efeitos sonoros" value={scene.sound_effects} onChange={(v) => set({ sound_effects: v })} />
        <label className="field">
          Trilha sonora
          <input value={scene.music} onChange={(e) => set({ music: e.target.value })} />
        </label>
        <ListInput label="Materiais necessários" value={scene.assets} onChange={(v) => set({ assets: v })} />
      </div>
      <fieldset className="field">
        <legend>Fatos</legend>
        {scene.claims.map((claim, i) => (
          <div key={`${scene.claims.length}-${i}`} className="claim">
            <label className="field">
              Afirmação
              <input value={claim.text} onChange={(e) => setClaim(i, { text: e.target.value })} />
            </label>
            <label className="field">
              Situação
              <select value={claim.status} onChange={(e) => setClaim(i, { status: e.target.value as Claim["status"] })}>
                <option value="confirmed">Confirmado</option>
                <option value="uncertain">Incerto</option>
              </select>
            </label>
            <ListInput
              label="Nº das fontes"
              value={claim.sources.map(String)}
              onChange={(v) => setClaim(i, { sources: v.map(Number).filter(Number.isInteger) })}
            />
            <button type="button" className="button" onClick={() => set({ claims: scene.claims.filter((_, n) => n !== i) })}>Remover</button>
          </div>
        ))}
        <button type="button" className="button" onClick={() => set({ claims: [...scene.claims, { text: "", status: "uncertain", sources: [] }] })}>
          Adicionar fato
        </button>
      </fieldset>
    </div>
  );
}
