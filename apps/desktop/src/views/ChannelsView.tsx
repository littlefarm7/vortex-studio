import { api, type Channel } from "../api";
import { ErrorNote, FolderState, Page, useAction } from "../ui";

export function ChannelsView({ channels, onOpen, onChanged }: {
  channels: Channel[];
  onOpen: (id: string) => void;
  onChanged: () => Promise<void>;
}) {
  const { busy, error, run } = useAction();
  const active = channels.filter((c) => c.archived_at === null);
  const archived = channels.filter((c) => c.archived_at !== null);
  const setArchived = (id: string, value: boolean) =>
    run(async () => {
      await api.setChannelArchived(id, value);
      await onChanged();
    });

  return (
    <Page title="Seus canais">
      <ErrorNote message={error} />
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
              <button className="button" disabled={busy} onClick={() => setArchived(c.id, true)}>Arquivar</button>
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
                <button className="button" disabled={busy} onClick={() => setArchived(c.id, false)}>Restaurar</button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </Page>
  );
}
