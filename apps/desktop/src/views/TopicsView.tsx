import { useEffect, useState } from "react";
import { api, type Channel, type Source, type Topic, type TopicInput, type TopicStatus } from "../api";
import { useChat } from "../assistant";
import { ErrorNote, Page, useAction } from "../ui";

const GROUPS: [TopicStatus, string][] = [["approved", "Aprovadas"], ["idea", "Ideias"], ["discarded", "Descartadas"]];
const PRIORITY = ["", "alta", "média", "baixa"];
const EMPTY: TopicInput = { title: "", angle: "", summary: "", status: "idea", priority: 2, sources: [] };

export function TopicsView({ channel, onAsk }: { channel: Channel; onAsk: (text: string) => void }) {
  const { running } = useChat(channel.id);
  const [topics, setTopics] = useState<Topic[] | null>(null);
  const [sources, setSources] = useState<Source[]>([]);
  const [editing, setEditing] = useState<{ id: number | null; input: TopicInput } | null>(null);
  const { busy, error, run } = useAction();

  const load = async () => {
    const [list, all] = await Promise.all([api.listTopics(channel.id), api.listSources(channel.id)]);
    setTopics(list);
    setSources(all);
  };
  useEffect(() => void run(load), [channel]);

  const save = (id: number | null, input: TopicInput) =>
    run(async () => {
      await api.saveTopic(channel.id, id, input);
      await load();
      setEditing(null);
    });

  if (editing) {
    return (
      <TopicForm
        key={editing.id}
        title={editing.id === null ? "Nova pauta" : "Editar pauta"}
        initial={editing.input}
        sources={sources}
        busy={busy}
        error={error}
        onSave={(input) => save(editing.id, input)}
        onCancel={() => setEditing(null)}
      />
    );
  }

  return (
    <Page
      title="Banco de pautas"
      actions={<button className="button primary" onClick={() => setEditing({ id: null, input: EMPTY })}>Nova pauta</button>}
    >
      <ErrorNote message={error} />
      {topics?.length === 0 && (
        <p>Nenhuma pauta. Crie uma ou peça temas ao assistente em Pesquisa editorial.</p>
      )}
      {GROUPS.map(([status, label]) => {
        const group = topics?.filter((t) => t.status === status) ?? [];
        if (group.length === 0) return null;
        return (
          <section key={status}>
            <h2>{label}</h2>
            <ul className="rows">
              {group.map((t) => (
                <li key={t.id}>
                  <div className="row-main">
                    <strong>{t.title}</strong>
                    <span className="muted">Prioridade {PRIORITY[t.priority]}</span>
                    {t.angle && <span>{t.angle}</span>}
                    {(t.summary || t.sources.length > 0) && (
                      <details>
                        <summary>Detalhes</summary>
                        {t.summary && <p className="lead">{t.summary}</p>}
                        <ul>
                          {t.sources.map((id) => {
                            const s = sources.find((x) => x.id === id);
                            return s && (
                              <li key={id} className="path">
                                {id}. {s.title}, {s.kind === "page" ? "lida" : "não lida"}. {s.url}
                              </li>
                            );
                          })}
                        </ul>
                      </details>
                    )}
                    <div className="actions">
                      {status !== "approved" && (
                        <button className="button" disabled={busy} onClick={() => save(t.id, { ...t, status: "approved" })}>
                          {status === "discarded" ? "Recuperar" : "Aprovar"}
                        </button>
                      )}
                      {status === "approved" && (
                        <button
                          className="button"
                          disabled={running}
                          onClick={() => onAsk(`Escreva o roteiro da pauta ${t.id}, "${t.title}", com a Skill scriptwriting.`)}
                        >
                          Pedir roteiro ao assistente
                        </button>
                      )}
                      <button className="button" onClick={() => setEditing({ id: t.id, input: t })}>Editar</button>
                      {status !== "discarded" && (
                        <button className="button" disabled={busy} onClick={() => save(t.id, { ...t, status: "discarded" })}>Descartar</button>
                      )}
                    </div>
                  </div>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </Page>
  );
}

function TopicForm({ title, initial, sources, busy, error, onSave, onCancel }: {
  title: string;
  initial: TopicInput;
  sources: Source[];
  busy: boolean;
  error: string | null;
  onSave: (input: TopicInput) => void;
  onCancel: () => void;
}) {
  const { status } = initial;
  const [input, setInput] = useState({ ...initial, status });
  // Fontes lidas, mais as que a pauta já usa.
  const options = sources.filter((s) => s.kind === "page" || initial.sources.includes(s.id));
  return (
    <Page title={title}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          onSave(input);
        }}
      >
        <label className="field">
          Título
          <input value={input.title} maxLength={200} onChange={(e) => setInput({ ...input, title: e.target.value })} />
        </label>
        <label className="field">
          Recorte
          <textarea rows={2} value={input.angle} onChange={(e) => setInput({ ...input, angle: e.target.value })} placeholder="O que este vídeo mostra que os outros não mostram" />
        </label>
        <label className="field">
          Resumo
          <textarea rows={5} value={input.summary} onChange={(e) => setInput({ ...input, summary: e.target.value })} />
        </label>
        <label className="field">
          Prioridade
          <select value={input.priority} onChange={(e) => setInput({ ...input, priority: Number(e.target.value) })}>
            <option value={1}>Alta</option>
            <option value={2}>Média</option>
            <option value={3}>Baixa</option>
          </select>
        </label>
        {options.length > 0 && (
          <fieldset className="field">
            <legend>Fontes</legend>
            {options.map((s) => (
              <label key={s.id} className="check">
                <input
                  type="checkbox"
                  checked={input.sources.includes(s.id)}
                  onChange={(e) =>
                    setInput({
                      ...input,
                      sources: e.target.checked ? [...input.sources, s.id] : input.sources.filter((x) => x !== s.id),
                    })
                  }
                />
                {s.id}. {s.title}
              </label>
            ))}
          </fieldset>
        )}
        <ErrorNote message={error} />
        <div className="actions">
          <button className="button primary" disabled={busy || !input.title.trim()}>Salvar pauta</button>
          <button type="button" className="button" disabled={busy} onClick={onCancel}>Cancelar</button>
        </div>
      </form>
    </Page>
  );
}
