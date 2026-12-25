import type { Channel, Project } from "../api";
import { SetupPanel } from "./SetupPanel";
import { FOLDER_STATUS, Page, videoNumber } from "../ui";

/** Cada canal é uma trilha; cada vídeo, um clipe na proporção real (16:9 ou 9:16). */
export function OverviewView({ channels, projects, onOpen, onNew, onModels }: {
  channels: Channel[];
  projects: Project[];
  onOpen: (id: string, area?: string) => void;
  onNew: () => void;
  onModels: () => void;
}) {
  if (channels.length === 0) {
    return (
      <Page title="Crie seu primeiro canal">
        <SetupPanel onModels={onModels} />
        <div className="empty">
          <p>Cada canal tem identidade, arquivos e histórico próprios. Nada se mistura com os outros.</p>
          <button className="button primary" onClick={onNew}>Novo canal</button>
        </div>
      </Page>
    );
  }
  return (
    <Page title="Visão geral" actions={<button className="button primary" onClick={onNew}>Novo canal</button>}>
      <SetupPanel onModels={onModels} />
      <ul className="tracks">
        {channels.map((c) => {
          const clips = projects.filter((p) => p.channel_id === c.id);
          return (
            <li key={c.id} className="track">
              <button className="track-head" onClick={() => onOpen(c.id)}>
                <strong>{c.name}</strong>
                {c.folder_status === "available"
                  ? <span>{c.niche || "Nicho não definido"}</span>
                  : <span className="bad">{FOLDER_STATUS[c.folder_status]}</span>}
              </button>
              <div className="track-lane">
                {clips.map((p) => (
                  <button
                    key={p.id}
                    className={p.format === "9:16" ? "clip portrait" : "clip"}
                    title={`${p.title} (${p.format})`}
                    aria-label={`Vídeo ${videoNumber(p.number)}: ${p.title}, ${p.format}`}
                    onClick={() => onOpen(c.id, "production")}
                  >
                    {videoNumber(p.number)}
                  </button>
                ))}
                {clips.length === 0 && <span className="muted">Nenhum vídeo</span>}
              </div>
            </li>
          );
        })}
      </ul>
    </Page>
  );
}
