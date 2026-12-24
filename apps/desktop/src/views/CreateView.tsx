import { useEffect, useState } from "react";
import {
  api, errorMessage, pickFile,
  type AgentModel, type Blueprint, type Channel, type Conversation, type EngineStatus, type GeneratorStatus, type Project,
} from "../api";
import { clearQueue, openConversation, send, sendAll, useChat } from "../assistant";
import { fromScript, fullVideo, studyAll, STYLES, VISUALS, type Options, type Visual } from "../request";
import { ErrorNote, useAction } from "../ui";
import { Autonomy } from "./Autonomy";
import { ChatLog } from "./ChatLog";
import { Choices, Composer, Menu } from "./Composer";
import { VoicePicker } from "./VoiceSettings";

type Tab = "create" | "references" | "script";
const TABS: { id: Tab; name: string }[] = [
  { id: "create", name: "Criar" },
  { id: "references", name: "Referências" },
  { id: "script", name: "Roteiro e voz" },
];
const LENGTHS = [20, 30, 40, 60, 90, 180, 300];
const time = (s: number) => (s < 60 ? `${s} s` : s % 60 ? `${Math.floor(s / 60)} min ${s % 60} s` : `${s / 60} min`);
const DEFAULTS: Options = { style: "livre", format: "9:16", seconds: 40, captions: true, visual: "code" };
const saved = (channelId: string): Options => {
  try {
    return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(`criar:${channelId}`) ?? "{}") };
  } catch {
    return DEFAULTS;
  }
};

