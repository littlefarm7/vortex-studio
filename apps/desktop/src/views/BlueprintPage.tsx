import { useEffect, useState } from "react";
import { api, type BlueprintView, type Channel, type Interpretation, type Technique } from "../api";
import { useChat } from "../assistant";
import { ErrorNote, formatDate, number, Page, useAction } from "../ui";

const VISUAL: [string, string][] = [
  ["composition", "Composição"], ["typography", "Tipografia"], ["colors", "Cores"], ["lighting", "Iluminação"],
  ["camera", "Câmera"], ["animation", "Animação"], ["transitions", "Transições"], ["effects", "Efeitos"],
  ["graphics", "Elementos gráficos"], ["aesthetic", "Estética"],
];
const NARRATIVE: [string, string][] = [
  ["hook", "Gancho"], ["introduction", "Introdução"], ["development", "Desenvolvimento"], ["climax", "Clímax"],
  ["ending", "Encerramento"], ["narration_and_image", "Narração e imagem"],
];
const SOUND: [string, string][] = [
  ["narration", "Narração"], ["music", "Trilha"], ["effects", "Efeitos"], ["ambience", "Ambiência"], ["sync", "Sincronização"],
];

export function BlueprintPage({ channel, id, backLabel, onBack, onAsk }: {
  channel: Channel;
  id: number;
  /** Sem ele, a página não tem botão de voltar. */
  backLabel?: string;
  onBack?: () => void;
  onAsk: (text: string) => void;
}) {
  const { running } = useChat(channel.id);
  const [view, setView] = useState<BlueprintView | null>(null);
  const [version, setVersion] = useState<number | null>(null);
  const [editing, setEditing] = useState(false);
  const [message, setMessage] = useState("");
  const { busy, error, run } = useAction();
  const load = async (v: number | null = version) => setView(await api.getBlueprint(channel.id, id, v));
  useEffect(() => void run(() => load()), [channel, id, version]);

  const back = onBack && <button className="button" onClick={onBack}>{backLabel}</button>;
  if (!view) return <Page title="Blueprint" actions={back}><ErrorNote message={error} /></Page>;
  const { blueprint, doc } = view;
  const old = view.version !== blueprint.version;
  const references = doc.measured.references.map((r) => r.id);

  const save = (title: string, interpretation: Interpretation, notes: string, done: string) =>
    run(async () => {
      setMessage("");
      await api.saveBlueprint(channel.id, { id, title, references, interpretation, notes });
      setEditing(false);
      setVersion(null);
      await load(null);
      setMessage(done);
    });
  const act = (action: () => Promise<string>) =>
    run(async () => {
      setMessage("");
      const done = await action();
      await load();
      setMessage(done);
    });

  if (editing) {
    return (
      <BlueprintForm
        title={doc.title}
        initial={doc.interpretation}
        busy={busy}
        error={error}
        onCancel={() => setEditing(false)}
        onSave={(title, i, notes) => save(title, i, notes, "Nova versão salva")}
      />
    );
  }

  const m = doc.measured;
  const i = doc.interpretation;
  const facts: [string, string | null][] = [
    ["Plano típico", `${number(m.shot_median_seconds)} s, entre ${number(m.shot_shortest_seconds)} e ${number(m.shot_longest_seconds)} s`],
    ["Cortes por minuto", number(m.cuts_per_minute)],
    ["Imagem", `Brilho ${number(m.brightness, 0)}, contraste ${number(m.contrast, 0)}, saturação ${number(m.saturation, 0)}, de 0 a 100`],
    ["Imagem parada", m.still_share == null ? null : `${Math.round(m.still_share * 100)}% do tempo; maior trecho, ${number(m.longest_still ?? 0)} s`],
    ["Primeira mudança forte", m.first_change == null ? null : `${number(m.first_change)} s`],
    ["Volume", m.loudness === null ? null : `${number(m.loudness)} LUFS`],
    ["Fala", m.words_per_minute === null ? null : `${Math.round(m.words_per_minute)} palavras por minuto`],
  ];
  return (
    <Page title={doc.title} actions={back}>
      <p className="muted">
        Versão {view.version}{old ? `, a atual é a ${blueprint.version}` : ""}. Baseado em{" "}
        {m.references.map((r) => r.title).join("; ")}.
      </p>
      {blueprint.is_mold && <span className="state ok">Molde do canal</span>}
      {blueprint.skill_id && <p className="muted">Este molde é uma Skill do canal, e o assistente a segue ao produzir. Cada mudança aqui atualiza a Skill.</p>}
      {i.summary && <p className="lead">{i.summary}</p>}
      <ErrorNote message={error} />
      <p role="status" className={message ? "toast ok" : undefined}>{message}</p>
      <div className="actions">
        {old ? (
          <button className="button primary" disabled={busy} onClick={() => save(doc.title, i, `Restaurada da versão ${view.version}`, `Versão ${view.version} restaurada`)}>
            Restaurar esta versão
          </button>
        ) : (
          <>
            {!blueprint.is_mold && (
              <button
                className="button primary"
                disabled={busy}
                onClick={() => act(async () => { await api.setChannelMold(channel.id, id); return "Definido como molde do canal"; })}
              >
                Usar como molde do canal
              </button>
            )}
            {!blueprint.skill_id && (
              <button
                className="button"
                disabled={busy}
                onClick={() =>
                  act(async () => {
                    const saved = await api.createBlueprintSkill(channel.id, id);
                    return saved.status === "valid"
                      ? `Skill do molde em uso, versão ${saved.version}`
                      : "A Skill foi criada, mas não passou na validação. Veja em Biblioteca de Skills.";
                  })
                }
              >
                Criar a Skill do molde
              </button>
            )}
            <button className="button" onClick={() => setEditing(true)}>Editar</button>
            <button
              className="button"
              disabled={running}
              onClick={() => onAsk(`Revise o Blueprint ${id}, "${doc.title}", com a Skill video-blueprint. Use o estudo já feito das referências ${references.join(", ")}, tire só as dúvidas que faltarem e grave uma nova versão.`)}
            >
              Pedir revisão ao assistente
            </button>
          </>
        )}
      </div>

      <Bullets title="Reconhecível em um segundo" items={i.signature} />
      {i.feasibility && <section><h2>Viabilidade no Vortex</h2><p className="lead">{i.feasibility}</p></section>}
      <section>
        <h2>Medido pelo aplicativo</h2>
        <dl>
          {facts.map(([label, value]) => value && <div key={label} className="fact"><dt>{label}</dt><dd>{value}</dd></div>)}
        </dl>
        <ul className="swatches" aria-label="Paleta">
          {m.palette.map((s) => <li key={s.hex}><i style={{ background: s.hex }} />{s.hex}, {Math.round(s.share * 100)}%</li>)}
        </ul>
      </section>
      {i.elements.length > 0 && (
        <section>
          <h2>Elementos fixos</h2>
          <ul className="rows">
            {i.elements.map((e, n) => (
              <li key={n}>
                <div className="row-main">
                  <strong>{e.name}</strong>
                  <span className="muted">{e.place}</span>
                  <span>{e.look}</span>
                  {e.motion && <span>{e.motion}</span>}
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
      {(i.shots ?? []).length > 0 && (
        <section>
          <h2>Planos que definem o estilo</h2>
          <ul className="rows">
            {(i.shots ?? []).map((s, n) => (
              <li key={n}>
                <div className="row-main">
                  <strong>{s.time}</strong>
                  <span>{s.description}</span>
                  <span className="muted">
                    {[
                      `Base: ${s.base}${s.confidence ? ` (${s.confidence})` : ""}`,
                      s.evidence && `Evidência: ${s.evidence}`,
                      s.overlay && `Pacote: ${s.overlay}`,
                      s.material && `Material: ${s.material}`,
                      s.remake && `Refazer: ${s.remake}`,
                    ].filter(Boolean).join(" · ")}
                  </span>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
      <Bullets title="Materiais reais para fornecer" items={i.materials ?? []} />
      <Fields title="Visual" labels={VISUAL} values={i.visual} />
      <Fields title="Ritmo" labels={[["rhythm", "Ritmo"]]} values={{ rhythm: i.rhythm }} />
      <Fields title="Narrativa" labels={NARRATIVE} values={i.narrative} />
      <Fields title="Som" labels={SOUND} values={i.sound} />
      <section>
        <h2>Técnicas</h2>
        <ul className="rows">
          {i.techniques.map((t, n) => (
            <li key={n}>
              <div className="row-main">
                <strong>{t.name}</strong>
                {t.when && <span className="muted">{t.when}</span>}
                <span className="lead">{t.how}</span>
                {t.tools.length > 0 && <span className="path">{t.tools.join(", ")}</span>}
              </div>
            </li>
          ))}
        </ul>
      </section>
      <Bullets title="Não copiar" items={i.do_not_copy} />
      <Bullets title="Não foi possível determinar" items={i.unknowns} />
      <section>
        <h2>Versões</h2>
        <ul className="rows">
          {view.versions.map((v) => (
            <li key={v.number}>
              <div className="row-main">
                <strong>Versão {v.number}{v.number === blueprint.version ? ", atual" : ""}</strong>
                <span className="muted">{v.author === "agent" ? "Escrita pelo agente" : "Escrita por você"} em {formatDate(v.created_at)}</span>
                {v.notes && <span>{v.notes}</span>}
              </div>
              <button
                className="button"
                aria-label={`Ver versão ${v.number}`}
                disabled={v.number === view.version}
                onClick={() => setVersion(v.number === blueprint.version ? null : v.number)}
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

function Fields({ title, labels, values }: { title: string; labels: [string, string][]; values: Record<string, string> }) {
  const filled = labels.filter(([key]) => values[key]);
  if (filled.length === 0) return null;
  return (
    <section>
      <h2>{title}</h2>
      <dl>
        {filled.map(([key, label]) => <div key={key} className="fact"><dt>{label}</dt><dd>{values[key]}</dd></div>)}
      </dl>
    </section>
  );
}

function Bullets({ title, items }: { title: string; items: string[] }) {
  if (items.length === 0) return null;
  return <section><h2>{title}</h2><ul className="bullets">{items.map((t, i) => <li key={i}>{t}</li>)}</ul></section>;
}

const lines = (text: string) => text.split("\n").map((t) => t.trim()).filter(Boolean);

function BlueprintForm({ title: initialTitle, initial, busy, error, onSave, onCancel }: {
  title: string;
  initial: Interpretation;
  busy: boolean;
  error: string | null;
  onSave: (title: string, i: Interpretation, notes: string) => void;
  onCancel: () => void;
}) {
  const [title, setTitle] = useState(initialTitle);
  const [value, setValue] = useState(initial);
  const [signature, setSignature] = useState(initial.signature.join("\n"));
  const [doNotCopy, setDoNotCopy] = useState(initial.do_not_copy.join("\n"));
  const [materials, setMaterials] = useState((initial.materials ?? []).join("\n"));
  const [unknowns, setUnknowns] = useState(initial.unknowns.join("\n"));
  const [notes, setNotes] = useState("");
  const group = (key: "visual" | "narrative" | "sound", legend: string, labels: [string, string][]) => (
    <details>
      <summary>{legend}</summary>
      <div className="plain">
        {labels.map(([name, label]) => (
          <label key={name} className="field">
            {label}
            <textarea
              rows={2}
              value={value[key][name] ?? ""}
              onChange={(e) => setValue({ ...value, [key]: { ...value[key], [name]: e.target.value } })}
            />
          </label>
        ))}
      </div>
    </details>
  );
  const setTechnique = (index: number, change: Partial<Technique>) =>
    setValue({ ...value, techniques: value.techniques.map((t, i) => (i === index ? { ...t, ...change } : t)) });

  return (
    <Page title="Editar Blueprint">
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          onSave(title, { ...value, signature: lines(signature), materials: lines(materials), do_not_copy: lines(doNotCopy), unknowns: lines(unknowns) }, notes);
        }}
      >
        <label className="field">
          Título
          <input value={title} maxLength={120} onChange={(e) => setTitle(e.target.value)} />
        </label>
        <label className="field">
          Resumo do estilo
          <textarea rows={3} value={value.summary} onChange={(e) => setValue({ ...value, summary: e.target.value })} />
        </label>
        <label className="field">
          Reconhecível em um segundo
          <textarea rows={3} value={signature} onChange={(e) => setSignature(e.target.value)} placeholder="Um traço por linha" />
        </label>
        <label className="field">
          Viabilidade no Vortex
          <textarea rows={2} value={value.feasibility} onChange={(e) => setValue({ ...value, feasibility: e.target.value })} />
        </label>
        {value.elements.map((e, n) => (
          <fieldset key={n} className="field">
            <legend>Elemento fixo: {e.name}</legend>
            {([["place", "Posição e tamanho"], ["look", "Aparência"], ["motion", "Movimento"]] as const).map(([key, label]) => (
              <label key={key} className="field">
                {label}
                <input
                  value={e[key]}
                  onChange={(ev) => setValue({ ...value, elements: value.elements.map((x, k) => (k === n ? { ...x, [key]: ev.target.value } : x)) })}
                />
              </label>
            ))}
          </fieldset>
        ))}
        {group("visual", "Visual", VISUAL)}
        <label className="field">
          Ritmo
          <textarea rows={2} value={value.rhythm} onChange={(e) => setValue({ ...value, rhythm: e.target.value })} />
        </label>
        {group("narrative", "Narrativa", NARRATIVE)}
        {group("sound", "Som", SOUND)}
        <fieldset className="field">
          <legend>Técnicas</legend>
          {value.techniques.map((t, i) => (
            <div key={i} className="scene">
              <label className="field">
                Nome da técnica
                <input value={t.name} onChange={(e) => setTechnique(i, { name: e.target.value })} />
              </label>
              <label className="field">
                Quando usar
                <input value={t.when} onChange={(e) => setTechnique(i, { when: e.target.value })} />
              </label>
              <label className="field">
                Como reproduzir
                <textarea rows={3} value={t.how} onChange={(e) => setTechnique(i, { how: e.target.value })} />
              </label>
              <button
                type="button"
                className="button"
                disabled={value.techniques.length === 1}
                onClick={() => setValue({ ...value, techniques: value.techniques.filter((_, n) => n !== i) })}
              >
                Remover técnica
              </button>
            </div>
          ))}
          <button
            type="button"
            className="button"
            onClick={() => setValue({ ...value, techniques: [...value.techniques, { name: "", when: "", how: "", tools: [] }] })}
          >
            Adicionar técnica
          </button>
        </fieldset>
        <label className="field">
          Materiais reais para fornecer
          <textarea rows={2} value={materials} onChange={(e) => setMaterials(e.target.value)} placeholder="Um item por linha" />
        </label>
        <label className="field">
          Não copiar
          <textarea rows={3} value={doNotCopy} onChange={(e) => setDoNotCopy(e.target.value)} placeholder="Um item por linha" />
        </label>
        <label className="field">
          Não foi possível determinar
          <textarea rows={3} value={unknowns} onChange={(e) => setUnknowns(e.target.value)} placeholder="Um item por linha" />
        </label>
        <label className="field">
          O que mudou
          <input value={notes} onChange={(e) => setNotes(e.target.value)} />
        </label>
        <ErrorNote message={error} />
        <div className="actions">
          <button className="button primary" disabled={busy || !title.trim()}>Salvar nova versão</button>
          <button type="button" className="button" disabled={busy} onClick={onCancel}>Cancelar</button>
        </div>
      </form>
    </Page>
  );
}
