import "@testing-library/jest-dom/vitest";
import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(() => {
  cleanup();
  clearMocks();
});

// O painel do assistente abre sozinho em janelas largas, como a padrão do app.
window.innerWidth = 1280;
