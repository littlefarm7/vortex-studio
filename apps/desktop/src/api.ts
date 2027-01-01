// Única porta da interface para o backend. Os tipos espelham os do Rust.
import { Channel as IpcChannel, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { choose, isPhone } from "./phone";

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

export type ProviderKind = "local" | "chatgpt" | "claude-code" | "opencode-go" | "ollama" | "llama.cpp" | "anthropic";

export interface LocalModel {
  id: string;
  name: string;
  full_name: string;
  about: string;
  /** Em bytes, como os outros tamanhos. */
  size: number;
  memory: number;
  fit: "no" | "slow" | "good" | "fast";
  installed: boolean;
  missing_disk: number;
  speed: number | null;
}

export interface LocalAiStatus {
  machine: { memory: number; disk_free: number; gpu: { name: string; memory: number; shared: boolean } | null };
  supported: boolean;
  recommended: string | null;
  models: LocalModel[];
}

export interface Provider {
  kind: ProviderKind;
  name: string;
  needs_key: boolean;
  uses_program: boolean;
  base_url: string;
  has_key: boolean;
  signed_in: boolean;
  chatgpt?: { labels: string[]; active: number | null } | null;
  vault_error: string | null;
}

export interface AgentModel {
  provider: ProviderKind;
  model: string;
}

export interface Conversation {
  id: string;
  title: string;
  created_at: number;
  updated_at: number;
}

export interface ToolCall {
  id: string;
  name: string;
  input: Record<string, unknown>;
}

export type ChatMessage =
  | { role: "user"; text: string }
  | { role: "assistant"; text: string; tool_calls?: ToolCall[] }
  | { role: "tool_results"; results: { call_id: string; content: string; is_error: boolean }[] };

export interface Memory {
  id: number;
  content: string;
  created_at: number;
}

export interface Skill {
  id: string;
  channel_id: string | null;
  slug: string;
  name: string;
  description: string;
  active_version: number | null;
  enabled: boolean;
  created_at: number;
}

export type VersionStatus = "pending" | "valid" | "invalid";

export interface SkillCheck {
  level: "ok" | "warning" | "pending" | "error";
  message: string;
}

export interface SkillDetail {
  skill: Skill;
  versions: {
    number: number;
    author: "user" | "agent" | "app";
    notes: string;
    status: VersionStatus;
    report: SkillCheck[];
    created_at: number;
  }[];
  events: { message: string; created_at: number }[];
}

export interface SkillDraft {
  name: string;
  description: string;
  instructions: string;
  quality: string[];
  dependencies: { programs: string[]; python: string[]; npm: string[] };
}

export interface SkillVersionView {
  manifest: Omit<SkillDraft, "instructions"> & { id: string; version: number; test?: string };
  instructions: string;
  files: { path: string; size: number }[];
  intact: boolean;
}

export interface SavedSkill {
  skill_id: string;
  version: number;
  status: VersionStatus;
  report: SkillCheck[];
}

export type SearchKind = "news" | "encyclopedia" | "web";

export interface Source {
  id: number;
  url: string;
  title: string;
  publisher: string;
  date: string;
  kind: "result" | "page";
  accessed_at: number;
}

export type TopicStatus = "idea" | "approved" | "discarded";

export interface TopicInput {
  title: string;
  angle: string;
  summary: string;
  status: TopicStatus;
  priority: number;
  sources: number[];
}

export interface Topic extends TopicInput {
  id: number;
  created_at: number;
  updated_at: number;
}

export type Section = "hook" | "intro" | "development" | "climax" | "ending";

export interface Claim {
  text: string;
  status: "confirmed" | "uncertain";
  sources: number[];
}

export interface Scene {
  number: number;
  section: Section;
  narration: string;
  on_screen_text: string;
  visual: string;
  direction: string;
  duration_seconds: number;
  sound_effects: string[];
  music: string;
  assets: string[];
  claims: Claim[];
}

export interface ScriptDoc {
  title: string;
  format: Format;
  target_seconds: number;
  summary: string;
  scenes: Scene[];
}

export interface Script {
  id: number;
  topic_id: number | null;
  project_id: string | null;
  title: string;
  dir_name: string;
  version: number;
  created_at: number;
  updated_at: number;
}

export interface ScriptIssue {
  severity: "error" | "warning";
  scene: number | null;
  message: string;
}

export interface ScriptView {
  script: Script;
  version: number;
  doc: ScriptDoc;
  issues: ScriptIssue[];
  versions: { number: number; author: "user" | "agent"; notes: string; created_at: number }[];
}

export interface StoryboardPanel {
  number: number;
  scene_number: number;
  script_id: number;
  script_version: number;
  section: Section;
  section_label: string;
  start_seconds: number;
  end_seconds: number;
  duration_seconds: number;
  shot: string;
  camera: string;
  transition: string;
  art: string;
  visual: string;
  direction: string;
  narration: string;
  on_screen_text: string;
  sound_effects: string[];
  music: string;
  assets: string[];
  sketch_svg: string;
  image_prompt: string;
}
export interface StoryboardView {
  script: Script;
  version: number;
  doc: ScriptDoc;
  board: { title: string; total_seconds: number; storyboard: { panel_count: number; panels: StoryboardPanel[] } };
  html: string;
}

export interface Shot {
  start: number;
  end: number;
  frame: number | null;
}

export interface Measurements {
  duration: number;
  width: number;
  height: number;
  fps: number;
  shots: Shot[];
  palette: { hex: string; share: number }[];
  brightness: number;
  contrast: number;
  saturation: number;
  motion: number;
  loudness: number | null;
  loudness_range: number | null;
  loudness_curve: number[];
  silence_share: number;
}

export interface VideoRef {
  id: number;
  title: string;
  author: string;
  url: string;
  dir_name: string;
  file: string | null;
  measurements: Measurements | null;
  transcript: { segments: { start: number; end: number; text: string }[] } | null;
  frames_viewed: boolean;
  created_at: number;
}

export interface Technique {
  name: string;
  when: string;
  how: string;
  tools: string[];
}

export interface StyleElement {
  name: string;
  place: string;
  look: string;
  motion: string;
}

export interface ShotNote {
  time: string;
  description: string;
  base: string;
  confidence: string;
  evidence: string;
  overlay: string;
  material: string;
  remake: string;
}

export interface Interpretation {
  summary: string;
  signature: string[];
  feasibility: string;
  elements: StyleElement[];
  visual: Record<string, string>;
  rhythm: string;
  narrative: Record<string, string>;
  sound: Record<string, string>;
  techniques: Technique[];
  shots: ShotNote[];
  materials: string[];
  do_not_copy: string[];
  unknowns: string[];
}

export interface BlueprintDoc {
  title: string;
  measured: {
    references: { id: number; title: string; url: string; duration: number; width: number; height: number }[];
    shot_median_seconds: number;
    shot_shortest_seconds: number;
    shot_longest_seconds: number;
    cuts_per_minute: number;
    palette: { hex: string; share: number }[];
    brightness: number;
    contrast: number;
    saturation: number;
    motion: number;
    loudness: number | null;
    loudness_range: number | null;
    silence_share: number | null;
    words_per_minute: number | null;
    still_share: number | null;
    longest_still: number | null;
    first_change: number | null;
  };
  interpretation: Interpretation;
}

export interface Blueprint {
  id: number;
  title: string;
  dir_name: string;
  is_mold: boolean;
  skill_id: string | null;
  version: number;
  created_at: number;
  updated_at: number;
}

export interface BlueprintView {
  blueprint: Blueprint;
  version: number;
  doc: BlueprintDoc;
  versions: { number: number; author: "user" | "agent"; notes: string; created_at: number }[];
}

export interface Asset {
  path: string;
  kind: "image" | "audio" | "video" | "font";
  size: number;
}

export type Layer = { type: string; [field: string]: unknown };

export interface SoundEffect {
  file: string;
  at: number;
  volume: number;
}

export interface PlanScene {
  number: number;
  duration_seconds: number;
  narration: string;
  narration_file: string | null;
  narration_take: number;
  transition: "cut" | "fade" | "wipe" | "slide";
  layers: Layer[];
  sound_effects: SoundEffect[];
}

export interface PlanDoc {
  schema: string;
  title: string;
  format: Format;
  script_version: number;
  style: { background: string; text: string; accent: string };
  captions: boolean;
  /** Palavras por minuto. Ausente: o ritmo natural da voz. */
  pace?: number | null;
  music: { file: string; volume: number } | null;
  scenes: PlanScene[];
}

export interface Finding {
  level: "ok" | "warning" | "error";
  scene: number | null;
  message: string;
}

export interface Render {
  id: number;
  plan_version: number;
  format: Format;
  height: number;
  file: string;
  seconds: number;
  report: { approved: boolean; findings: Finding[] };
  created_at: number;
}

export interface ProductionView {
  version: number;
  current: number;
  plan: PlanDoc;
  findings: Finding[];
  versions: { number: number; author: "user" | "agent" | "app"; notes: string; created_at: number }[];
  script_version: number | null;
  renders: Render[];
}

export interface PackageDoc {
  schema: string;
  title: string;
  alternatives: string[];
  description: string;
  tags: string[];
  chapters: { seconds: number; label: string }[];
  thumbnail: { layers: Layer[] };
}

export type EngineStatus = "ready" | "not_installed" | "missing_node";

export interface Voice {
  engine: "voicebox" | "qwen" | "kokoro" | "voicestudio" | "system" | "piper" | "none";
  model: string;
}

export type NarratorComponent = "voicebox" | "kokoro" | "qwen" | "piper" | "listener" | "designer";

export interface NarratorVoice {
  id: string;
  name: string;
  engine: "voicebox" | "piper" | "kokoro" | "qwen";
  custom: boolean;
}

export interface SetupStatus {
  ffmpeg: boolean;
  node: boolean;
  yt_dlp: boolean;
  engine: boolean;
  voice: boolean;
  voicebox: boolean;
  piper: boolean;
  listener: boolean;
  model: boolean;
}

export type Program = "ffmpeg" | "node" | "yt-dlp";

export interface NarratorStatus {
  piper: boolean;
  listener: boolean;
  voicebox: boolean;
  kokoro: boolean;
  qwen: boolean;
  designer: boolean;
  voices: NarratorVoice[];
}

export interface PhoneStatus {
  enabled: boolean;
  addresses: string[];
  devices: { id: string; name: string; created_at: number }[];
}

export interface Pairing {
  qr: string;
  link: string;
  seconds: number;
}

export interface RunState {
  /** Resposta em andamento, ou a que terminou há poucos segundos. */
  active: { id: string; permission: string | null; conversation_id: string | null; text: string; before: number } | null;
  queued: number;
}

export interface GeneratorStatus {
  source: "off" | "muse-code" | "muse-api";
  limit: number;
  has_key: boolean;
  installed: boolean;
}

export interface VoiceStudioStatus {
  state: "running" | "starting" | "stopped" | "absent";
  version: string | null;
  voices: { id: string; name: string; engine_name: string; non_commercial: boolean }[];
}

export interface Step {
  step: string;
  percent: number | null;
}

interface Drawn {
  images: [number, string][];
  findings: Finding[];
}

export type ModelRole = "agent" | "vision";

export type AgentEvent =
  | { type: "started"; conversation_id: string }
  | { type: "text"; delta: string }
  | { type: "tool_started"; id: string; name: string; summary: string }
  | { type: "permission_needed"; id: string; title: string; detail: string }
  | { type: "tool_finished"; id: string; ok: boolean; output: string }
  | { type: "notice"; text: string };

function steps(onStep: (s: Step) => void) {
  const channel = new IpcChannel<Step>();
  channel.onmessage = onStep;
  return channel;
}

export interface DeleteOptions {
  final_file: boolean;
  source: boolean;
  editable: boolean;
  scenes: boolean;
  narration: boolean;
  soundtrack: boolean;
  sfx: boolean;
  assets: boolean;
  thumbnail: boolean;
  script: boolean;
  description: boolean;
  metadata: boolean;
  cache: boolean;
  history: boolean;
}
export const allDeleteOptions = (): DeleteOptions => ({
  final_file: true, source: true, editable: true, scenes: true, narration: true,
  soundtrack: true, sfx: true, assets: true, thumbnail: true, script: true,
  description: true, metadata: true, cache: true, history: true,
});
export interface ChannelSummary {
  videos: number; projects: number; molds: number; channel_skills: number;
  references: number; dna: boolean; memories: number; exclusive_assets: number;
  scripts: number; thumbnails: number; renders: number; history: number;
  checkpoints: number; bytes: number;
}
export type ChannelDeleteMode = "keep_only" | "full" | "archive" | "trash";
export interface TrashItem {
  id: number; kind: string; entity_id: string; channel_id: string | null;
  label: string; origin: string; size: number; deleted_at: number;
  expires_at: number | null; restorable: boolean;
}
export interface ManagedResource {
  id: string; kind: string; channel_id: string; project_id: string | null;
  title: string; content: unknown; file: string | null; version: number;
  created_at: number; updated_at: number; archived_at: number | null;
}
export interface ResourceInput {
  kind: string; channel_id: string; project_id: string | null;
  title: string; content: unknown; file: string | null; notes?: string;
}
export interface StorageItem {
  label: string; path: string; category: string; bytes: number;
  orphan: boolean; duplicate: string | null;
}
export interface StorageBreakdown {
  total: number; items: StorageItem[]; trash: number; managed_root: string;
}
export interface SkillCatalogItem {
  id: string; slug: string; name: string; description: string;
  version: number | null; category: string; origin: string;
  dependencies: string[]; tools: string[]; channels: string[];
  channel_id: string | null; enabled: boolean; updated_at: number;
  protected: boolean; history: number; tests: unknown;
}

export const api = {
  channelSummary: (channelId: string) => invoke<ChannelSummary>("manage_channel_summary", { channelId }),
  deleteChannel: (channelId: string, mode: ChannelDeleteMode) =>
    invoke<number | null>("manage_delete_channel", { channelId, mode }),
  duplicateChannel: (channelId: string, parent: string | null) =>
    invoke<Channel>("manage_duplicate_channel", { channelId, parent }),
  deleteProjects: (ids: string[], options: DeleteOptions) =>
    invoke<number[]>("manage_delete_projects", { ids, options }),
  updateProject: (channelId: string, id: string, title: string, format: Format) =>
    invoke<void>("manage_update_project", { channelId, id, title, format }),
  duplicateProject: (channelId: string, id: string) =>
    invoke<Project>("manage_duplicate_project", { channelId, id }),
  deleteBlueprint: (channelId: string, id: number) =>
    invoke<number>("manage_delete_blueprint", { channelId, id }),
  blueprintDependencies: (channelId: string, id: number) =>
    invoke<string[]>("manage_blueprint_dependencies", { channelId, id }),
  duplicateBlueprint: (channelId: string, id: number, title: string | null) =>
    invoke<Blueprint>("manage_duplicate_blueprint", { channelId, id, title }),
  updateBlueprint: (channelId: string, id: number, title: string) =>
    invoke<void>("manage_update_blueprint", { channelId, id, title }),
  archiveBlueprint: (channelId: string, id: number, archived: boolean) =>
    invoke<void>("manage_archive_blueprint", { channelId, id, archived }),
  transferBlueprint: (fromChannel: string, id: number, toChannel: string) =>
    invoke<void>("manage_transfer_blueprint", { fromChannel, id, toChannel }),
  restoreBlueprintVersion: (channelId: string, id: number, version: number) =>
    invoke<void>("manage_restore_blueprint_version", { channelId, id, version }),
  exportBlueprint: (channelId: string, id: number, destination: string) =>
    invoke<string>("manage_export_blueprint", { channelId, id, destination }),
  importBlueprint: (channelId: string, path: string) =>
    invoke<Blueprint>("manage_import_blueprint", { channelId, path }),
  listResources: (channelId: string, kind: string | null) =>
    invoke<ManagedResource[]>("manage_list_resources", { channelId, kind }),
  saveResource: (id: string | null, input: ResourceInput) =>
    invoke<ManagedResource>("manage_save_resource", { id, input }),
  duplicateResource: (channelId: string, id: string) =>
    invoke<ManagedResource>("manage_duplicate_resource", { channelId, id }),
  archiveResource: (channelId: string, id: string, archived: boolean) =>
    invoke<void>("manage_archive_resource", { channelId, id, archived }),
  deleteResource: (channelId: string, id: string) =>
    invoke<number>("manage_delete_resource", { channelId, id }),
  deleteReference: (channelId: string, id: number) =>
    invoke<number>("manage_delete_reference", { channelId, id }),
  deleteScript: (channelId: string, id: number) =>
    invoke<number>("manage_delete_script", { channelId, id }),
  deleteMemory: (channelId: string, id: number) =>
    invoke<number>("manage_delete_memory", { channelId, id }),
  deleteRender: (channelId: string, id: number, projectId: string) =>
    invoke<number>("manage_delete_render", { channelId, id, projectId }),
  deleteFile: (channelId: string, relative: string, kind: string) =>
    invoke<number>("manage_delete_file", { channelId, relative, kind }),
  listTrash: () => invoke<TrashItem[]>("manage_list_trash"),
  restoreTrash: (id: number) => invoke<{ item: TrashItem; message: string }>("manage_restore_trash", { id }),
  purgeTrash: (id: number) => invoke<void>("manage_purge_trash", { id }),
  emptyTrash: () => invoke<number>("manage_empty_trash"),
  getRetention: () => invoke<{ days: number }>("manage_get_retention"),
  setRetention: (days: number) => invoke<{ days: number }>("manage_set_retention", { days }),
  purgeExpired: () => invoke<number>("manage_purge_expired"),
  managementHistory: () => invoke<Record<string, unknown>[]>("manage_history"),
  storage: () => invoke<StorageBreakdown>("manage_storage"),
  managedFiles: (channelId: string) => invoke<StorageItem[]>("manage_managed_files", { channelId }),
  cleanup: (category: string) => invoke<[number, number]>("manage_cleanup", { category }),
  projectSummary: (channelId: string, id: string) => invoke<Record<string, unknown>>("manage_project_summary", { channelId, id }),
  skillCatalog: () => invoke<SkillCatalogItem[]>("manage_skill_catalog"),
  deleteSkill: (id: string) => invoke<number>("manage_delete_skill", { id }),
  resetBuiltinSkill: (slug: string) => invoke<void>("manage_reset_builtin_skill", { slug }),
  exportSkill: (id: string, destination: string) => invoke<string>("manage_export_skill", { id, destination }),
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
  listProviders: () => invoke<Provider[]>("list_providers"),
  localAiStatus: () => invoke<LocalAiStatus>("local_ai_status"),
  installLocalAi: (id: string, onStep: (s: Step) => void) => invoke<void>("install_local_ai", { id, onStep: steps(onStep) }),
  useLocalAi: (id: string) => invoke<void>("use_local_ai", { id }),
  removeLocalAi: (id: string) => invoke<void>("remove_local_ai", { id }),
  saveProviderUrl: (kind: ProviderKind, url: string) => invoke<void>("save_provider_url", { kind, url }),
  saveProviderKey: (kind: ProviderKind, key: string) => invoke<void>("save_provider_key", { kind, key }),
  removeProviderKey: (kind: ProviderKind) => invoke<void>("remove_provider_key", { kind }),
  listModels: (kind: ProviderKind) => invoke<string[]>("list_models", { kind }),
  getModel: (role: ModelRole) => invoke<AgentModel | null>("get_model", { role }),
  setModel: (role: ModelRole, choice: AgentModel | null) => invoke<void>("set_model", { role, choice }),
  listSkills: (channelId: string | null) => invoke<Skill[]>("list_skills", { channelId }),
  getSkill: (id: string) => invoke<SkillDetail>("get_skill", { id }),
  viewSkillVersion: (id: string, version: number) => invoke<SkillVersionView>("view_skill_version", { id, version }),
  readSkillFile: (id: string, version: number, path: string) =>
    invoke<string>("read_skill_file", { id, version, path }),
  createSkill: (channelId: string | null, draft: SkillDraft) =>
    invoke<SavedSkill>("create_skill", { channelId, draft }),
  updateSkill: (id: string, baseVersion: number, draft: SkillDraft, notes: string) =>
    invoke<SavedSkill>("update_skill", { id, baseVersion, draft, notes }),
  importSkill: (channelId: string | null, id: string | null, dir: string) =>
    invoke<SavedSkill>("import_skill", { channelId, id, dir }),
  validateSkill: (id: string, version: number, runTest: boolean) =>
    invoke<SavedSkill>("validate_skill", { id, version, runTest }),
  restoreSkill: (id: string, version: number) => invoke<void>("restore_skill", { id, version }),
  setSkillEnabled: (id: string, enabled: boolean) => invoke<void>("set_skill_enabled", { id, enabled }),
  copySkill: (id: string, channelId: string | null) => invoke<SavedSkill>("copy_skill", { id, channelId }),
  openSkillFolder: (id: string) => invoke<void>("open_skill_folder", { id }),
  webSearch: (channelId: string, text: string, kind: SearchKind, language: string, days: number) =>
    invoke<(Source & { snippet: string })[]>("web_search", { channelId, text, kind, language, days }),
  readPage: (channelId: string, url: string) => invoke<Source>("read_page", { channelId, url }),
  listSources: (channelId: string) => invoke<Source[]>("list_sources", { channelId }),
  sourceContent: (channelId: string, id: number) => invoke<string>("source_content", { channelId, id }),
  listTopics: (channelId: string) => invoke<Topic[]>("list_topics", { channelId }),
  saveTopic: (channelId: string, id: number | null, input: TopicInput) =>
    invoke<Topic>("save_topic", { channelId, id, input }),
  listScripts: (channelId: string) => invoke<Script[]>("list_scripts", { channelId }),
  getScript: (channelId: string, id: number, version: number | null) =>
    invoke<ScriptView>("get_script", { channelId, id, version }),
  getStoryboard: (channelId: string, id: number, version: number | null) =>
    invoke<StoryboardView>("get_storyboard", { channelId, id, version }),
  openScriptStoryboard: (channelId: string, id: number) =>
    invoke<void>("open_script_storyboard", { channelId, id }),
  saveScript: (channelId: string, input: { id: number | null; topic_id: number | null; doc: ScriptDoc; notes: string }) =>
    invoke<{ script: Script; issues: ScriptIssue[] }>("save_script", { channelId, input }),
  createScriptVideo: (channelId: string, id: number) => invoke<Project>("create_script_video", { channelId, id }),
  getSearchKey: () => invoke<boolean>("get_search_key"),
  saveSearchKey: (key: string) => invoke<void>("save_search_key", { key }),
  removeSearchKey: () => invoke<void>("remove_search_key"),
  listReferences: (channelId: string) => invoke<VideoRef[]>("list_references", { channelId }),
  addReferenceLink: (channelId: string, url: string) => invoke<VideoRef>("add_reference_link", { channelId, url }),
  addReferenceFile: (channelId: string, path: string) => invoke<VideoRef>("add_reference_file", { channelId, path }),
  attachReferenceFile: (channelId: string, id: number, path: string) =>
    invoke<VideoRef>("attach_reference_file", { channelId, id, path }),
  downloadReference: (channelId: string, id: number, rights: boolean) =>
    invoke<VideoRef>("download_reference", { channelId, id, rights }),
  analyzeReference: (channelId: string, id: number, onStep: (step: string) => void) => {
    const channel = new IpcChannel<string>();
    channel.onmessage = onStep;
    return invoke<void>("analyze_reference", { channelId, id, onStep: channel });
  },
  cancelReferenceJob: (id: number) => invoke<void>("cancel_reference_job", { id }),
  transcribeReference: (channelId: string, id: number) => invoke<void>("transcribe_reference", { channelId, id }),
  importReferenceTranscript: (channelId: string, id: number, path: string) =>
    invoke<void>("import_reference_transcript", { channelId, id, path }),
  referenceFrame: (channelId: string, id: number, number: number) =>
    invoke<string>("reference_frame", { channelId, id, number }),
  listBlueprints: (channelId: string) => invoke<Blueprint[]>("list_blueprints", { channelId }),
  getBlueprint: (channelId: string, id: number, version: number | null) =>
    invoke<BlueprintView>("get_blueprint", { channelId, id, version }),
  saveBlueprint: (
    channelId: string,
    input: { id: number | null; title: string; references: number[]; interpretation: Interpretation; notes: string },
  ) => invoke<Blueprint>("save_blueprint", { channelId, input }),
  setChannelMold: (channelId: string, id: number) => invoke<void>("set_channel_mold", { channelId, id }),
  createBlueprintSkill: (channelId: string, id: number) =>
    invoke<SavedSkill>("create_blueprint_skill", { channelId, id }),
  mediaBase: () => invoke<string | null>("media_base"),
  engineStatus: () => invoke<EngineStatus>("engine_status"),
  installEngine: (license: boolean, onStep: (s: Step) => void) => {
    const channel = new IpcChannel<Step>();
    channel.onmessage = onStep;
    return invoke<void>("install_engine", { license, onStep: channel });
  },
  getVoice: (channelId: string | null) => invoke<Voice | null>("get_voice", { channelId }),
  setVoice: (channelId: string | null, voice: Voice | null) => invoke<void>("set_voice", { channelId, voice }),
  speakSample: (voice: Voice, onStep: (s: Step) => void) =>
    invoke<string>("speak_sample", { voice, onStep: steps(onStep) }),
  speakScene: (channelId: string, projectId: string, plan: PlanDoc | null, scene: number, onStep: (s: Step) => void) =>
    invoke<string>("speak_scene", { channelId, projectId, plan, scene, onStep: steps(onStep) }),
  opencodeSignIn: (onRequest: (r: { url: string; code: string }) => void) => {
    const channel = new IpcChannel<{ url: string; code: string }>();
    channel.onmessage = onRequest;
    return invoke<boolean>("opencode_sign_in", { onRequest: channel });
  },
  getAutonomy: () => invoke<boolean>("get_autonomy"),
  setAutonomy: (on: boolean) => invoke<void>("set_autonomy", { on }),
  claudeSignIn: () => invoke<void>("claude_sign_in"),
  chatgptSignIn: (index: number | null) => invoke<void>("chatgpt_sign_in", { index }),
  chatgptSignOut: () => invoke<boolean>("chatgpt_sign_out"),
  chatgptModels: () => invoke<[string, string][]>("chatgpt_models"),
  chatgptUsage: () => invoke<void>("chatgpt_usage"),
  opencodeSignOut: () => invoke<void>("opencode_sign_out"),
  getGenerator: () => invoke<GeneratorStatus>("get_generator"),
  setGenerator: (source: GeneratorStatus["source"], limit: number) => invoke<void>("set_generator", { choice: { source, limit } }),
  saveGeneratorKey: (key: string | null) => invoke<void>("save_generator_key", { key }),
  testGenerator: () => invoke<void>("test_generator"),
  voicestudioStatus: () => invoke<VoiceStudioStatus>("voicestudio_status"),
  openVoicestudio: (onStep: (s: Step) => void) => invoke<void>("open_voicestudio", { onStep: steps(onStep) }),
  narratorStatus: () => invoke<NarratorStatus>("narrator_status"),
  setupStatus: () => invoke<SetupStatus>("setup_status"),
  installProgram: (program: Program, onStep: (s: Step) => void) => invoke<void>("install_program", { program, onStep: steps(onStep) }),
  installNarrator: (component: NarratorComponent, onStep: (s: Step) => void) =>
    invoke<void>("install_narrator", { component, onStep: steps(onStep) }),
  uninstallNarrator: (component: NarratorComponent) => invoke<void>("uninstall_narrator", { component }),
  createVoice: (name: string, description: string, onStep: (s: Step) => void) =>
    invoke<NarratorVoice>("create_voice", { name, description, onStep: steps(onStep) }),
  deleteVoice: (id: string) => invoke<void>("delete_voice", { id }),
  listAssets: (channelId: string) => invoke<Asset[]>("list_assets", { channelId }),
  importAssets: (channelId: string, paths: string[]) => invoke<string[]>("import_assets", { channelId, paths }),
  getProduction: (channelId: string, projectId: string, version: number | null) =>
    invoke<ProductionView>("get_production", { channelId, projectId, version }),
  saveProduction: (channelId: string, projectId: string, plan: PlanDoc, notes: string) =>
    invoke<number>("save_production", { channelId, projectId, plan, notes }),
  refreshProduction: (channelId: string, projectId: string) =>
    invoke<number>("refresh_production", { channelId, projectId }),
  previewScenes: (channelId: string, projectId: string, plan: PlanDoc | null, scenes: number[], format: Format | null) =>
    invoke<Drawn>("preview_scenes", { channelId, projectId, plan, scenes, format }),
  renderVideo: (channelId: string, projectId: string, format: Format, lines: number, onStep: (s: Step) => void) => {
    const channel = new IpcChannel<Step>();
    channel.onmessage = onStep;
    return invoke<Render>("render_video", { channelId, projectId, format, lines, onStep: channel });
  },
  cancelProduction: (id: string) => invoke<void>("cancel_production", { id }),
  getPackage: (channelId: string, projectId: string) =>
    invoke<{ version: number | null; doc: PackageDoc }>("get_package", { channelId, projectId }),
  savePackage: (channelId: string, projectId: string, doc: PackageDoc) =>
    invoke<number>("save_package", { channelId, projectId, doc }),
  drawThumbnail: (channelId: string, projectId: string, doc: PackageDoc, keep: boolean) =>
    invoke<Drawn>("draw_thumbnail", { channelId, projectId, doc, keep }),
  exportVideo: (channelId: string, projectId: string) => invoke<string[]>("export_video", { channelId, projectId }),
  listConversations: (channelId: string) => invoke<Conversation[]>("list_conversations", { channelId }),
  listMessages: (channelId: string, conversationId: string) =>
    invoke<{ id: number; content: ChatMessage; created_at: number }[]>("list_messages", { channelId, conversationId }),
  listMemories: (channelId: string) => invoke<Memory[]>("list_memories", { channelId }),
  /** Resolve quando a resposta termina; `false` se foi cancelada. */
  sendMessage: (channelId: string, conversationId: string | null, text: string, generated: boolean | null, onEvent: (e: AgentEvent) => void) => {
    const channel = new IpcChannel<AgentEvent>();
    channel.onmessage = onEvent;
    return invoke<boolean>("send_message", { channelId, conversationId, text, generated, onEvent: channel });
  },
  runState: (channelId: string) => invoke<RunState>("run_state", { channelId }),
  /** Acompanha uma resposta pedida em outra tela, desde o começo. */
  watchRun: (channelId: string, id: string, onEvent: (e: AgentEvent) => void) => {
    const channel = new IpcChannel<AgentEvent>();
    channel.onmessage = onEvent;
    return invoke<boolean>("watch_run", { channelId, id, onEvent: channel });
  },
  queueMessages: (channelId: string, requests: { text: string; generated: boolean | null }[]) =>
    invoke<void>("queue_messages", { channelId, requests }),
  clearQueue: (channelId: string) => invoke<void>("clear_queue", { channelId }),
  phoneStatus: () => invoke<PhoneStatus>("celular_status"),
  phoneEnable: (on: boolean) => invoke<PhoneStatus>("celular_enable", { on }),
  phonePair: () => invoke<Pairing>("celular_pair"),
  phoneRemove: (id: string) => invoke<PhoneStatus>("celular_remove", { id }),
  cancelMessage: (channelId: string) => invoke<void>("cancel_message", { channelId }),
  answerPermission: (id: string, allow: boolean) => invoke<void>("answer_permission", { id, allow }),
};

export async function pickFolder(title: string, defaultPath?: string): Promise<string | null> {
  if (isPhone) return (await choose({ title, extensions: [], multiple: false, start: defaultPath ?? "" }))[0] ?? null;
  return open({ directory: true, title, defaultPath });
}

export async function pickFile(title: string, name: string, extensions: string[]): Promise<string | null> {
  if (isPhone) return (await choose({ title, extensions, multiple: false, start: "" }))[0] ?? null;
  return open({ title, multiple: false, filters: [{ name, extensions }] });
}

export async function pickFiles(title: string, name: string, extensions: string[]): Promise<string[]> {
  if (isPhone) return choose({ title, extensions, multiple: true, start: "" });
  return (await open({ title, multiple: true, filters: [{ name, extensions }] })) ?? [];
}

let base: Promise<string | null> | undefined;

/** Endereço de um material ou vídeo no servidor local do aplicativo. */
export async function mediaUrl(kind: "asset" | "render" | "poster" | "thumbnail", channelId: string, item: string) {
  const root = await (base ??= api.mediaBase());
  return root && `${root}/${kind}/${channelId}/${item.split("/").map(encodeURIComponent).join("/")}`;
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String(e.message);
  return String(e);
}
