import { useEffect, useState } from "react";
import { api, pickFolder, type Channel, type ChannelIdentity, type Format, type HistoryEvent, type Memory, type Project } from "../api";
import { AREA_GROUPS, AREAS } from "../areas";
import { send } from "../assistant";
import { ErrorNote, FOLDER_STATUS, FolderState, formatDate, Page, useAction, videoNumber } from "../ui";
import { AssistantPanel } from "./AssistantPanel";
import { IdentityFields } from "./IdentityFields";
import { AnalysisView } from "./AnalysisView";
import { MoldView } from "./MoldView";
import { PlannedView } from "./PlannedView";
import { ReferencesView } from "./ReferencesView";
import { ResearchView } from "./ResearchView";
import { ScriptsView } from "./ScriptsView";
import { SkillsView } from "./SkillsView";
import { TopicsView } from "./TopicsView";

interface AreaProps {
  channel: Channel;
  projects: Project[];
  onChanged: () => Promise<void>;
}

export function ChannelWorkspace({ area, onArea, onModels, channels, ...props }: AreaProps & {
  channels: Channel[];
  area: string;
  onArea: (id: string) => void;
  onModels: () => void;
}) {
  const { channel } = props;
  // Fica aqui, e não no formulário, para sobreviver à troca de área.
  const [draft, setDraft] = useState<ChannelIdentity | null>(null);
  const [assistant, setAssistant] = useState(() => window.innerWidth >= 1200);

  /** Envia um pedido pronto ao assistente, com o painel aberto para acompanhar. */
  const ask = (text: string) => {
    setAssistant(true);
    void send(channel.id, text, () => void props.onChanged());
  };

  function content() {
    switch (area) {
      case "overview":
        return <ChannelOverview {...props} onArea={onArea} />;
      case "identity":
        return <IdentityArea {...props} draft={draft} onDraft={setDraft} />;
      case "skills":
        return <SkillsView channel={channel} channels={channels} />;
      case "references":
        return <ReferencesView channel={channel} onAnalysis={() => onArea("analysis")} />;
      case "analysis":
        return <AnalysisView channel={channel} onAsk={ask} onArea={onArea} />;
      case "blueprint":
        return <MoldView channel={channel} onAsk={ask} onArea={onArea} />;
      case "research":
        return <ResearchView channel={channel} onAsk={ask} />;
      case "topics":
        return <TopicsView channel={channel} onAsk={ask} />;
      case "scripts":
        return <ScriptsView channel={channel} onChanged={props.onChanged} onAsk={ask} />;
      case "production":
        return <ProductionArea {...props} />;
      case "history":
        return <HistoryArea channel={channel} />;
      default: {
        const item = AREAS.find((a) => a.id === area);
        return item?.planned ? <PlannedView title={item.label} planned={item.planned} /> : null;
      }
    }
  }

  return (
    <div className={assistant ? "workspace with-assistant" : "workspace"}>
      <nav className="areas" aria-label={`Áreas de ${channel.name}`}>
        <p className="areas-title">{channel.name}</p>
        {AREA_GROUPS.map((group) => (
          <div key={group.label} role="group" aria-label={group.label}>
            <p className="areas-group">{group.label}</p>
            {group.areas.map((a) => (
              <button
                key={a.id}
                className={a.planned ? "nav-item planned-item" : "nav-item"}
                aria-current={a.id === area ? "page" : undefined}
                onClick={() => onArea(a.id)}
              >
                {a.label}
                {a.planned && <span className="phase">Fase {a.planned.phase}</span>}
              </button>
            ))}
          </div>
        ))}
      </nav>
      <div className="workspace-main">
        {channel.folder_status !== "available" && <FolderProblem {...props} />}
        {content()}
      </div>
      {assistant ? (
        <AssistantPanel
          channelId={channel.id}
          onChanged={props.onChanged}
          onModels={onModels}
          onClose={() => setAssistant(false)}
        />
      ) : (
        <button className="button assistant-open" onClick={() => setAssistant(true)}>Assistente</button>
      )}
    </div>
  );
}

function FolderProblem({ channel, onChanged }: AreaProps) {
  const { busy, error, run } = useAction();
  return (
    <div className="problem" role="alert">
      <strong>{FOLDER_STATUS[channel.folder_status]}</strong>
      <p className="path">{channel.dir_path}</p>
      <p>
        {channel.folder_status === "not_writable"
          ? "Libere a gravação nesta pasta para criar vídeos neste canal."
          : "Se o disco estiver desconectado, reconecte-o. Se a pasta foi movida, mostre onde ela está agora."}
      </p>
      <ErrorNote message={error} />
      <div className="actions">
        <button
          className="button"
          disabled={busy}
          onClick={() =>
            run(async () => {
              const dir = await pickFolder(`Localizar a pasta de ${channel.name}`);
              if (!dir) return;
              await api.relocateChannel(channel.id, dir);
              await onChanged();
            })
          }
        >
          Localizar pasta
        </button>
        <button className="button" disabled={busy} onClick={() => run(onChanged)}>Verificar de novo</button>
      </div>
    </div>
  );
}

