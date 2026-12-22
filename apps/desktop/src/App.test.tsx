import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test } from "vitest";
import { App } from "./App";
import type { Channel, Project } from "./api";
import { AREAS } from "./areas";

// O backend real é coberto pelos testes em Rust e pelo teste ponta a ponta.
// Aqui, um substituto mínimo verifica só o comportamento da interface.
const channel = (over: Partial<Channel> = {}): Channel => ({
  id: "c1", name: "Geopolítica Oculta", description: "", niche: "Geopolítica", audience: "", platforms: ["YouTube"],
  guidelines: "", visual_style: "", language: "", dir_path: "/x/Geopolitica-Oculta", folder_status: "available",
  created_at: 0, updated_at: 0, archived_at: null, ...over,
});

function backend(channels: Channel[], handlers: Record<string, (args: any) => unknown> = {}, projects: Project[] = []) {
  mockIPC((cmd, args) => {
    if (handlers[cmd]) return handlers[cmd](args);
    if (cmd === "list_channels") return [...channels];
    if (cmd === "list_projects") return [...projects];
    if (cmd === "get_settings") return { storage_root: "/docs/VortexStudio", database: "", logs: null, version: "0.1.0" };
    throw new Error(`comando inesperado: ${cmd}`);
  });
}

const areaNav = (name: RegExp) => within(screen.getByRole("navigation", { name: /Áreas de/ })).getByRole("button", { name });

test("cria um canal e abre o espaço dele", async () => {
  const channels: Channel[] = [];
  let sent: any;
  backend(channels, {
    create_channel: (args) => {
      sent = args;
      channels.push(channel({ name: args.identity.name }));
      return channels[0];
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("heading", { name: "Crie seu primeiro canal" });
  await user.click(within(screen.getByRole("main")).getByRole("button", { name: "Novo canal" }));
  expect(screen.getByRole("button", { name: "Criar canal" })).toBeDisabled();
  await user.type(screen.getByLabelText("Nome"), "Geopolítica Oculta");
  await user.click(screen.getByLabelText("TikTok"));
  await user.click(screen.getByRole("button", { name: "Criar canal" }));
  await screen.findByRole("heading", { name: "Geopolítica Oculta" });
  expect(sent.identity.platforms).toEqual(["TikTok"]);
  expect(sent.parent).toBeNull();
});

test("mostra o erro do backend e mantém o que foi digitado", async () => {
  backend([], { create_channel: () => { throw { code: "duplicate_name", message: "Já existe um canal com esse nome." }; } });
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("heading", { name: "Crie seu primeiro canal" });
  await user.click(within(screen.getByRole("main")).getByRole("button", { name: "Novo canal" }));
  await user.type(screen.getByLabelText("Nome"), "Repetido");
  await user.click(screen.getByRole("button", { name: "Criar canal" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Já existe um canal com esse nome.");
  expect(screen.getByLabelText("Nome")).toHaveValue("Repetido");
});

test("áreas não implementadas informam o estado e não têm ações", async () => {
  backend([channel()]);
  const user = userEvent.setup();
  const { container } = render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  const planned = AREAS.filter((a) => a.planned);
  expect(AREAS).toHaveLength(12);
  for (const area of planned) {
    await user.click(areaNav(new RegExp(`^${area.label}`)));
    expect(screen.getByRole("heading", { name: area.label })).toBeInTheDocument();
    expect(screen.getByText(/Ainda não disponível/)).toBeInTheDocument();
    expect(container.querySelectorAll(".workspace-main button")).toHaveLength(0);
  }
});

test("pasta ausente bloqueia a criação de vídeo e oferece localizar", async () => {
  backend([channel({ folder_status: "missing" })]);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  expect(screen.getByRole("alert")).toHaveTextContent("Pasta não encontrada");
  expect(screen.getByRole("button", { name: "Localizar pasta" })).toBeEnabled();
  await user.click(areaNav(/^Produção/));
  await user.type(screen.getByLabelText("Título do vídeo"), "Teste");
  expect(screen.getByRole("button", { name: "Criar vídeo" })).toBeDisabled();
});

test("rascunho da identidade sobrevive à troca de área", async () => {
  backend([channel()]);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Identidade/));
  await user.type(screen.getByLabelText("Público-alvo"), "Jovens");
  await user.click(areaNav(/^Roteiros/));
  await user.click(areaNav(/^Identidade/));
  expect(screen.getByLabelText("Público-alvo")).toHaveValue("Jovens");
  expect(screen.getByRole("status")).toHaveTextContent("Alterações não salvas");
});

test("falha do banco aparece na tela", async () => {
  backend([], { list_channels: () => { throw { code: "database_too_new", message: "Atualize o aplicativo." }; } });
  render(<App />);
  expect(await screen.findByRole("alert")).toHaveTextContent("Atualize o aplicativo.");
});
