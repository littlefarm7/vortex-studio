// Cenas do filme: início em segundos, tecnologia e o que ela desenha.
const SCENES = [
  { from: 0, to: 6.5, tech: "Shader", text: "Shader: a luz de cada pixel é curvada pela gravidade, como na física." },
  { from: 6.5, to: 16, tech: "Three.js", text: "Three.js: a Terra racha, encolhe e vira uma bolinha ao lado de uma moeda." },
  { from: 16, to: 24.5, tech: "Three.js", text: "Three.js: a malha do espaço afunda, e raios de luz desviam ou somem." },
  { from: 24.5, to: 33, tech: "Canvas", text: "Canvas: um relógio é puxado e quase para; o outro dispara." },
  { from: 33, to: 43, tech: "Canvas", text: "Canvas: o astronauta se desfaz em milhares de grãos e se estica até o buraco." },
  { from: 43, to: 50.5, tech: "Three.js", text: "Three.js: 90 mil estrelas, em um voo até o centro da galáxia." },
  { from: 50.5, to: 59.5, tech: "Shader", text: "Shader: a mesma física, agora com a câmera indo embora." },
];
const film = document.getElementById("film");
const track = document.getElementById("track");
const play = document.getElementById("play");
const label = document.getElementById("scene");

const buttons = SCENES.map((scene, i) => {
  const button = document.createElement("button");
  button.type = "button";
  button.style.setProperty("--len", scene.to - scene.from);
  button.innerHTML = `<span>${scene.tech}</span>`;
  button.setAttribute("aria-label", `Cena ${i + 1}, ${scene.tech}`);
  button.addEventListener("click", () => {
    film.currentTime = scene.from + 0.05;
    void film.play();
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
const tick = () => {
  draw();
  if (!film.paused) requestAnimationFrame(tick);
};
draw();
film.addEventListener("seeked", draw);
film.addEventListener("play", () => {
  // Depois do primeiro clique, os controles do navegador cuidam de som, pausa e tela cheia.
  play.hidden = true;
  film.controls = true;
  tick();
});
play.addEventListener("click", () => {
  void film.play();
  film.focus();
});

// O menu acompanha a parte da página que está na tela.
const links = [...document.querySelectorAll(".top nav a")];
const parts = links.map((l) => document.querySelector(l.getAttribute("href")));
const follow = () => {
  const at = parts.findLastIndex((p) => p.getBoundingClientRect().top < innerHeight * 0.4);
  links.forEach((l, i) => (i === Math.max(0, at) ? l.setAttribute("aria-current", "true") : l.removeAttribute("aria-current")));
};
addEventListener("scroll", follow, { passive: true });
follow();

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
const system = /iPhone|iPad/.test(agent) ? null : /Android/.test(agent) ? "android" : /Windows/.test(agent) ? "windows" : /Mac/.test(agent) ? "macos" : /Linux/.test(agent) ? "linux" : null;
const mains = document.querySelectorAll("[data-main]");
const mine = document.querySelector(`[data-os="${system}"]`);
mine?.classList.add("yours-os");
if (system) document.querySelectorAll("[data-icon] use").forEach((u) => u.setAttribute("href", `#i-${system}`));

fetch("https://api.github.com/repos/littlefarm7/vortex-studio/releases/latest")
  .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
  .then((release) => {
    const version = release.tag_name.replace(/^v/, "");
    const day = new Date(release.published_at).toLocaleDateString("pt-BR");
    document.querySelector("[data-version]").textContent = `Versão ${version}, de ${day}. Gratuito.`;
    for (const link of document.querySelectorAll("[data-file]")) {
      const file = release.assets.find((a) => a.name.endsWith(link.dataset.file));
      if (!file) continue;
      link.href = file.browser_download_url;
      link.closest("li").querySelector("[data-size]").textContent = file.size < 1e6 ? `${Math.round(file.size / 1e3)} KB` : `${Math.round(file.size / 1e6)} MB`;
    }
    const link = mine?.querySelector("[data-file]");
    if (link?.href.includes("/download/")) mains.forEach((m) => (m.href = link.href));
  })
  .catch((status) => {
    // Sem nenhuma versão publicada, o GitHub responde 404. Outros erros mantêm os links.
    if (status !== 404) return;
    document.querySelector("[data-version]").textContent = "A primeira versão pública está em preparação. Os arquivos aparecem aqui quando ela sair.";
    for (const link of document.querySelectorAll("[data-file]")) link.textContent = "Ver no GitHub";
  });
