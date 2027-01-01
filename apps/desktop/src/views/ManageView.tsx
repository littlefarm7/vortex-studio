import { useCallback, useEffect, useState } from "react";
import {
  api, pickFile, pickFolder,
  type Blueprint, type Channel, type ManagedResource, type SkillCatalogItem,
  type StorageBreakdown, type TrashItem,
} from "../api";
import { ErrorNote, formatDate, Page, useAction } from "../ui";
import { ActionMenu, MenuItem } from "./ActionMenu";

type Tab = "content" | "trash" | "storage" | "skills" | "history";

const KINDS: [string, string][] = [
  ["__molds", "Moldes de produção"],
  ["style", "Perfis de estilo"],
  ["dna", "DNA audiovisual"],
  ["storyboard", "Storyboards"],
  ["voice", "Perfis de voz"],
  ["asset", "Assets catalogados"],
  ["thumbnail", "Thumbnails catalogadas"],
];
const KIND_NAME = Object.fromEntries(KINDS);
const TRASH_KIND: Record<string, string> = {
  channel: "Canal", video: "Vídeo", mold: "Molde", skill: "Skill", reference: "Referência",
  script: "Roteiro", memory: "Memória", render: "Renderização", style: "Estilo", dna: "DNA audiovisual",
  storyboard: "Storyboard", voice: "Perfil de voz", asset: "Asset", thumbnail: "Thumbnail", cache: "Cache",
};
const bytes = (n: number) => n >= 1e9 ? `${(n / 1e9).toFixed(2)} GB` : n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${(n / 1e3).toFixed(1)} KB`;

export function ManageView() {
  const [tab, setTab] = useState<Tab>("content");
  const [channels, setChannels] = useState<Channel[]>([]);
  const [channelId, setChannelId] = useState("");
  const loadChannels = useCallback(async () => {
    const list = await api.listChannels();
    setChannels(list);
    setChannelId((id) => list.some((c) => c.id === id) ? id : (list[0]?.id ?? ""));
  }, []);
  useEffect(() => void loadChannels(), [loadChannels]);
  return (
    <Page title="Gerenciamento">
      <div className="tabs" role="tablist" aria-label="Gerenciamento">
        {([["content", "Conteúdo"], ["trash", "Lixeira"], ["storage", "Armazenamento"], ["skills", "Skills"], ["history", "Operações"]] as [Tab, string][]).map(([id, label]) => (
          <button key={id} role="tab" aria-selected={tab === id} className="button" onClick={() => setTab(id)}>{label}</button>
        ))}
      </div>
      {tab === "content" && <ContentManager channels={channels} channelId={channelId} onChannel={setChannelId} onChanged={loadChannels} />}
      {tab === "trash" && <TrashManager />}
      {tab === "storage" && <StorageManager channels={channels} />}
      {tab === "skills" && <SkillManager channels={channels} />}
      {tab === "history" && <OperationHistory />}
    </Page>
  );
}

function ContentManager({ channels, channelId, onChannel }: {
  channels: Channel[]; channelId: string; onChannel: (id: string) => void; onChanged: () => Promise<void>;
}) {
  const [kind, setKind] = useState("style");
  const [items, setItems] = useState<ManagedResource[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [editing, setEditing] = useState<{ id: string | null; title: string; content: string; file: string } | null>(null);
  const { busy, error, run } = useAction();
  const load = useCallback(async () => {
    if (!channelId) { setItems([]); return; }
    if (kind !== "__molds") setItems(await api.listResources(channelId, kind));
    setSelected(new Set());
  }, [channelId, kind]);
  useEffect(() => void run(load), [load]);
  const act = (work: () => Promise<unknown>) => run(async () => { await work(); await load(); });
  const toggle = (id: string) => setSelected((s) => {
    const next = new Set(s);
    if (next.has(id)) next.delete(id); else next.add(id);
    return next;
  });
  return (
    <section>
      <ErrorNote message={error} />
      <div className="provider">
        <label className="field">Canal
          <select value={channelId} onChange={(e) => onChannel(e.target.value)}>
            {channels.map((c) => <option key={c.id} value={c.id}>{c.name}{c.archived_at ? " (arquivado)" : ""}</option>)}
          </select>
        </label>
        <label className="field">Tipo de conteúdo
          <select value={kind} onChange={(e) => setKind(e.target.value)}>
            {KINDS.map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </select>
        </label>
        {kind !== "__molds" && <button className="button primary" disabled={!channelId} onClick={() => setEditing({ id: null, title: "", content: "{\n  \n}", file: "" })}>Novo</button>}
      </div>
      {kind === "__molds" && channelId && <MoldManager channelId={channelId} channels={channels} onDone={load} />}
      {channels.length === 0 && <p className="muted">Crie um canal para adicionar recursos.</p>}
      {editing && channelId && (
        <form className="form" onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            let content: unknown;
            try { content = JSON.parse(editing.content); } catch { throw { code: "invalid", message: "O conteúdo precisa ser JSON válido." }; }
            await api.saveResource(editing.id, {
              kind, channel_id: channelId, project_id: null, title: editing.title,
              content, file: editing.file.trim() || null,
            });
            setEditing(null);
            await load();
          });
        }}>
          <h2>{editing.id ? "Editar" : "Novo"} {KIND_NAME[kind]?.toLowerCase()}</h2>
          <label className="field">Título
            <input value={editing.title} onChange={(e) => setEditing({ ...editing, title: e.target.value })} required />
          </label>
          <label className="field">Conteúdo (JSON)
            <textarea rows={7} value={editing.content} onChange={(e) => setEditing({ ...editing, content: e.target.value })} />
          </label>
          <label className="field">Arquivo gerenciado (opcional)
            <input value={editing.file} placeholder="Assets/Images/arquivo.png" onChange={(e) => setEditing({ ...editing, file: e.target.value })} />
          </label>
          <div className="actions">
            <button className="button primary" disabled={busy || !editing.title.trim()}>Salvar</button>
            <button type="button" className="button" onClick={() => setEditing(null)}>Cancelar</button>
          </div>
        </form>
      )}
      {selected.size > 0 && (
        <div className="actions">
          <span className="muted">{selected.size} selecionado(s)</span>
          <button className="button" disabled={busy} onClick={() => act(async () => {
            for (const id of selected) await api.deleteResource(channelId, id);
          })}>Mover selecionados para a lixeira</button>
        </div>
      )}
      {kind !== "__molds" && items.length === 0 && <p className="muted">Nenhum item deste tipo. Crie um para começar.</p>}
      {kind !== "__molds" && <ul className="rows">
        {items.map((item) => (
          <li key={item.id}>
            {selected.size > 0 && <input type="checkbox" aria-label={`Selecionar ${item.title}`} checked={selected.has(item.id)} onChange={() => toggle(item.id)} />}
            <div className="row-main">
              <strong>{item.title}{item.archived_at ? " (arquivado)" : ""}</strong>
              <span className="muted">Versão {item.version} · atualizado em {formatDate(item.updated_at)}</span>
              {item.file && <span className="path">{item.file}</span>}
            </div>
            <ActionMenu label={`Ações de ${item.title}`}>
              <MenuItem onSelect={() => setEditing({ id: item.id, title: item.title, content: JSON.stringify(item.content, null, 2), file: item.file ?? "" })}>Editar</MenuItem>
              <MenuItem onSelect={() => act(() => api.duplicateResource(channelId, item.id))}>Duplicar</MenuItem>
              <MenuItem onSelect={() => act(() => api.archiveResource(channelId, item.id, !item.archived_at))}>{item.archived_at ? "Desarquivar" : "Arquivar"}</MenuItem>
              <MenuItem danger onSelect={() => act(() => api.deleteResource(channelId, item.id))}>Mover para a lixeira</MenuItem>
            </ActionMenu>
          </li>
        ))}
      </ul>}
    </section>
  );
}

function MoldManager({ channelId, channels, onDone }: { channelId: string; channels: Channel[]; onDone: () => Promise<void> }) {
  const [molds, setMolds] = useState<Blueprint[]>([]);
  const [title, setTitle] = useState("");
  const [transfer, setTransfer] = useState<{ id: number; to: string } | null>(null);
  const { busy, error, run } = useAction();
  const load = useCallback(async () => setMolds(await api.listBlueprints(channelId)), [channelId]);
  useEffect(() => void run(load), [load]);
  const act = (work: () => Promise<unknown>) => run(async () => { await work(); await load(); await onDone(); });
  return (
    <div>
      <ErrorNote message={error} />
      <form className="provider" onSubmit={(e) => {
        e.preventDefault();
        void act(async () => {
          const empty = { summary: "", signature: [], feasibility: "", elements: [], visual: {}, rhythm: "", narrative: {}, sound: {}, techniques: [], shots: [], materials: [], do_not_copy: [], unknowns: [] };
          await api.saveBlueprint(channelId, { id: null, title, references: [], interpretation: empty as never, notes: "Criado pelo Gerenciamento" });
          setTitle("");
        });
      }}>
        <label className="field">Novo molde
          <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Título do molde" />
        </label>
        <button className="button primary" disabled={busy || !title.trim()}>Criar molde</button>
        <button type="button" className="button" disabled={busy} onClick={() => run(async () => {
          const path = await pickFile("Molde exportado", "Moldes", ["json"]);
          if (!path) return;
          await api.importBlueprint(channelId, path);
          await load();
          await onDone();
        })}>Importar molde</button>
      </form>
      {transfer && (
        <form className="provider" onSubmit={(e) => {
          e.preventDefault();
          void act(async () => { await api.transferBlueprint(channelId, transfer.id, transfer.to); setTransfer(null); });
        }}>
          <label className="field">Transferir para
            <select value={transfer.to} onChange={(e) => setTransfer({ ...transfer, to: e.target.value })}>
              <option value="">Escolha o canal</option>
              {channels.filter((c) => c.id !== channelId).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
          </label>
          <button className="button primary" disabled={busy || !transfer.to}>Transferir</button>
          <button type="button" className="button" onClick={() => setTransfer(null)}>Cancelar</button>
        </form>
      )}
      {molds.length === 0 && <p className="muted">Nenhum molde neste canal.</p>}
      <ul className="rows">
        {molds.map((m) => (
          <li key={m.id}>
            <div className="row-main">
              <strong>{m.title}{m.is_mold ? " · molde do canal" : ""}</strong>
              <span className="muted">Versão {m.version} · {formatDate(m.updated_at)}</span>
            </div>
            <ActionMenu label={`Ações de ${m.title}`}>
              <MenuItem onSelect={() => {
                const value = window.prompt("Novo título do molde", m.title);
                if (value?.trim()) void act(() => api.updateBlueprint(channelId, m.id, value.trim()));
              }}>Renomear</MenuItem>
              <MenuItem onSelect={() => act(() => api.duplicateBlueprint(channelId, m.id, null))}>Duplicar</MenuItem>
              <MenuItem onSelect={() => {
                const version = window.prompt("Versão para restaurar (veja o histórico no molde):");
                if (version && Number(version) > 0) void act(() => api.restoreBlueprintVersion(channelId, m.id, Number(version)));
              }}>Restaurar versão anterior</MenuItem>
              <MenuItem onSelect={() => act(() => api.createBlueprintSkill(channelId, m.id))}>Regenerar Skill de produção</MenuItem>
              <MenuItem onSelect={() => setTransfer({ id: m.id, to: "" })}>Transferir entre canais</MenuItem>
              <MenuItem onSelect={() => void act(async () => {
                const dir = await pickFolder("Pasta de destino do molde exportado");
                if (dir) await api.exportBlueprint(channelId, m.id, dir);
              })}>Exportar</MenuItem>
              <MenuItem onSelect={() => act(() => api.archiveBlueprint(channelId, m.id, true))}>Arquivar</MenuItem>
              <MenuItem danger onSelect={() => {
                void (async () => {
                  const deps = await api.blueprintDependencies(channelId, m.id);
                  if (window.confirm(`Excluir “${m.title}”?${deps.length ? `\nDependências: ${deps.join("; ")}` : ""}\nOs vídeos já produzidos preservam suas versões.`)) {
                    await api.deleteBlueprint(channelId, m.id);
                    await load();
                    await onDone();
                  }
                })();
              }}>Mover para a lixeira</MenuItem>
            </ActionMenu>
          </li>
        ))}
      </ul>
    </div>
  );
}

function TrashManager() {
  const [items, setItems] = useState<TrashItem[]>([]);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [days, setDays] = useState("30");
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("");
  const { busy, error, run } = useAction();
  const load = async () => {
    const [list, retention] = await Promise.all([api.listTrash(), api.getRetention()]);
    setItems(list);
    setDays(String(retention.days));
    setSelected(new Set());
  };
  useEffect(() => void run(load), []);
  const act = (work: () => Promise<unknown>, confirmText?: string) => {
    if (confirmText && !window.confirm(confirmText)) return;
    return run(async () => { await work(); await load(); });
  };
  const toggle = (id: number) => setSelected((s) => {
    const next = new Set(s);
    if (next.has(id)) next.delete(id); else next.add(id);
    return next;
  });
  const kinds = [...new Set(items.map((i) => i.kind))].sort();
  const shown = items.filter((i) => (!kind || i.kind === kind) && i.label.toLowerCase().includes(query.toLowerCase()));
  return (
    <section>
      <ErrorNote message={error} />
      <div className="provider">
        <label className="field">Pesquisar
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Nome do item" />
        </label>
        <label className="field">Tipo
          <select value={kind} onChange={(e) => setKind(e.target.value)}>
            <option value="">Todos</option>
            {kinds.map((k) => <option key={k} value={k}>{TRASH_KIND[k] ?? k}</option>)}
          </select>
        </label>
        <label className="field">Retenção automática (dias; 0 desliga)
          <input type="number" min={0} max={3650} value={days} onChange={(e) => setDays(e.target.value)} />
        </label>
        <button className="button" disabled={busy} onClick={() => act(() => api.setRetention(Number(days)))}>Salvar retenção</button>
        <button className="button" disabled={busy} onClick={() => act(api.purgeExpired, "Remover agora os itens expirados?")}>Remover expirados</button>
      </div>
      {selected.size > 0 && (
        <div className="actions">
          <span className="muted">{selected.size} selecionado(s)</span>
          <button className="button" disabled={busy} onClick={() => act(async () => {
            for (const id of selected) await api.restoreTrash(id);
          })}>Restaurar selecionados</button>
          <button className="button danger" disabled={busy} onClick={() => act(async () => {
            for (const id of selected) await api.purgeTrash(id);
          }, "Excluir definitivamente os itens selecionados? Não será possível recuperá-los.")}>Excluir permanentemente</button>
        </div>
      )}
      <div className="actions">
        <button className="button danger" disabled={busy || items.length === 0} onClick={() => act(api.emptyTrash, "Esvaziar toda a lixeira? Os itens serão apagados definitivamente.")}>Esvaziar lixeira</button>
      </div>
      {shown.length === 0 && <p className="muted">{items.length === 0 ? "A lixeira está vazia." : "Nenhum item corresponde ao filtro."}</p>}
      <ul className="rows">
        {shown.map((item) => (
          <li key={item.id}>
            {selected.size > 0 && <input type="checkbox" aria-label={`Selecionar ${item.label}`} checked={selected.has(item.id)} onChange={() => toggle(item.id)} />}
            <div className="row-main">
              <strong>{item.label}</strong>
              <span className="muted">{TRASH_KIND[item.kind] ?? item.kind} · excluído em {formatDate(item.deleted_at)} · {bytes(item.size)}{item.expires_at ? ` · expira em ${formatDate(item.expires_at)}` : ""}</span>
              <span className="path">{item.origin || "Sem arquivos"}</span>
            </div>
            <div className="actions">
              <button className="button" disabled={busy} onClick={() => act(() => api.restoreTrash(item.id))}>Restaurar</button>
              <button className="button danger" disabled={busy} onClick={() => act(() => api.purgeTrash(item.id), `Excluir definitivamente “${item.label}”?`)}>Excluir permanentemente</button>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

function StorageManager({ channels }: { channels: Channel[] }) {
  const [report, setReport] = useState<StorageBreakdown | null>(null);
  const [files, setFiles] = useState<{ label: string; path: string; bytes: number; category: string }[]>([]);
  const [fileChannel, setFileChannel] = useState("");
  const { busy, error, run } = useAction();
  const load = async () => {
    setReport(await api.storage());
    const id = fileChannel || channels[0]?.id;
    if (id) {
      setFileChannel(id);
      setFiles(await api.managedFiles(id));
    }
  };
  useEffect(() => void run(load), [channels]);
  const cleanup = (category: string, label: string, prompt: string) => {
    if (!window.confirm(prompt)) return;
    void run(async () => {
      const [count, freed] = await api.cleanup(category);
      window.alert(`${label}: ${count} item(ns), ${bytes(freed)} liberados.`);
      await load();
    });
  };
  return (
    <section>
      <ErrorNote message={error} />
      <p className="muted">Somente diretórios gerenciados pelo Vortex entram na limpeza. Arquivos originais escolhidos pelo usuário fora deles nunca são removidos.</p>
      <div className="actions">
        <button className="button" disabled={busy} onClick={() => cleanup("temp", "Temporários", "Limpar arquivos temporários dos canais?")}>Limpar temporários</button>
        <button className="button" disabled={busy} onClick={() => cleanup("cache", "Cache", "Limpar caches e renderizações intermediárias dentro das pastas gerenciadas?")}>Limpar cache</button>
        <button className="button" disabled={busy} onClick={() => cleanup("orphans", "Órfãos", "Remover arquivos e pastas sem registro nos canais gerenciados?")}>Remover órfãos</button>
        <button className="button danger" disabled={busy} onClick={() => cleanup("trash", "Lixeira", "Esvaziar a lixeira definitivamente?")}>Esvaziar lixeira</button>
      </div>
      {report && (
        <>
          <p><strong>{bytes(report.total)}</strong> no total. Lixeira: <strong>{bytes(report.trash)}</strong>.</p>
          <ul className="rows">
            {report.items.map((item, i) => (
              <li key={`${item.path}-${i}`}>
                <div className="row-main">
                  <strong>{item.label}{item.orphan ? " · órfão" : item.duplicate ? " · duplicata" : ""}</strong>
                  <span className="muted">{item.category} · {bytes(item.bytes)}</span>
                  <span className="path">{item.path}</span>
                  {item.duplicate && <span className="muted">Igual a {item.duplicate}</span>}
                </div>
              </li>
            ))}
          </ul>
        </>
      )}
      <h2>Arquivos gerenciados do canal</h2>
      <label className="field">Canal
        <select value={fileChannel} onChange={(e) => void run(async () => {
          setFileChannel(e.target.value);
          setFiles(await api.managedFiles(e.target.value));
        })}>
          {channels.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
      </label>
      <ul className="rows">
        {files.map((file) => (
          <li key={file.path}>
            <div className="row-main">
              <strong>{file.label}</strong>
              <span className="muted">{file.category} · {bytes(file.bytes)}</span>
              <span className="path">{file.path}</span>
            </div>
            <button className="button danger" disabled={busy} onClick={() => {
              if (!window.confirm(`Mover “${file.label}” para a lixeira?`)) return;
              void run(async () => {
                await api.deleteFile(fileChannel, file.path, file.category);
                await load();
              });
            }}>Mover para a lixeira</button>
          </li>
        ))}
      </ul>
    </section>
  );
}

const CATEGORY_LABEL: Record<string, string> = {
  core: "Core Skill", global: "Global Skill", channel: "Channel Skill",
  custom: "Custom Skill", imported: "Imported Skill", experimental: "Experimental Skill",
};

function SkillManager({ channels }: { channels: Channel[] }) {
  const [items, setItems] = useState<SkillCatalogItem[]>([]);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const { error, run } = useAction();
  const load = async () => setItems(await api.skillCatalog());
  useEffect(() => void run(load), []);
  const act = (work: () => Promise<unknown>, confirmText?: string) => {
    if (confirmText && !window.confirm(confirmText)) return;
    return run(async () => { await work(); await load(); });
  };
  const shown = items.filter((s) => (!category || s.category === category) &&
    (s.name + s.description + s.slug).toLowerCase().includes(query.toLowerCase()));
  return (
    <section>
      <ErrorNote message={error} />
      <p className="muted">As Skills Core são protegidas contra exclusão. Restaurar original recria a versão distribuída com o aplicativo.</p>
      <div className="provider">
        <label className="field">Pesquisar
          <input value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <label className="field">Categoria
          <select value={category} onChange={(e) => setCategory(e.target.value)}>
            <option value="">Todas</option>
            {Object.entries(CATEGORY_LABEL).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </select>
        </label>
      </div>
      <ul className="rows">
        {shown.map((s) => (
          <li key={s.id}>
            <details className="row-details">
              <summary>
                <span className="row-main">
                  <strong>{s.name}{s.protected ? " · essencial" : ""}</strong>
                  <span className="muted">{CATEGORY_LABEL[s.category] ?? s.category} · {s.enabled ? `versão ${s.version ?? "—"} ativa` : "desativada"} · {formatDate(s.updated_at)}</span>
                </span>
              </summary>
              <p>{s.description}</p>
              <p className="muted">Origem: {s.origin} · {s.channels.length ? `Canais: ${s.channels.join(", ")}` : "Global"} · Histórico: {s.history} evento(s)</p>
              {s.dependencies.length > 0 && <p className="muted">Dependências: {s.dependencies.join(", ")}</p>}
              <p className="muted">Ferramentas: {s.tools.join(", ")}</p>
              <pre className="command" tabIndex={0}>{JSON.stringify(s.tests, null, 2)}</pre>
            </details>
            <ActionMenu label={`Ações de ${s.name}`}>
              {!s.protected && <MenuItem onSelect={() => act(() => api.setSkillEnabled(s.id, !s.enabled))}>{s.enabled ? "Desativar" : "Ativar"}</MenuItem>}
              {s.category === "core" && <MenuItem onSelect={() => act(() => api.resetBuiltinSkill(s.slug), `Restaurar ${s.name} para a versão original do aplicativo?`)}>Restaurar original</MenuItem>}
              {!s.protected && s.channel_id === null && <MenuItem danger onSelect={() => act(() => api.deleteSkill(s.id), `Mover a Skill “${s.name}” para a lixeira?`)}>Mover para a lixeira</MenuItem>}
              {!s.protected && s.channel_id !== null && <MenuItem danger onSelect={() => act(() => api.deleteSkill(s.id), `Mover a Skill “${s.name}” para a lixeira?`)}>Mover para a lixeira</MenuItem>}
              <MenuItem onSelect={() => act(async () => {
                const dir = await pickFolder("Pasta de destino da exportação");
                if (dir) await api.exportSkill(s.id, dir);
              })}>Exportar</MenuItem>
              {s.channel_id !== null && channels.some((c) => c.id !== s.channel_id) && (
                <MenuItem onSelect={() => act(() => api.copySkill(s.id, channels.find((c) => c.id !== s.channel_id)?.id ?? null))}>Copiar para outro canal</MenuItem>
              )}
            </ActionMenu>
          </li>
        ))}
      </ul>
    </section>
  );
}

function OperationHistory() {
  const [rows, setRows] = useState<Record<string, unknown>[]>([]);
  const { error, run } = useAction();
  useEffect(() => void run(async () => setRows(await api.managementHistory())), []);
  return (
    <section>
      <ErrorNote message={error} />
      {rows.length === 0 && <p className="muted">Nenhuma operação registrada.</p>}
      <ol className="events">
        {rows.map((row) => (
          <li key={String(row.id)}>
            <time>{formatDate(Number(row.created_at))}</time>
            <span>{String(row.action)} · {String(row.kind)} · {String(row.detail)}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
