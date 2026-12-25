import { useEffect, useRef, useState } from "react";
import { api, mediaUrl, type Channel, type Project, type Render } from "../api";
import { answer, type Chat, type Item } from "../assistant";
import { blocks } from "../markdown";
import { split } from "../request";
import { ErrorNote, useAction, videoNumber } from "../ui";
import { FileActions, fileName } from "./FileActions";

type Tool = Extract<Item, { kind: "tool" }>;
type Group = Exclude<Item, { kind: "tool" }> | { kind: "steps"; tools: Tool[] };

/** Ações seguidas viram um bloco só: a conversa fica com o que importa ler. */
function grouped(items: Item[]): Group[] {
  const out: Group[] = [];
  for (const item of items) {
    const last = out.at(-1);
    if (item.kind !== "tool") out.push(item);
    else if (last?.kind === "steps") last.tools.push(item);
    else out.push({ kind: "steps", tools: [item] });
  }
  return out;
}

export function ChatLog({ channel, chat, projects, onOpenVideo }: {
  channel: Channel;
  chat: Chat;
  projects: Project[];
  onOpenVideo: (id: string) => void;
}) {
  const log = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const { error, run } = useAction();
  // Acompanha o texto novo, a menos que o usuário tenha subido para reler.
  useEffect(() => {
    const last = chat.items.at(-1);
    if (last?.kind === "user") follow.current = true;
    if (follow.current && log.current) log.current.scrollTop = log.current.scrollHeight;
  }, [chat]);
  const groups = grouped(chat.items);
  const working = groups.at(-1)?.kind === "steps";
  return (
    <>
      <div
        className="log"
        ref={log}
        role="log"
        tabIndex={0}
        aria-label="Mensagens"
        onScroll={(e) => {
          const el = e.currentTarget;
          follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        <div className="thread">
          {groups.map((g, i) =>
            g.kind === "steps"
              ? <Steps key={i} tools={g.tools} channel={channel} projects={projects} onOpenVideo={onOpenVideo} />
              : <Message key={i} item={g} />,
          )}
          {chat.running && !chat.permission && !working && <p className="thinking" role="status"><i /><i /><i /><span>Pensando</span></p>}
        </div>
      </div>
      {chat.permission && (
        <div className="permission" role="alertdialog" aria-label={chat.permission.title}>
          <strong>{chat.permission.title}?</strong>
          <pre tabIndex={0}>{chat.permission.detail}</pre>
          <div className="actions">
            <button className="button primary" onClick={() => run(() => answer(channel.id, true))}>Autorizar</button>
            <button className="button" onClick={() => run(() => answer(channel.id, false))}>Negar</button>
          </div>
        </div>
      )}
      <ErrorNote message={error} />
    </>
  );
}

function Message({ item }: { item: Exclude<Item, { kind: "tool" }> }) {
  if (item.kind === "user") {
    const { text, chips } = split(item.text);
    return (
      <div className="msg msg-user">
        <p>{text}</p>
        {chips.length > 0 && <ul className="chips">{chips.map((c) => <li key={c}>{c}</li>)}</ul>}
      </div>
    );
  }
  if (item.kind === "assistant") return <div className="msg msg-assistant">{blocks(item.text.split("\n"))}</div>;
  return <p className={`msg msg-${item.kind}`}>{item.text}</p>;
}

const STATE = { running: "em andamento", ok: "concluído", failed: "não concluído" };

function Steps({ tools, channel, projects, onOpenVideo }: {
  tools: Tool[];
  channel: Channel;
  projects: Project[];
  onOpenVideo: (id: string) => void;
}) {
  const now = tools.find((t) => t.state === "running");
  const failed = tools.filter((t) => t.state === "failed").length;
  const count = `${tools.length} ${tools.length === 1 ? "etapa" : "etapas"}`;
  const rendered = tools.findLast((t) => t.state === "ok" && t.summary.startsWith("Renderizar o vídeo") && t.output.includes("Aprovado"));
  const project = rendered && projects.find((p) => rendered.summary.endsWith(videoNumber(p.number)));
  return (
    <>
      <details className="work">
        <summary>
          <i className={now ? "dot busy" : failed ? "dot warn" : "dot done"} />
          {now ? <span role="status">{now.summary}…</span> : <span>{count}{failed ? `, ${failed} com problema` : ""}</span>}
        </summary>
        <ul>
          {tools.map((t, i) => (
            <li key={i}>
              <details className="msg-tool">
                <summary>
                  {t.summary} <span className={t.state === "ok" ? "ok" : t.state === "failed" ? "bad" : "off"}>{STATE[t.state]}</span>
                </summary>
                {t.output && <pre>{t.output}</pre>}
              </details>
            </li>
          ))}
        </ul>
      </details>
      {project && <VideoCard channel={channel} project={project} onOpen={() => onOpenVideo(project.id)} />}
    </>
  );
}

function VideoCard({ channel, project, onOpen }: { channel: Channel; project: Project; onOpen: () => void }) {
  const [render, setRender] = useState<Render | null>(null);
  const [src, setSrc] = useState<string | null>(null);
  const [poster, setPoster] = useState<string | null>(null);
  const [cover, setCover] = useState<string | null>(null);
  useEffect(() => {
    let gone = false;
    void (async () => {
      const found = (await api.getProduction(channel.id, project.id, null)).renders.find((r) => r.report.approved);
      if (!found || gone) return;
      setRender(found);
      setPoster(await mediaUrl("poster", channel.id, String(found.id)));
      setSrc(await mediaUrl("render", channel.id, String(found.id)));
      setCover(await mediaUrl("thumbnail", channel.id, project.id));
    })().catch(() => {});
    return () => {
      gone = true;
    };
  }, [project.id]);
  return (
    <section className={project.format === "9:16" ? "video-card portrait" : "video-card"} aria-label={`Vídeo ${videoNumber(project.number)} pronto`}>
      {src && <video controls preload="none" src={src} poster={poster ?? undefined} />}
      <div>
        <strong>{project.title}</strong>
        <span className="muted">
          Vídeo {videoNumber(project.number)}, {project.format}{render ? `, ${Math.round(render.seconds)} s, ${render.height}p` : ""}
        </span>
        <div className="actions">
          <FileActions url={src} name={fileName(project.title, ".mp4")} />
          <button className="button" onClick={onOpen}>Abrir vídeo</button>
        </div>
        {cover && (
          <figure className="cover">
            <img src={cover} alt={`Thumbnail de ${project.title}`} onError={() => setCover(null)} />
            <figcaption className="muted">Thumbnail</figcaption>
            <FileActions url={cover} name={fileName(project.title, "-thumbnail.png")} />
          </figure>
        )}
      </div>
    </section>
  );
}
