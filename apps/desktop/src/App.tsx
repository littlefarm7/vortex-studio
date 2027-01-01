import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, type Channel, type Project } from "./api";
import { Logo } from "./Logo";
import { isPhone } from "./phone";
import { ErrorNote } from "./ui";
import { ManualView } from "./views/ManualView";
import { ManageView } from "./views/ManageView";
import { ModelsView } from "./views/ModelsView";
import { ChannelWorkspace } from "./views/ChannelWorkspace";
import { ChannelsView } from "./views/ChannelsView";
import { NewChannelView } from "./views/NewChannelView";
import { Picker } from "./views/Picker";
import { OverviewView } from "./views/OverviewView";
import { SettingsView } from "./views/SettingsView";
import { SkillsView } from "./views/SkillsView";
import { ToolsView } from "./views/ToolsView";

export type Route =
  | { view: "overview" | "new" | "channels" | "skills" | "models" | "tools" | "manage" | "settings" | "manual" }
  | { view: "channel"; id: string; area: string };

const NAV: { view: Exclude<Route["view"], "channel">; label: string }[] = [
  { view: "overview", label: "Visão geral" },
  { view: "new", label: "Novo canal" },
  { view: "channels", label: "Seus canais" },
  { view: "skills", label: "Biblioteca de Skills" },
  { view: "models", label: "Modelos de IA" },
  { view: "tools", label: "Ferramentas" },
  { view: "manage", label: "Gerenciamento" },
  { view: "settings", label: "Configurações" },
  { view: "manual", label: "Manual" },
];

export function App() {
  const [route, show] = useState<Route>({ view: "overview" });
  const [menu, setMenu] = useState(false);
  const setRoute = (next: Route) => {
    setMenu(false);
    show(next);
    // O botão Voltar do Android percorre as telas.
    if (isPhone) history.pushState(next, "");
  };
  useEffect(() => {
    if (!isPhone) return;
    history.replaceState({ view: "overview" }, "");
    const back = (e: PopStateEvent) => {
      setMenu(false);
      if (e.state) show(e.state as Route);
    };
    window.addEventListener("popstate", back);
    return () => window.removeEventListener("popstate", back);
  }, []);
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
  const openChannel = (id: string, area = "create") => setRoute({ view: "channel", id, area });

  const title = route.view === "channel"
    ? data?.channels.find((c) => c.id === route.id)?.name ?? "Vortex Studio"
    : NAV.find((n) => n.view === route.view)?.label;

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
            onModels={() => setRoute({ view: "models" })}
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
      case "manage":
        return <ManageView />;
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
    <div className={menu ? "shell menu-open" : "shell"}>
      <header className="phone-bar">
        <button className="phone-menu" aria-label={menu ? "Fechar menu" : "Abrir menu"} aria-expanded={menu} onClick={() => setMenu(!menu)}>
          <svg viewBox="0 0 20 20" aria-hidden="true"><path d={menu ? "M4 4l12 12M16 4L4 16" : "M3 5.5h14M3 10h14M3 14.5h14"} /></svg>
        </button>
        <Logo />
        <strong>{title}</strong>
      </header>
      {menu && <div className="phone-shade" onClick={() => setMenu(false)} />}
      <aside className="sidebar">
        <div className="brand">
          <Logo />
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
      <Picker />
      {isPhone && <p className="offline" role="status">Sem conexão com o computador. Tentando de novo…</p>}
    </div>
  );
}
