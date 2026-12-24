import { useCallback, useEffect, useState } from "react";
import {
  api, pickFolder,
  type Channel, type Skill, type SkillCheck, type SkillDetail, type SkillDraft, type SkillVersionView, type VersionStatus,
} from "../api";
import { ErrorNote, formatDate, Page, useAction } from "../ui";
import { FolderButton } from "./FileActions";

type Screen = { name: "list" } | { name: "new" } | { name: "skill"; id: string };

/** Biblioteca global (`channel` nulo) ou de um canal. */
export function SkillsView({ channel, channels }: { channel: Channel | null; channels: Channel[] }) {
  const [screen, setScreen] = useState<Screen>({ name: "list" });
  const channelId = channel?.id ?? null;
  const open = (id: string) => setScreen({ name: "skill", id });
  const back = () => setScreen({ name: "list" });

  if (screen.name === "new") {
    return (
      <SkillForm
        title="Nova Skill"
        action="Criar Skill"
        initial={EMPTY}
        onCancel={back}
        onSubmit={async (draft) => open((await api.createSkill(channelId, draft)).skill_id)}
      />
    );
  }
  if (screen.name === "skill") {
    return <SkillPage key={screen.id} id={screen.id} channels={channels} channel={channel} onBack={back} />;
  }
  return <SkillList channel={channel} onOpen={open} onNew={() => setScreen({ name: "new" })} />;
}

function skillState(s: Skill): { text: string; tone: "ok" | "off" | "bad" } {
  if (!s.enabled) return { text: "Desativada", tone: "off" };
  if (s.active_version === null) return { text: "Nenhuma versão validada", tone: "bad" };
  return { text: `Versão ${s.active_version} em uso`, tone: "ok" };
}

function SkillList({ channel, onOpen, onNew }: {
  channel: Channel | null;
  onOpen: (id: string) => void;
  onNew: () => void;
}) {
  const [own, setOwn] = useState<Skill[] | null>(null);
  const [global, setGlobal] = useState<Skill[]>([]);
  const { busy, error, run } = useAction();
  const channelId = channel?.id ?? null;
  // `channel` muda quando o agente termina uma ação: ele pode ter criado uma Skill.
  useEffect(
    () =>
      void run(async () => {
        setOwn(await api.listSkills(channelId));
        if (channelId) setGlobal(await api.listSkills(null));
      }),
    [channel],
  );
  const inherited = global.filter((g) => !own?.some((o) => o.slug === g.slug));

  return (
    <Page
      title="Biblioteca de Skills"
      actions={
        <>
          <button
            className="button"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const dir = await pickFolder("Pasta da Skill, com o arquivo SKILL.md");
                if (dir) onOpen((await api.importSkill(channelId, null, dir)).skill_id);
              })
            }
          >
            Importar pasta
          </button>
          <button className="button primary" onClick={onNew}>Nova Skill</button>
        </>
      }
    >
      <p className="muted">
        {channel
          ? "Skills ensinam ao agente um método de trabalho. As daqui valem só para este canal."
          : "Skills globais valem para todos os canais. Um canal pode ter a própria versão de uma delas."}
      </p>
      <ErrorNote message={error} />
      {own?.length === 0 && (
        <p>{channel ? "Este canal ainda não tem Skills próprias. Crie uma ou peça ao assistente." : "Nenhuma Skill global."}</p>
      )}
      <SkillRows skills={own ?? []} onOpen={onOpen} />
      {channel && inherited.length > 0 && (
        <section>
          <h2>Globais disponíveis neste canal</h2>
          <SkillRows skills={inherited} onOpen={onOpen} />
        </section>
      )}
    </Page>
  );
}

function SkillRows({ skills, onOpen }: { skills: Skill[]; onOpen: (id: string) => void }) {
  return (
    <ul className="rows">
      {skills.map((s) => {
        const state = skillState(s);
        return (
          <li key={s.id}>
            <div className="row-main">
              <strong>{s.name}</strong>
              <span className="muted">{s.description}</span>
              <span className={`state ${state.tone}`}>{state.text}</span>
            </div>
            <button className="button" aria-label={`Abrir ${s.name}`} onClick={() => onOpen(s.id)}>Abrir</button>
          </li>
        );
      })}
    </ul>
  );
}