function ChannelOverview({ channel, projects, onArea }: AreaProps & { onArea: (id: string) => void }) {
  const { busy, error, run } = useAction();
  const facts: [string, string][] = [
    ["Nicho", channel.niche],
    ["Público-alvo", channel.audience],
    ["Plataformas", channel.platforms.join(", ")],
    ["Idioma", channel.language],
    ["Estilo audiovisual", channel.visual_style],
    ["Diretrizes editoriais", channel.guidelines],
  ];
  return (
    <Page
      title={channel.name}
      actions={
        <button className="button" disabled={busy} onClick={() => run(() => api.openChannelFolder(channel.id))}>
          Abrir pasta do canal
        </button>
      }
    >
      <ErrorNote message={error} />
      {channel.description && <p className="lead">{channel.description}</p>}
      <section>
        <h2>Identidade</h2>
        <dl>
          {facts.map(([label, value]) => (
            <div key={label} className="fact">
              <dt>{label}</dt>
              <dd className={value ? undefined : "muted"}>{value || "Não definido"}</dd>
            </div>
          ))}
        </dl>
        <button className="button" onClick={() => onArea("identity")}>Editar identidade</button>
      </section>
      <section>
        <h2>Vídeos</h2>
        <p>{projects.length === 0 ? "Nenhum vídeo criado." : `${projects.length} ${projects.length === 1 ? "vídeo criado" : "vídeos criados"}.`}</p>
        <button className="button" onClick={() => onArea("production")}>Ir para Produção</button>
      </section>
      <section>
        <h2>Pasta</h2>
        <p className="path">{channel.dir_path}</p>
        <FolderState status={channel.folder_status} />
      </section>
    </Page>
  );
}

function pickIdentity(c: Channel): ChannelIdentity {
  const { name, description, niche, audience, platforms, guidelines, visual_style, language } = c;
  return { name, description, niche, audience, platforms, guidelines, visual_style, language };
}

function IdentityArea({ channel, onChanged, draft, onDraft }: AreaProps & {
  draft: ChannelIdentity | null;
  onDraft: (d: ChannelIdentity | null) => void;
}) {
  const { busy, error, run } = useAction();
  const [saved, setSaved] = useState(false);
  return (
    <Page title="Identidade do canal">
      <p className="muted">O agente vai usar estas informações em toda produção deste canal.</p>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          if (!draft) return;
          void run(async () => {
            await api.updateChannel(channel.id, draft);
            await onChanged();
            onDraft(null);
            setSaved(true);
          });
        }}
      >
        <fieldset className="plain" disabled={busy}>
          <IdentityFields
            value={draft ?? pickIdentity(channel)}
            onChange={(next) => {
              setSaved(false);
              onDraft(next);
            }}
          />
        </fieldset>
        <ErrorNote message={error} />
        <div className="actions">
          <button className="button primary" disabled={busy || !draft || !draft.name.trim()}>Salvar alterações</button>
          {draft && (
            <button type="button" className="button" disabled={busy} onClick={() => onDraft(null)}>Descartar</button>
          )}
          <span role="status" className={saved ? "state ok" : "muted"}>
            {saved ? "Alterações salvas" : draft ? "Alterações não salvas" : ""}
          </span>
        </div>
      </form>
      <MemorySection channel={channel} />
    </Page>
  );
}

function MemorySection({ channel }: { channel: Channel }) {
  const [memories, setMemories] = useState<Memory[]>([]);
  const { busy, error, run } = useAction();
  const load = async () => setMemories(await api.listMemories(channel.id));
  // `channel` muda sempre que o agente termina uma ação.
  useEffect(() => void run(load), [channel]);
  return (
    <section>
      <h2>Memória do agente</h2>
      <p className="muted">Preferências e decisões que o agente guardou e leva para as próximas conversas deste canal.</p>
      <ErrorNote message={error} />
      {memories.length === 0 && <p className="muted">Nenhuma memória guardada.</p>}
      <ul className="rows">
        {memories.map((m) => (
          <li key={m.id}>
            <div className="row-main">{m.content}</div>
            <button
              className="button"
              disabled={busy}
              aria-label={`Excluir memória: ${m.content}`}
              onClick={() =>
                run(async () => {
                  await api.deleteMemory(channel.id, m.id);
                  await load();
                })
              }
            >
              Excluir
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function ProductionArea({ channel, projects, onChanged }: AreaProps) {
  const [title, setTitle] = useState("");
  const [format, setFormat] = useState<Format>("16:9");
  const { busy, error, run } = useAction();
  const available = channel.folder_status === "available";
  return (
    <Page title="Produção">
      <p className="muted">
        Cada vídeo tem sua própria pasta. A geração de cenas e a renderização ainda não estão disponíveis e
        estão previstas para a fase 6.
      </p>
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
        <button className="button primary" disabled={busy || !title.trim() || !available}>Criar vídeo</button>
      </form>
      <ErrorNote message={error} />
      {projects.length === 0 && <p className="muted">Nenhum vídeo criado.</p>}
      <ul className="rows">
        {projects.map((p) => (
          <li key={p.id}>
            <span className={p.format === "9:16" ? "clip portrait" : "clip"}>{videoNumber(p.number)}</span>
            <div className="row-main">
              <strong>{p.title}</strong>
              <span className="path">Projects/{p.dir_name}</span>
              <span className="muted">{p.format}, criado em {formatDate(p.created_at)}</span>
            </div>
            <button className="button" disabled={busy} onClick={() => run(() => api.openProjectFolder(p.id))}>
              Abrir pasta
            </button>
          </li>
        ))}
      </ul>
    </Page>
  );
}

function HistoryArea({ channel }: { channel: Channel }) {
  const [events, setEvents] = useState<HistoryEvent[]>([]);
  const { error, run } = useAction();
  useEffect(() => void run(async () => setEvents(await api.listEvents(channel.id))), [channel]);
  return (
    <Page title="Histórico">
      <ErrorNote message={error} />
      <ol className="events">
        {events.map((e) => (
          <li key={e.id}>
            <time dateTime={new Date(e.created_at).toISOString()}>{formatDate(e.created_at)}</time>
            <span>{e.message}</span>
          </li>
        ))}
      </ol>
    </Page>
  );
}
