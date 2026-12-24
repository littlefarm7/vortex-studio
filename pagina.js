// Cenas do filme: início em segundos, tecnologia e o que ela desenha.
const SCENES = [
  {from: 0, to: 5, tech: "Three.js", text: "Three.js: um globo em 3D, com luz e câmera em movimento."},
  {from: 5, to: 11, tech: "D3", text: "D3: os dados viram desenho, com a proporção exata."},
  {from: 11, to: 18.1, tech: "Canvas", text: "Canvas e shader: 150 placas de gelo derretem sobre a água."},
  {from: 18.1, to: 24.1, tech: "Mapa", text: "Mapa do Vortex: a rota é traçada por coordenadas reais."},
  {from: 24.1, to: 31.2, tech: "anime.js", text: "anime.js: as barras crescem em sequência, na mesma escala."},
  {from: 31.2, to: 37.2, tech: "Canvas", text: "Canvas e D3: o polo visto de cima, com os cinco países em destaque."},
];
const film = document.getElementById("film");
const track = document.getElementById("track");
const play = document.getElementById("play");
const sound = document.getElementById("sound");
const label = document.getElementById("scene");
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

const buttons = SCENES.map((scene, i) => {
  const button = document.createElement("button");
  button.type = "button";
  button.style.setProperty("--len", scene.to - scene.from);
  button.innerHTML = `<span>${scene.tech}</span>`;
  button.setAttribute("aria-label", `Cena ${i + 1}, ${scene.tech}`);
  button.addEventListener("click", () => {
    film.currentTime = scene.from + 0.6;
    if (!calm) void film.play().catch(() => {});
    draw();
  });
  track.append(button);
  return button;
});

let shown = -1;
function draw() {
  const t = film.currentTime;
  const now = Math.max(0, SCENES.findLastIndex((s) => t >= s.from));
  SCENES.forEach((s, i) => buttons[i].style.setProperty("--at", Math.min(1, Math.max(0, (t - s.from) / (s.to - s.from)))));
  if (now === shown) return;
  shown = now;
  buttons.forEach((b, i) => (i === now ? b.setAttribute("aria-current", "true") : b.removeAttribute("aria-current")));
  label.textContent = SCENES[now].text;
}
(function tick() {
  if (!film.paused) draw();
  requestAnimationFrame(tick);
})();
draw();
film.addEventListener("seeked", draw);

const names = () => (play.textContent = film.paused ? "Reproduzir" : "Pausar");
film.addEventListener("play", names);
film.addEventListener("pause", names);
play.addEventListener("click", () => (film.paused ? film.play() : film.pause()));
sound.addEventListener("click", () => {
  film.muted = !film.muted;
  sound.textContent = film.muted ? "Ligar o som" : "Desligar o som";
  sound.setAttribute("aria-pressed", String(!film.muted));
  // Quem liga o som quer ouvir a história do começo.
  if (!film.muted) {
    film.currentTime = 0;
    void film.play();
  }
});
if (!calm) void film.play().catch(() => {});

// Etapas: clique ou setas do teclado.
const tabs = [...document.querySelectorAll('[role="tab"]')];
const choose = (tab) =>
  tabs.forEach((t) => {
    const on = t === tab;
    t.setAttribute("aria-selected", String(on));
    t.tabIndex = on ? 0 : -1;
    document.getElementById(t.getAttribute("aria-controls")).hidden = !on;
  });
tabs.forEach((tab, i) => {
  tab.addEventListener("click", () => choose(tab));
  tab.addEventListener("keydown", (e) => {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = tabs[(i + step + tabs.length) % tabs.length];
    choose(next);
    next.focus();
  });
});

// Downloads: os arquivos vêm da última versão publicada no GitHub.
const agent = navigator.userAgent;
const system = /Android|iPhone|iPad/.test(agent) ? null : /Windows/.test(agent) ? "windows" : /Mac/.test(agent) ? "macos" : /Linux/.test(agent) ? "linux" : null;
const main = document.querySelector("[data-main]");
const note = document.querySelector("[data-main-note]");
const mine = document.querySelector(`[data-os="${system}"]`);
mine?.classList.add("yours-os");

fetch("https://api.github.com/repos/littlefarm7/vortex-studio/releases/latest")
  .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
  .then((release) => {
    const version = release.tag_name.replace(/^v/, "");
    document.querySelector("[data-version]").textContent =
      `Versão ${version}, de ${new Date(release.published_at).toLocaleDateString("pt-BR")}. Gratuito.`;
    for (const link of document.querySelectorAll("[data-file]")) {
      const file = release.assets.find((a) => a.name.endsWith(link.dataset.file));
      if (!file) continue;
      link.href = file.browser_download_url;
      link.closest("li").querySelector("[data-size]").textContent = `${Math.round(file.size / 1e6)} MB`;
    }
    const link = mine?.querySelector("[data-file]");
    if (link?.href.includes("/download/")) {
      main.href = link.href;
      main.textContent = `Baixar para ${mine.querySelector("strong").textContent}`;
      note.textContent = `Versão ${version}, gratuita`;
    }
  })
  .catch((status) => {
    // Sem nenhuma versão publicada, o GitHub responde 404. Outros erros mantêm os links.
    if (status !== 404) return;
    document.querySelector("[data-version]").textContent = "A primeira versão pública está em preparação. Os arquivos aparecem aqui quando ela sair.";
    for (const link of document.querySelectorAll("[data-file]")) link.textContent = "Ver no GitHub";
  });
