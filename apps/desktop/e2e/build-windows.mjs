// Compila o aplicativo para o teste no Windows, com uma porta de depuração.
// A versão distribuída não abre essa porta.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const { app } = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
const windows = app.windows.map((w) => ({ ...w, additionalBrowserArgs: "--remote-debugging-port=9333" }));
const file = join(mkdtempSync(join(tmpdir(), "vortex-conf-")), "e2e.json");
writeFileSync(file, JSON.stringify({ app: { windows } }));
execFileSync(process.execPath, [join(root, "node_modules/@tauri-apps/cli/tauri.js"), "build", "--debug", "--no-bundle", "--config", file], {
  cwd: root,
  stdio: "inherit",
});
