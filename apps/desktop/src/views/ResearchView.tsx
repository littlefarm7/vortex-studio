import { useEffect, useState } from "react";
import { api, type Channel, type SearchKind, type Source } from "../api";
import { useChat } from "../assistant";
import { ErrorNote, formatDate, Page, useAction } from "../ui";

const LANGUAGES = [["", "Qualquer idioma"], ["pt", "Português"], ["en", "Inglês"], ["es", "Espanhol"], ["fr", "Francês"]];

export function ResearchView({ channel, onAsk }: { channel: Channel; onAsk: (text: string) => void }) {
  const { running } = useChat(channel.id);
  const [text, setText] = useState("");
  const [kind, setKind] = useState<SearchKind>("news");
  const [language, setLanguage] = useState("pt");
  const [days, setDays] = useState(7);
  const [results, setResults] = useState<(Source & { snippet: string })[] | null>(null);
  const [sources, setSources] = useState<Source[]>([]);
  const [url, setUrl] = useState("");
  const search = useAction();
  const read = useAction();

  const load = async () => setSources((await api.listSources(channel.id)).filter((s) => s.kind === "page"));
  useEffect(() => void read.run(load), [channel]);

  const readPage = (address: string) =>
    read.run(async () => {
      await api.readPage(channel.id, address);
      setUrl("");
      await load();
    });

  return (
    <Page
      title="Pesquisa editorial"
      actions={
        <button
          className="button primary"
          disabled={running}
          onClick={() => onAsk("Pesquise cinco temas para esta semana com a Skill channel-research e grave as pautas.")}
        >
          Pedir temas ao assistente
        </button>
      }
    >
      <form
        className="new-video"
        onSubmit={(e) => {
          e.preventDefault();
          void search.run(async () => {
            setResults(null);
            setResults(await api.webSearch(channel.id, text, kind, language, days));
          });
        }}
      >
        <label className="field">
          Buscar
          <input value={text} maxLength={300} onChange={(e) => setText(e.target.value)} />
        </label>
        <label className="field">
          Onde
          <select value={kind} onChange={(e) => setKind(e.target.value as SearchKind)}>
            <option value="news">Notícias (GDELT)</option>
            <option value="encyclopedia">Wikipédia</option>
            <option value="web">Web (Brave Search)</option>
          </select>
        </label>
        <label className="field">
          Idioma
          <select value={language} onChange={(e) => setLanguage(e.target.value)}>
            {LANGUAGES.map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </select>
        </label>
        {kind === "news" && (
          <label className="field">
            Período
            <select value={days} onChange={(e) => setDays(Number(e.target.value))}>
              <option value={1}>1 dia</option>
              <option value={7}>7 dias</option>
              <option value={30}>30 dias</option>
              <option value={90}>90 dias</option>
            </select>
          </label>
        )}
        <button className="button" disabled={search.busy || !text.trim()}>{search.busy ? "Buscando…" : "Buscar"}</button>
      </form>
      <ErrorNote message={search.error} />
      <ErrorNote message={read.error} />

      {results && (
        <section>
          <h2>Resultados</h2>
          {results.length === 0 && <p>Nenhum resultado. Tente termos mais simples, outro período ou outro idioma.</p>}
          <ul className="rows">
            {results.map((r) => (
              <li key={r.id}>
                <div className="row-main">
                  <strong>{r.title}</strong>
                  <span className="muted">{[r.publisher, r.date && kind === "news" ? `vista em ${r.date}` : r.date].filter(Boolean).join(", ")}</span>
                  {r.snippet && <span>{r.snippet}</span>}
                  <span className="path">{r.url}</span>
                </div>
                <button className="button" disabled={read.busy} aria-label={`Ler ${r.title}`} onClick={() => readPage(r.url)}>
                  {sources.some((s) => s.id === r.id) ? "Ler de novo" : "Ler página"}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section>
        <h2>Fontes lidas</h2>
        <p className="muted">
          O texto fica guardado neste computador. Só fontes lidas podem sustentar um fato confirmado no roteiro.
        </p>
        <form
          className="provider"
          onSubmit={(e) => {
            e.preventDefault();
            void readPage(url);
          }}
        >
          <label className="field">
            Endereço da página
            <input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://" />
          </label>
          <button className="button" disabled={read.busy || !url.trim()}>{read.busy ? "Lendo…" : "Ler e guardar"}</button>
        </form>
        {sources.length === 0 && <p>Nenhuma fonte lida.</p>}
        <ul className="rows">
          {sources.map((s) => (
            <li key={s.id}>
              <span className="source-ref">{s.id}</span>
              <div className="row-main">
                <strong>{s.title}</strong>
                <span className="muted">
                  {[s.publisher, s.date ? s.date.slice(0, 10) : "data não informada"].join(", ")}. Lida em {formatDate(s.accessed_at)}
                </span>
                <span className="path">{s.url}</span>
                <SourceText channelId={channel.id} id={s.id} />
              </div>
            </li>
          ))}
        </ul>
      </section>
    </Page>
  );
}

function SourceText({ channelId, id }: { channelId: string; id: number }) {
  const [content, setContent] = useState<string | null>(null);
  const { error, run } = useAction();
  return (
    <details
      onToggle={(e) => {
        if (e.currentTarget.open && content === null) {
          void run(async () => setContent(await api.sourceContent(channelId, id)));
        }
      }}
    >
      <summary>Texto guardado</summary>
      <ErrorNote message={error} />
      {content !== null && <div className="skill-text" tabIndex={0}>{content}</div>}
    </details>
  );
}
