import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // O manual vem de docs/, fora desta pasta.
  server: { port: 1420, strictPort: true, fs: { allow: ["../.."] }, watch: { ignored: ["**/src-tauri/**"] } },
  test: { environment: "jsdom", setupFiles: "./src/test-setup.ts" },
});
