// Única porta da interface para o backend. Os tipos espelham os do Rust.
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

export interface ChannelIdentity {
  name: string;
  description: string;
  niche: string;
  audience: string;
  platforms: string[];
  guidelines: string;
  visual_style: string;
  language: string;
}

export type FolderStatus = "available" | "missing" | "not_writable" | "mismatch";

export interface Channel extends ChannelIdentity {
  id: string;
  dir_path: string;
  folder_status: FolderStatus;
  created_at: number;
  updated_at: number;
  archived_at: number | null;
}

export type Format = "16:9" | "9:16";

export interface Project {
  id: string;
  channel_id: string;
  number: number;
  title: string;
  format: Format;
  dir_name: string;
  created_at: number;
}

export interface HistoryEvent {
  id: number;
  project_id: string | null;
  kind: string;
  message: string;
  created_at: number;
}

export interface Settings {
  storage_root: string;
  database: string;
  logs: string | null;
  version: string;
}

export interface ToolStatus {
  id: string;
  version: string | null;
}

export const api = {
  listChannels: () => invoke<Channel[]>("list_channels"),
  createChannel: (identity: ChannelIdentity, parent: string | null) =>
    invoke<Channel>("create_channel", { identity, parent }),
  updateChannel: (id: string, identity: ChannelIdentity) =>
    invoke<Channel>("update_channel", { id, identity }),
  setChannelArchived: (id: string, archived: boolean) =>
    invoke<Channel>("set_channel_archived", { id, archived }),
  relocateChannel: (id: string, dir: string) => invoke<Channel>("relocate_channel", { id, dir }),
  openChannelFolder: (id: string) => invoke<void>("open_channel_folder", { id }),
  listProjects: () => invoke<Project[]>("list_projects"),
  createProject: (channelId: string, title: string, format: Format) =>
    invoke<Project>("create_project", { channelId, title, format }),
  openProjectFolder: (id: string) => invoke<void>("open_project_folder", { id }),
  listEvents: (channelId: string) => invoke<HistoryEvent[]>("list_events", { channelId }),
  getSettings: () => invoke<Settings>("get_settings"),
  setStorageRoot: (root: string) => invoke<Settings>("set_storage_root", { root }),
  detectTools: () => invoke<ToolStatus[]>("detect_tools"),
};

export const pickFolder = (title: string, defaultPath?: string) =>
  open({ directory: true, title, defaultPath });

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String(e.message);
  return String(e);
}
