// Roda dentro de um iframe isolado: origem própria e nenhum acesso à rede.
// Recebe o código da cena, desenha o instante pedido e devolve só a imagem.
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const smooth = (x) => x * x * (3 - 2 * x);
const lerp = (a, b, t) => a + (b - a) * t;
/** De 0 a 1 enquanto t vai de `from` a `to`. */
const span = (t, from, to, ease = smooth) => ease(clamp((t - from) / (to - from || 1e-9)));

/** Sorteio repetível: as abas que dividem o vídeo precisam do mesmo resultado. */
function seeded(seed = 1) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let x = Math.imul(a ^ (a >>> 15), 1 | a);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

let draw;
let picture;

function shader(canvas, code, job) {
  const gl = canvas.getContext("webgl2", { preserveDrawingBuffer: true, premultipliedAlpha: false });
  if (!gl) throw new Error("O navegador não oferece WebGL 2.");
  const head = "#version 300 es\nprecision highp float;\nuniform vec3 iResolution;\nuniform float iTime;\nuniform float iDuration;\nout vec4 vortex_color;\n#line 1\n";
  const foot = "\nvoid main(){ vec4 c = vec4(0.0, 0.0, 0.0, 1.0); mainImage(c, gl_FragCoord.xy); vortex_color = c; }";
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, "#version 300 es\nin vec2 p;\nvoid main(){ gl_Position = vec4(p, 0.0, 1.0); }"],
    [gl.FRAGMENT_SHADER, head + code + foot],
  ]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, source);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? "shader inválido");
    gl.attachShader(program, s);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? "shader inválido");
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const p = gl.getAttribLocation(program, "p");
  gl.enableVertexAttribArray(p);
  gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
  gl.viewport(0, 0, canvas.width, canvas.height);
  gl.uniform3f(gl.getUniformLocation(program, "iResolution"), canvas.width, canvas.height, 1);
  gl.uniform1f(gl.getUniformLocation(program, "iDuration"), job.duration);
  const time = gl.getUniformLocation(program, "iTime");
  return (t) => {
    gl.uniform1f(time, t);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
}

async function prepare(job) {
  const { tech, code, width, height, ratio, duration, fps, colors, images } = job;
  for (const font of job.fonts) {
    const face = new FontFace(font.family, font.bytes, { weight: font.weight });
    document.fonts.add(await face.load());
  }
  for (const lib of job.libs) (0, eval)(lib);
  // Um Math.random esquecido no preparo também fica igual em todas as abas.
  Math.random = seeded(7);
  const canvas = Object.assign(document.createElement("canvas"), {
    width: Math.max(1, Math.round(width * ratio)), height: Math.max(1, Math.round(height * ratio)),
  });
  const api = { width, height, duration, fps, colors, images, clamp, lerp, smooth, span, random: seeded, d3: globalThis.d3, world: globalThis.world };
  if (tech === "shader") {
    draw = shader(canvas, code, job);
    picture = () => createImageBitmap(canvas);
    return;
  }
  if (tech === "canvas") {
    const ctx = canvas.getContext("2d");
    Object.assign(api, { canvas, ctx });
    draw = await run(api, code);
    const paint = draw;
    draw = async (t) => {
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = "source-over";
      ctx.filter = "none";
      ctx.shadowBlur = 0;
      ctx.clearRect(0, 0, width, height);
      ctx.save();
      await paint(t);
      ctx.restore();
    };
    picture = () => createImageBitmap(canvas);
  } else if (tech === "three") {
    const { THREE } = globalThis;
    const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, preserveDrawingBuffer: true });
    renderer.setPixelRatio(ratio);
    renderer.setSize(width, height, false);
    renderer.shadowMap.enabled = true;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    /** Texto sempre de frente para a câmera. size é a altura, na unidade da cena. */
    const label = (text, { size = 1, color = colors.text, font = "sans" } = {}) => {
      const c = document.createElement("canvas");
      const x = c.getContext("2d");
      const face = `${{ sans: 650, serifada: 600 }[font] ?? 400} 128px ${font}`;
      x.font = face;
      c.width = Math.ceil(x.measureText(text).width) + 32;
      c.height = 176;
      x.font = face;
      x.fillStyle = color;
      x.textBaseline = "middle";
      x.fillText(text, 16, 92);
      const map = new THREE.CanvasTexture(c);
      map.colorSpace = THREE.SRGBColorSpace;
      map.anisotropy = 4;
      const sprite = new THREE.Sprite(new THREE.SpriteMaterial({ map, transparent: true, depthWrite: false, toneMapped: false }));
      sprite.scale.set((size * c.width) / c.height, size, 1);
      return sprite;
    };
    Object.assign(api, { THREE, renderer, canvas, label });
    draw = await run(api, code);
    picture = () => createImageBitmap(canvas);
  } else {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    for (const [k, v] of Object.entries({ xmlns: ns, width, height, viewBox: `0 0 ${width} ${height}`, "font-family": "sans" })) svg.setAttribute(k, v);
    document.body.append(svg);
    Object.assign(api, { svg, anime: globalThis.anime });
    draw = await run(api, code);
    picture = () => new XMLSerializer().serializeToString(svg);
  }
}

async function run(api, code) {
  let made = new Function(...Object.keys(api), `"use strict";\n${code}`)(...Object.values(api));
  // Uma linha do tempo tem then(): esperar por ela seria esperar a animação acabar.
  if (typeof made?.seek !== "function") made = await made;
  // Uma linha do tempo do anime.js pode ser devolvida direto.
  if (typeof made?.seek === "function") {
    made.pause?.();
    return (t) => void made.seek(t * 1000);
  }
  if (typeof made !== "function") throw new Error("O código precisa terminar com return (t) => { ... }.");
  return (t) => {
    const done = made(t);
    if (typeof done?.seek !== "function") return done;
  };
}

/** Resumo do desenho, para comparar dois. */
async function sample() {
  const p = await picture();
  if (typeof p === "string") return p;
  const c = new OffscreenCanvas(48, 48);
  const x = c.getContext("2d", { willReadFrequently: true });
  x.drawImage(p, 0, 0, 48, 48);
  p.close();
  return x.getImageData(0, 0, 48, 48).data;
}

function differs(a, b) {
  if (typeof a === "string") return a !== b;
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += Math.abs(a[i] - b[i]);
  return sum / a.length > 0.6;
}

const explain = (e) => String(e?.message ?? e).slice(0, 400);

addEventListener("message", async ({ data, source }) => {
  if (source !== parent) return;
  const answer = (value, moved = []) => parent.postMessage({ id: data.id, ...value }, "*", moved);
  try {
    if (data.job) {
      await prepare(data.job);
      let unstable = false;
      if (data.job.check) {
        // O mesmo instante, visto antes e depois de outro, precisa sair igual.
        const [a, b] = [data.job.duration * 0.6, data.job.duration * 0.2];
        await draw(a);
        const first = await sample();
        await draw(b);
        await draw(a);
        unstable = differs(first, await sample());
      }
      return answer({ unstable });
    }
    await draw(data.t);
    const image = await picture();
    answer({ image }, typeof image === "string" ? [] : [image]);
  } catch (e) {
    answer({ error: explain(e) });
  }
});
parent.postMessage({ ready: true }, "*");