const STATUS: Record<VersionStatus, { text: string; tone: string }> = {
  valid: { text: "Validada", tone: "ok" },
  pending: { text: "Validação pendente", tone: "warn" },
  invalid: { text: "Reprovada", tone: "bad" },
};
const CHECK_TONE: Record<SkillCheck["level"], string> = { ok: "ok", warning: "warn", pending: "warn", error: "bad" };

function SkillPage({ id, channel, channels, onBack }: {
  id: string;
  channel: Channel | null;
  channels: Channel[];
  onBack: () => void;
}) {
  const [detail, setDetail] = useState<SkillDetail | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [view, setView] = useState<SkillVersionView | null>(null);
  const [editing, setEditing] = useState(false);
  const [message, setMessage] = useState("");
  const { busy, error, run } = useAction();

  const load = useCallback(async () => setDetail(await api.getSkill(id)), [id]);
  useEffect(() => void run(load), [load, channel]);
  const number = selected ?? detail?.skill.active_version ?? detail?.versions[0]?.number ?? null;
  useEffect(() => {
    setView(null);
    if (number !== null) void run(async () => setView(await api.viewSkillVersion(id, number)));
  }, [id, number]);

  /** Executa, recarrega e mostra o que aconteceu. */
  const act = (action: () => Promise<string | void>) =>
    run(async () => {
      setMessage("");
      const done = await action();
      await load();
      if (done) setMessage(done);
    });

  if (!detail || number === null) {
    return (
      <Page title="Skill" actions={<button className="button" onClick={onBack}>Voltar às Skills</button>}>
        <ErrorNote message={error} />
        {detail && <p>Esta Skill não tem nenhuma versão gravada.</p>}
      </Page>
    );
  }
  const { skill, versions, events } = detail;
  const version = versions.find((v) => v.number === number);

  if (editing && view) {
    return (
      <SkillForm
        title={`Nova versão de ${skill.name}`}
        action="Salvar nova versão"
        askNotes
        initial={{ ...view.manifest, instructions: view.instructions }}
        onCancel={() => setEditing(false)}
        onSubmit={async (draft, notes) => {
          const saved = await api.updateSkill(id, number, draft, notes);
          await load();
          setSelected(saved.version);
          setEditing(false);
        }}
      />
    );
  }

  const state = skillState(skill);
  // Uma global aberta a partir de um canal é só para consulta e cópia.
  const readOnly = channel !== null && skill.channel_id === null;
  const targets = channels.filter((c) => c.id !== skill.channel_id);

  return (
    <Page title={skill.name} actions={<button className="button" onClick={onBack}>Voltar às Skills</button>}>
      <p>{skill.description}</p>
      <p className="muted">
        Identificador: {skill.slug}. {skill.channel_id ? "Skill deste canal." : "Skill global."}
      </p>
      <span className={`state ${state.tone}`}>{state.text}</span>
      <div className="actions">
        {!readOnly && (
          <>
            <button className="button" disabled={busy || !view} onClick={() => setEditing(true)}>Editar</button>
            <button
              className="button"
              disabled={busy}
              onClick={() =>
                act(async () => {
                  const dir = await pickFolder(`Pasta com a nova versão de ${skill.name}`);
                  if (dir) setSelected((await api.importSkill(null, id, dir)).version);
                })
              }
            >
              Importar nova versão
            </button>
            <button className="button" disabled={busy} onClick={() => act(() => api.setSkillEnabled(id, !skill.enabled))}>
              {skill.enabled ? "Desativar" : "Ativar"}
            </button>
          </>
        )}
        <FolderButton disabled={busy} onOpen={() => run(() => api.openSkillFolder(id))} />
      </div>
      <ErrorNote message={error} />
      <p role="status" className={message ? "toast ok" : undefined}>{message}</p>

      <section>
        <h2>Versão {number}</h2>
        {version && (
          <>
            <span className={`state ${STATUS[version.status].tone}`}>{STATUS[version.status].text}</span>
            {version.report.length > 0 && (
              <ul className="checks-list">
                {version.report.map((c, i) => <li key={i} className={CHECK_TONE[c.level]}>{c.message}</li>)}
              </ul>
            )}
            {view && !view.intact && (
              <p className="error">
                Os arquivos desta versão foram alterados fora do aplicativo. Ela não pode ser usada. Restaure outra versão
                ou importe a pasta como nova versão.
              </p>
            )}
            {!readOnly && view?.intact && (
              <div className="actions">
                {version.status === "valid" && skill.active_version !== number && (
                  <button
                    className="button primary"
                    disabled={busy}
                    onClick={() => act(async () => { await api.restoreSkill(id, number); return `Versão ${number} restaurada`; })}
                  >
                    Usar esta versão
                  </button>
                )}
                {version.status !== "valid" && view.manifest.test && (
                  <button className="button primary" disabled={busy} onClick={() => act(async () => void (await api.validateSkill(id, number, true)))}>
                    {busy ? "Executando…" : "Executar teste"}
                  </button>
                )}
                {version.status !== "valid" && !view.manifest.test && (
                  <button className="button" disabled={busy} onClick={() => act(async () => void (await api.validateSkill(id, number, false)))}>
                    Validar de novo
                  </button>
                )}
              </div>
            )}
            {!readOnly && version.status !== "valid" && view?.manifest.test && (
              <p className="muted">
                O teste executa {view.manifest.test} neste computador, com acesso aos seus arquivos. Leia o código abaixo antes.
              </p>
            )}
          </>
        )}
      </section>

      {view && (
        <>
          <section>
            <h2>Instruções</h2>
            <pre className="skill-text" tabIndex={0}>{view.instructions}</pre>
          </section>
          {view.manifest.quality.length > 0 && (
            <section>
              <h2>Critérios de qualidade</h2>
              <ul className="bullets">{view.manifest.quality.map((q, i) => <li key={i}>{q}</li>)}</ul>
            </section>
          )}
          <Requirements dependencies={view.manifest.dependencies} />
          {view.files.length > 0 && (
            <section>
              <h2>Arquivos</h2>
              {view.files.map((f) => <SkillFile key={`${number}-${f.path}`} id={id} version={number} path={f.path} />)}
            </section>
          )}
        </>
      )}

      <section>
        <h2>Versões</h2>
        <ul className="rows">
          {versions.map((v) => (
            <li key={v.number}>
              <div className="row-main">
                <strong>Versão {v.number}{v.number === skill.active_version ? ", em uso" : ""}</strong>
                <span className="muted">
                  {{ agent: "Criada pelo agente", user: "Criada por você", app: "Veio com o aplicativo" }[v.author]} em {formatDate(v.created_at)}
                </span>
                {v.notes && <span>{v.notes}</span>}
                <span className={`state ${STATUS[v.status].tone}`}>{STATUS[v.status].text}</span>
              </div>
              <button
                className="button"
                disabled={v.number === number}
                aria-label={`Ver versão ${v.number}`}
                onClick={() => setSelected(v.number)}
              >
                {v.number === number ? "Aberta" : "Ver"}
              </button>
            </li>
          ))}
        </ul>
      </section>

      {skill.active_version !== null && (skill.channel_id !== null || targets.length > 0) && (
        <section>
          <h2>Copiar</h2>
          <p className="muted">A cópia é independente: mudanças em uma não afetam a outra.</p>
          <CopyForm
            targets={targets}
            allowGlobal={skill.channel_id !== null}
            busy={busy}
            onCopy={(target, name) =>
              act(async () => {
                const saved = await api.copySkill(id, target);
                return saved.status === "valid" ? `Copiada para ${name}` : `Copiada para ${name}. Falta executar o teste lá.`;
              })
            }
          />
        </section>
      )}

      <section>
        <h2>Histórico</h2>
        <ol className="events">
          {events.map((e, i) => (
            <li key={i}>
              <time dateTime={new Date(e.created_at).toISOString()}>{formatDate(e.created_at)}</time>
              <span>{e.message}</span>
            </li>
          ))}
        </ol>
      </section>
    </Page>
  );
}

