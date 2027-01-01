import { useEffect, useState } from "react";
import { api, type Channel, type ChannelSummary, type DeleteOptions } from "../api";
import { ErrorNote, FolderState, Page, useAction } from "../ui";
import { ActionMenu, MenuItem } from "./ActionMenu";

export function ChannelsView({ channels, onOpen, onChanged }: {
  channels: Channel[];
  onOpen: (id: string) => void;
  onChanged: () => Promise<void>;
}) {
  const { busy, error, run } = useAction();
  const active = channels.filter((c) => c.archived_at === null);
  const archived = channels.filter((c) => c.archived_at !== null);
  const [editing, setEditing] = useState<Channel | null>(null);
  const [removing, setRemoving] = useState<{ channel: Channel; summary: ChannelSummary } | null>(null);
  const [recovering, setRecovering] = useState(false);
  const setArchived = (id: string, value: boolean) =>
    run(async () => {
      await api.setChannelArchived(id, value);
      await onChanged();
    });
  const duplicate = (c: Channel) => run(async () => {
    await api.duplicateChannel(c.id, null);
    await onChanged();
  });
  const openDelete = (c: Channel) => run(async () => {
    const summary = await api.channelSummary(c.id);
    setRemoving({ channel: c, summary });
  });
  const remove = (mode: "keep_only" | "full" | "archive" | "trash") => {
    if (!removing) return;
    const c = removing.channel;
    const ask = mode === "keep_only"
      ? `Excluir o cadastro de “${c.name}”? Os arquivos continuam na pasta original.`
      : mode === "full"
      ? `Excluir “${c.name}” e todos os conteúdos exclusivos? Serão enviados para a lixeira e poderão ser restaurados.`
      : mode === "trash"
      ? `Mover “${c.name}” e seus conteúdos para a lixeira?`
      : `Arquivar “${c.name}”? Os dados serão preservados.`;
    if (!window.confirm(ask)) return;
    void run(async () => {
      await api.deleteChannel(c.id, mode);
      setRemoving(null);
      await onChanged();
    });
  };
  if (recovering) return <RecoverTrash onBack={() => setRecovering(false)} onChanged={onChanged} />;
  return (
    <Page title="Seus canais">
      <ErrorNote message={error} />
      <div className="actions">
        <button className="button" onClick={() => setRecovering(true)}>Abrir lixeira</button>
      </div>
      {editing && (
        <ChannelEdit channel={editing} onCancel={() => setEditing(null)} onSaved={async () => {
          setEditing(null);
          await onChanged();
        }} />
      )}
      {removing && (
        <section className="problem" role="dialog" aria-label={`Excluir ${removing.channel.name}`}>
          <h2>Excluir “{removing.channel.name}”</h2>
          <p>Confira o que está associado a este canal. Recursos globais e de outros canais nunca são apagados.</p>
          <dl>
            <div className="fact"><dt>Vídeos</dt><dd>{removing.summary.videos}</dd></div>
            <div className="fact"><dt>Projetos</dt><dd>{removing.summary.projects}</dd></div>
            <div className="fact"><dt>Moldes</dt><dd>{removing.summary.molds}</dd></div>
            <div className="fact"><dt>Skills específicas</dt><dd>{removing.summary.channel_skills}</dd></div>
            <div className="fact"><dt>Referências</dt><dd>{removing.summary.references}</dd></div>
            <div className="fact"><dt>DNA audiovisual</dt><dd>{removing.summary.dna ? "Sim" : "Não"}</dd></div>
            <div className="fact"><dt>Memórias</dt><dd>{removing.summary.memories}</dd></div>
            <div className="fact"><dt>Assets exclusivos</dt><dd>{removing.summary.exclusive_assets}</dd></div>
            <div className="fact"><dt>Roteiros</dt><dd>{removing.summary.scripts}</dd></div>
            <div className="fact"><dt>Thumbnails</dt><dd>{removing.summary.thumbnails}</dd></div>
            <div className="fact"><dt>Renderizações</dt><dd>{removing.summary.renders}</dd></div>
            <div className="fact"><dt>Históricos</dt><dd>{removing.summary.history}</dd></div>
            <div className="fact"><dt>Checkpoints</dt><dd>{removing.summary.checkpoints}</dd></div>
            <div className="fact"><dt>Espaço ocupado</dt><dd>{Math.round(removing.summary.bytes / 1024)} KB</dd></div>
          </dl>
          <div className="actions">
            <button className="button" disabled={busy} onClick={() => setRemoving(null)}>Cancelar</button>
            <button className="button" disabled={busy} onClick={() => remove("archive")}>Arquivar canal</button>
            <button className="button" disabled={busy} onClick={() => remove("trash")}>Mover para a lixeira</button>
            <button className="button" disabled={busy} onClick={() => remove("keep_only")}>Excluir somente o canal</button>
            <button className="button danger" disabled={busy} onClick={() => remove("full")}>Excluir canal e conteúdos associados</button>
          </div>
        </section>
      )}
      {active.length === 0 && <p className="muted">Nenhum canal ativo.</p>}
      <ul className="rows">
        {active.map((c) => (
          <li key={c.id}>
            <div className="row-main">
              <strong>{c.name}</strong>
              <span className="path">{c.dir_path}</span>
              <FolderState status={c.folder_status} />
            </div>
            <div className="actions">
              <button className="button" onClick={() => onOpen(c.id)}>Abrir canal</button>
              <ActionMenu label={`Ações de ${c.name}`}>
                <MenuItem onSelect={() => onOpen(c.id)}>Abrir</MenuItem>
                <MenuItem onSelect={() => setEditing(c)}>Editar</MenuItem>
                <MenuItem onSelect={() => setArchived(c.id, true)}>Arquivar</MenuItem>
                <MenuItem onSelect={() => duplicate(c)}>Duplicar</MenuItem>
                <MenuItem danger onSelect={() => openDelete(c)}>Excluir…</MenuItem>
              </ActionMenu>
            </div>
          </li>
        ))}
      </ul>
      {archived.length > 0 && (
        <section>
          <h2>Arquivados</h2>
          <p className="muted">Os arquivos e o histórico destes canais continuam guardados.</p>
          <ul className="rows">
            {archived.map((c) => (
              <li key={c.id}>
                <div className="row-main">
                  <strong>{c.name}</strong>
                  <span className="path">{c.dir_path}</span>
                </div>
                <div className="actions">
                  <button className="button" disabled={busy} onClick={() => setArchived(c.id, false)}>Restaurar</button>
                  <ActionMenu label={`Ações de ${c.name}`}>
                    <MenuItem onSelect={() => setEditing(c)}>Editar</MenuItem>
                    <MenuItem onSelect={() => duplicate(c)}>Duplicar</MenuItem>
                    <MenuItem danger onSelect={() => openDelete(c)}>Excluir…</MenuItem>
                  </ActionMenu>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Page>
  );
}

function ChannelEdit({ channel, onCancel, onSaved }: { channel: Channel; onCancel: () => void; onSaved: () => Promise<void> }) {
  const [name, setName] = useState(channel.name);
  const [description, setDescription] = useState(channel.description);
  const [niche, setNiche] = useState(channel.niche);
  const { busy, error, run } = useAction();
  return (
    <form className="form" onSubmit={(e) => {
      e.preventDefault();
      void run(async () => {
        await api.updateChannel(channel.id, {
          name, description, niche, audience: channel.audience, platforms: channel.platforms,
          guidelines: channel.guidelines, visual_style: channel.visual_style, language: channel.language,
        });
        await onSaved();
      });
    }}>
      <h2>Editar canal</h2>
      <label className="field">Nome<input value={name} onChange={(e) => setName(e.target.value)} /></label>
      <label className="field">Descrição<textarea rows={2} value={description} onChange={(e) => setDescription(e.target.value)} /></label>
      <label className="field">Nicho<input value={niche} onChange={(e) => setNiche(e.target.value)} /></label>
      <ErrorNote message={error} />
      <div className="actions">
        <button className="button primary" disabled={busy || !name.trim()}>Salvar</button>
        <button type="button" className="button" onClick={onCancel}>Cancelar</button>
      </div>
    </form>
  );
}

function RecoverTrash({ onBack, onChanged }: { onBack: () => void; onChanged: () => Promise<void> }) {
  const [items, setItems] = useState<Awaited<ReturnType<typeof api.listTrash>> | null>(null);
  const { busy, error, run } = useAction();
  useEffect(() => void run(async () => setItems(await api.listTrash())), []);
  return (
    <Page title="Lixeira de canais" actions={<button className="button" onClick={onBack}>Voltar</button>}>
      <ErrorNote message={error} />
      {items?.filter((i) => i.kind === "channel").length === 0 && <p className="muted">Nenhum canal na lixeira.</p>}
      <ul className="rows">
        {items?.filter((i) => i.kind === "channel").map((item) => (
          <li key={item.id}>
            <div className="row-main"><strong>{item.label}</strong><span className="path">{item.origin}</span></div>
            <button className="button" disabled={busy} onClick={() => void run(async () => {
              await api.restoreTrash(item.id);
              await onChanged();
              setItems(await api.listTrash());
            })}>Restaurar canal</button>
          </li>
        ))}
      </ul>
    </Page>
  );
}

// Mantém o tipo usado pelo modal de exclusão em vídeos em um só lugar.
export type { DeleteOptions };
