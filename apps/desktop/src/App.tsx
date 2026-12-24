import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type Channel, type Project } from "./api";
import { ErrorNote } from "./ui";
import { ManualView } from "./views/ManualView";
import { ModelsView } from "./views/ModelsView";
import { ChannelWorkspace } from "./views/ChannelWorkspace";
import { ChannelsView } from "./views/ChannelsView";
import { NewChannelView } from "./views/NewChannelView";
import { OverviewView } from "./views/OverviewView";
import { SettingsView } from "./views/SettingsView";
import { SkillsView } from "./views/SkillsView";
import { ToolsView } from "./views/ToolsView";

export type Route =
  | { view: "overview" | "new" | "channels" | "skills" | "models" | "tools" | "settings" | "manual" }
  | { view: "channel"; id: string; area: string };

const NAV: { view: Exclude<Route["view"], "channel">; label: string }[] = [
  { view: "overview", label: "Visão geral" },
  { view: "new", label: "Novo canal" },
  { view: "channels", label: "Seus canais" },
  { view: "skills", label: "Biblioteca de Skills" },
  { view: "models", label: "Modelos de IA" },
  { view: "tools", label: "Ferramentas" },
  { view: "settings", label: "Configurações" },
  { view: "manual", label: "Manual" },
];

export function App() {
  const [route, setRoute] = useState<Route>({ view: "overview" });
  const [data, setData] = useState<{ channels: Channel[]; projects: Project[] } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [channels, projects] = await Promise.all([api.listChannels(), api.listProjects()]);
      setData({ channels, projects });
      setError(null);
    } catch (e) {
      setError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    void refresh();
    // Ao voltar para a janela, confere se alguma pasta foi movida ou reconectada.
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);

  const active = data?.channels.filter((c) => c.archived_at === null) ?? [];
  const openChannel = (id: string, area = "overview") => setRoute({ view: "channel", id, area });

  function content() {
    if (!data) return null;
    switch (route.view) {
      case "overview":
        return (
          <OverviewView
            channels={active}
            projects={data.projects}
            onOpen={openChannel}
            onNew={() => setRoute({ view: "new" })}
          />
        );
      case "new":
        return (
          <NewChannelView
            onCreated={async (channel) => {
              await refresh();
              openChannel(channel.id);
            }}
          />
        );
      case "channels":
        return <ChannelsView channels={data.channels} onOpen={openChannel} onChanged={refresh} />;
      case "skills":
        return <SkillsView channel={null} channels={active} />;
      case "models":
        return <ModelsView />;
      case "tools":
        return <ToolsView />;
      case "settings":
        return <SettingsView />;
      case "manual":
        return <ManualView />;
      case "channel": {
        const channel = data.channels.find((c) => c.id === route.id);
        if (!channel) return <ErrorNote message="Canal não encontrado." />;
        return (
          <ChannelWorkspace
            key={channel.id}
            channel={channel}
            channels={active}
            projects={data.projects.filter((p) => p.channel_id === channel.id)}
            area={route.area}
            onArea={(area) => openChannel(channel.id, area)}
            onChanged={refresh}
            onModels={() => setRoute({ view: "models" })}
          />
        );
      }
    }
  }

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M1 3h8l3 6 3-6h8L12 22z" /></svg>
          <div>
            <strong>Vortex Studio</strong>
            <span>Knowledge into Motion</span>
          </div>
        </div>
        <nav aria-label="Principal">
          {NAV.map((item) => (
            <button
              key={item.view}
              className="nav-item"
              aria-current={route.view === item.view ? "page" : undefined}
              onClick={() => setRoute({ view: item.view })}
            >
              {item.label}
            </button>
          ))}
        </nav>
        {active.length > 0 && (
          <nav aria-label="Canais" className="channel-nav">
            {active.map((c) => (
              <button
                key={c.id}
                className="nav-item"
                aria-current={route.view === "channel" && route.id === c.id ? "page" : undefined}
                onClick={() => openChannel(c.id)}
              >
                {c.name}
              </button>
            ))}
          </nav>
        )}
      </aside>
      <main>
        {error && (
          <div className="fatal">
            <ErrorNote message={error} />
            <button className="button" onClick={refresh}>Tentar de novo</button>
          </div>
        )}
        {content()}
      </main>
    </div>
  );
}