function Requirements({ dependencies: d }: { dependencies: SkillDraft["dependencies"] }) {
  const groups = ([["Programas", d.programs], ["Pacotes Python", d.python], ["Pacotes npm", d.npm]] as const)
    .filter(([, items]) => items.length > 0);
  if (groups.length === 0) return null;
  return (
    <section>
      <h2>Dependências</h2>
      <dl>
        {groups.map(([label, items]) => (
          <div key={label} className="fact"><dt>{label}</dt><dd>{items.join(", ")}</dd></div>
        ))}
      </dl>
    </section>
  );
}

function SkillFile({ id, version, path }: { id: string; version: number; path: string }) {
  const [content, setContent] = useState<string | null>(null);
  const { error, run } = useAction();
  return (
    <details
      onToggle={(e) => {
        if (e.currentTarget.open && content === null) {
          void run(async () => setContent(await api.readSkillFile(id, version, path)));
        }
      }}
    >
      <summary>{path}</summary>
      <ErrorNote message={error} />
      {content !== null && <pre tabIndex={0}>{content}</pre>}
    </details>
  );
}

function CopyForm({ targets, allowGlobal, busy, onCopy }: {
  targets: Channel[];
  allowGlobal: boolean;
  busy: boolean;
  onCopy: (channelId: string | null, name: string) => void;
}) {
  const [target, setTarget] = useState(allowGlobal ? "" : (targets[0]?.id ?? ""));
  return (
    <form
      className="provider"
      onSubmit={(e) => {
        e.preventDefault();
        onCopy(target || null, targets.find((c) => c.id === target)?.name ?? "as Skills globais");
      }}
    >
      <label className="field">
        Destino
        <select value={target} onChange={(e) => setTarget(e.target.value)}>
          {allowGlobal && <option value="">Skills globais</option>}
          {targets.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
      </label>
      <button className="button" disabled={busy}>Copiar Skill</button>
    </form>
  );
}

const EMPTY: SkillDraft = {
  name: "",
  description: "",
  instructions: "",
  quality: [],
  dependencies: { programs: [], python: [], npm: [] },
};

const split = (text: string, separator: string | RegExp) => text.split(separator).map((t) => t.trim()).filter(Boolean);

function SkillForm({ title, action, initial, askNotes, onSubmit, onCancel }: {
  title: string;
  action: string;
  initial: SkillDraft;
  askNotes?: boolean;
  onSubmit: (draft: SkillDraft, notes: string) => Promise<void>;
  onCancel: () => void;
}) {
  const [name, setName] = useState(initial.name);
  const [description, setDescription] = useState(initial.description);
  const [instructions, setInstructions] = useState(initial.instructions);
  const [quality, setQuality] = useState(initial.quality.join("\n"));
  const [programs, setPrograms] = useState(initial.dependencies.programs.join(", "));
  const [python, setPython] = useState(initial.dependencies.python.join(", "));
  const [npm, setNpm] = useState(initial.dependencies.npm.join(", "));
  const [notes, setNotes] = useState("");
  const { busy, error, run } = useAction();

  return (
    <Page title={title}>
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          void run(() =>
            onSubmit(
              {
                name,
                description,
                instructions,
                quality: split(quality, "\n"),
                dependencies: { programs: split(programs, ","), python: split(python, ","), npm: split(npm, ",") },
              },
              notes,
            ),
          );
        }}
      >
        <label className="field">
          Nome
          <input value={name} maxLength={80} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="field">
          Quando usar
          <textarea rows={2} maxLength={1024} value={description} onChange={(e) => setDescription(e.target.value)} placeholder="Cria mapas animados. Use em vídeos que mostram rotas ou fronteiras." />
        </label>
        <label className="field">
          Instruções
          <textarea rows={12} value={instructions} onChange={(e) => setInstructions(e.target.value)} placeholder="Passo a passo que o agente deve seguir" />
        </label>
        <label className="field">
          Critérios de qualidade
          <textarea rows={3} value={quality} onChange={(e) => setQuality(e.target.value)} placeholder="Um por linha" />
        </label>
        <div className="field-row">
          <label className="field">
            Programas
            <input value={programs} onChange={(e) => setPrograms(e.target.value)} placeholder="ffmpeg, node" />
          </label>
          <label className="field">
            Pacotes Python
            <input value={python} onChange={(e) => setPython(e.target.value)} />
          </label>
          <label className="field">
            Pacotes npm
            <input value={npm} onChange={(e) => setNpm(e.target.value)} />
          </label>
        </div>
        {askNotes && (
          <label className="field">
            O que mudou
            <input value={notes} onChange={(e) => setNotes(e.target.value)} />
          </label>
        )}
        <p className="muted">Para incluir scripts e outros arquivos, importe uma pasta ou peça ao assistente do canal.</p>
        <ErrorNote message={error} />
        <div className="actions">
          <button className="button primary" disabled={busy || !name.trim() || !description.trim() || !instructions.trim()}>{action}</button>
          <button type="button" className="button" disabled={busy} onClick={onCancel}>Cancelar</button>
        </div>
      </form>
    </Page>
  );
}