export function CreateView({ channel, projects, onChanged, onModels, onArea, onOpenVideo }: {
  channel: Channel;
  projects: Project[];
  onChanged: () => Promise<void>;
  onModels: () => void;
  onArea: (id: string) => void;
  onOpenVideo: (id: string) => void;
}) {
  const chat = useChat(channel.id);
  const [tab, setTab] = useState<Tab>("create");
  const [texts, setTexts] = useState<Record<Tab | "reply", string>>({ create: "", references: "", script: "", reply: "" });
  const [options, setOptions] = useState<Options>(() => saved(channel.id));
  const [model, setModel] = useState<AgentModel | null | undefined>(undefined);
  const [engine, setEngine] = useState<EngineStatus | null>(null);
  const [generator, setGenerator] = useState<GeneratorStatus | null>(null);
  const [molds, setMolds] = useState<Blueprint[]>([]);
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [autonomous, setAutonomous] = useState(false);
  const [rights, setRights] = useState(false);
  const [step, setStep] = useState("");
  const { busy, error, run } = useAction();

  useEffect(
    () =>
      void run(async () => {
        setModel(await api.getModel("agent"));
        setEngine(await api.engineStatus());
        setGenerator(await api.getGenerator());
        const found = await api.listBlueprints(channel.id);
        setMolds(found);
        // Um molde apagado não pode continuar escolhido.
        setOptions((o) => (o.style.startsWith("molde:") && !found.some((b) => `molde:${b.id}` === o.style) ? { ...o, style: "livre" } : o));
      }),
    [channel.id],
  );
  useEffect(
    () => void api.listConversations(channel.id).then(setConversations, () => {}),
    [channel.id, chat.conversationId, chat.running],
  );

  const set = (change: Partial<Options>) =>
    setOptions((o) => {
      const next = { ...o, ...change };
      localStorage.setItem(`criar:${channel.id}`, JSON.stringify(next));
      return next;
    });
  const write = (key: keyof typeof texts) => (text: string) => setTexts((t) => ({ ...t, [key]: text }));
  const refresh = () => void onChanged();
  const canGenerate = generator !== null && generator.source !== "off";
  const visual: Visual = canGenerate ? options.visual : "code";
  const mold = molds.find((b) => `molde:${b.id}` === options.style)?.title ?? null;
  const talking = chat.items.length > 0 || chat.running;
  const ready = Boolean(model) && channel.folder_status === "available";
  const lines = texts.create.split("\n").map((l) => l.trim()).filter(Boolean);

  const submit = () => {
    const chosen = { ...options, visual };
    if (tab === "create") {
      void run(async () => {
        await sendAll(channel.id, lines.map((theme) => ({ text: fullVideo(theme, chosen, mold), generated: visual !== "code" })), refresh);
        write("create")("");
      });
    } else if (tab === "script") {
      void run(async () => {
        await sendAll(channel.id, [{ text: fromScript(texts.script.trim(), chosen, mold), generated: visual !== "code" }], refresh);
        write("script")("");
      });
    } else void run(study);
  };

  /** Guarda os links, baixa os vídeos e pede o estudo. */
  const study = async () => {
    const links = texts.references.split("\n").map((l) => l.trim()).filter(Boolean);
    const failed: string[] = [];
    try {
      for (const [i, link] of links.entries()) {
        setStep(`Baixando a referência ${i + 1} de ${links.length}`);
        try {
          const { id } = await api.addReferenceLink(channel.id, link);
          await api.downloadReference(channel.id, id, rights);
        } catch (e) {
          // Um link com defeito não impede os outros.
          failed.push(`${link}: ${errorMessage(e)}`);
        }
      }
    } finally {
      setStep("");
    }
    write("references")("");
    if (failed.length < links.length) await sendAll(channel.id, [{ text: studyAll(), generated: false }], refresh);
    if (failed.length > 0) throw new Error(`${failed.length === 1 ? "Uma referência não foi baixada" : `${failed.length} referências não foram baixadas`}. ${failed.join(" ")}`);
  };
  const studyFile = () =>
    run(async () => {
      const path = await pickFile("Vídeo de referência", "Vídeos", ["mp4", "mov", "mkv", "webm", "avi", "m4v"]);
      if (!path) return;
      await api.addReferenceFile(channel.id, path);
      await sendAll(channel.id, [{ text: studyAll(), generated: false }], refresh);
    });

  const autonomy = <Autonomy disabled={chat.running} onValue={setAutonomous} />;

  const controls = (
    <>
      <Menu name="Estilo" label={<strong>{mold ?? STYLES.find((s) => s.id === options.style)?.name ?? "Estilo livre"}</strong>}>
        <Choices
          name="Estilo"
          value={options.style}
          onChange={(style) => set({ style })}
          options={[...molds.map((b) => ({ id: `molde:${b.id}`, name: b.title, about: b.is_mold ? "Molde do canal" : "Blueprint do canal" })), ...STYLES.map(({ id, name }) => ({ id, name }))]}
        />
      </Menu>
      <button type="button" className="pill" aria-label={`Proporção ${options.format}. Trocar`} onClick={() => set({ format: options.format === "9:16" ? "16:9" : "9:16" })}>
        {options.format}
      </button>
      {tab === "create" && (
        <Menu name="Duração" label={time(options.seconds)}>
          <Choices name="Duração" value={options.seconds} onChange={(seconds) => set({ seconds })} options={LENGTHS.map((s) => ({ id: s, name: time(s) }))} />
        </Menu>
      )}
      <Menu name="Visual" label={VISUALS[visual].name}>
        <Choices
          name="Visual"
          value={visual}
          onChange={(v) => set({ visual: v })}
          options={(Object.keys(VISUALS) as Visual[]).map((id) => ({ id, ...VISUALS[id], disabled: id !== "code" && !canGenerate }))}
        />
        {!canGenerate && <button type="button" className="button" onClick={onModels}>Ligar o Muse em Modelos de IA</button>}
      </Menu>
      <Menu name="Voz e legenda" label="Voz e legenda">
        <VoiceChoice channel={channel} />
        <label className="check">
          <input type="checkbox" checked={options.captions} onChange={(e) => set({ captions: e.target.checked })} />
          Mostrar legendas
        </label>
      </Menu>
    </>
  );

  if (talking) {
    const reply = () => {
      const text = texts.reply.trim();
      if (!text || chat.running) return;
      write("reply")("");
      void send(channel.id, text, refresh);
    };
    return (
      <div className="create talking">
        <header className="chat-head">
          <ConversationPicker channelId={channel.id} current={chat.conversationId} conversations={conversations} disabled={chat.running} />
          <button className="button" disabled={chat.running} onClick={() => run(() => openConversation(channel.id, null))}>Novo vídeo</button>
        </header>
        <ChatLog channel={channel} chat={chat} projects={projects} onOpenVideo={onOpenVideo} />
        <div className="dock">
          {chat.queued > 0 && (
            <p className="queue">
              {chat.queued} {chat.queued === 1 ? "tema na fila" : "temas na fila"}
              <button className="link" onClick={() => run(() => clearQueue(channel.id))}>Esvaziar a fila</button>
            </p>
          )}
          <ErrorNote message={error} />
          <Composer
            label="Mensagem" placeholder={chat.running ? "Trabalhando no seu pedido" : "Peça uma mudança ou faça uma pergunta"} rows={1}
            value={texts.reply} onChange={write("reply")} onSubmit={reply} running={chat.running} disabled={!ready || chat.running || !texts.reply.trim()}
            onStop={() => void run(() => api.cancelMessage(channel.id))}
          >
            <button type="button" className="link" onClick={onModels} title="Trocar modelo">{model?.model}</button>
            {autonomy}
          </Composer>
        </div>
      </div>
    );
  }

  const empty = !texts[tab].trim();
  return (
    <div className="create">
      <div className="hero">
        <h1>Que vídeo você quer criar?</h1>
        <div className="studio">
          <div className="studio-head">
            <div role="tablist" aria-label="Como começar">
              {TABS.map((t) => (
                <button key={t.id} role="tab" aria-selected={t.id === tab} onClick={() => setTab(t.id)}>
                  {t.id === "create" && <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 13.5l7-7M11 2.2l.7 1.6 1.6.7-1.6.7-.7 1.6-.7-1.6-1.6-.7 1.6-.7zM4.5 2.8l.4 1 1 .4-1 .4-.4 1-.4-1-1-.4 1-.4zM12.6 9.6l.4 1 1 .4-1 .4-.4 1-.4-1-1-.4 1-.4z" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" /></svg>}
                  {t.name}
                </button>
              ))}
            </div>
            <button className="pill outline" onClick={() => onArea("research")}>Explorar temas</button>
          </div>
          <Composer
            label={{ create: "Temas", references: "Links de referência", script: "Roteiro pronto" }[tab]}
            placeholder={{
              create: "Um vídeo sobre a cidade da Noruega onde é proibido morrer…",
              references: "https://… Um link por linha, de vídeos com o estilo que você quer estudar",
              script: "Cole aqui o texto que será narrado",
            }[tab]}
            rows={tab === "script" ? 7 : 3} value={texts[tab]} onChange={write(tab)} onSubmit={submit} running={false}
            disabled={!ready || busy || empty || (tab === "references" && !rights)} onStop={() => {}}
          >
            {tab === "references" ? (
              <>
                <button type="button" className="pill" disabled={!ready || busy} onClick={studyFile}>Escolher arquivo</button>
                <label className="check">
                  <input type="checkbox" checked={rights} onChange={(e) => setRights(e.target.checked)} />
                  Tenho permissão para baixar e estudar
                </label>
              </>
            ) : controls}
          </Composer>
          <p className="studio-foot" role="status">
            {step || {
              create: lines.length > 1 ? `${lines.length} temas viram ${lines.length} vídeos, um depois do outro.` : "Um tema por linha. Cada linha vira um vídeo.",
              references: "O assistente estuda o estilo e grava um Blueprint. O conteúdo da obra não é copiado.",
              script: "O texto é narrado como está. O assistente cuida das cenas.",
            }[tab]}
          </p>
        </div>
        <ErrorNote message={error} />
        {(model === null || (engine && engine !== "ready")) && (
          <ul className="missing" aria-label="Antes de começar">
            {model === null && <li><span>Escolha o modelo de IA do assistente.</span><button className="button primary" onClick={onModels}>Escolher modelo</button></li>}
            {engine && engine !== "ready" && <li><span>Instale o motor de vídeo.</span><button className="button primary" onClick={() => onArea("production")}>Ir para Produção</button></li>}
          </ul>
        )}
        <div className="under">
          {autonomy}
          {conversations.length > 0 && <ConversationPicker channelId={channel.id} current={null} conversations={conversations} disabled={false} />}
        </div>
        {autonomous && (
          <p className="muted autonomy-note">
            O assistente executa comandos no seu computador e substitui arquivos do canal sem pedir. Tudo fica no Histórico.
            {generator?.source === "muse-api" ? ` Com o Muse pela API, ele gasta até US$ ${generator.limit.toLocaleString("pt-BR", { minimumFractionDigits: 2 })} por pedido.` : ""}
          </p>
        )}
      </div>
    </div>
  );
}

function ConversationPicker({ channelId, current, conversations, disabled }: {
  channelId: string;
  current: string | null;
  conversations: Conversation[];
  disabled: boolean;
}) {
  return (
    <select aria-label="Conversa" value={current ?? ""} disabled={disabled} onChange={(e) => void openConversation(channelId, e.target.value || null)}>
      <option value="">{current ? "Nova conversa" : "Conversas anteriores"}</option>
      {conversations.map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}
    </select>
  );
}

function VoiceChoice({ channel }: { channel: Channel }) {
  const [status, setStatus] = useState<Awaited<ReturnType<typeof api.narratorStatus>> | null>(null);
  const { error, run } = useAction();
  useEffect(() => void run(async () => setStatus(await api.narratorStatus())), []);
  return (
    <>
      <ErrorNote message={error} />
      {status && <VoicePicker status={status} channelId={channel.id} />}
    </>
  );
}
