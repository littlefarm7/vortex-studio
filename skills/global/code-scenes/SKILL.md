# Cenas em código

Uma camada code desenha o que as camadas prontas não fazem. Ela se combina com as outras: use a camada text para títulos e deixe o código com a imagem.

{"type":"code","tech":"three","code":"...","x":0,"y":0,"w":100,"h":100,"images":["Assets/Images/logo.png"]}

## Escolher

| tech | Para | Custo |
|---|---|---|
| three | 3D: globo, objetos, cidades, câmera, luz e sombra | alto |
| shader | fundo vivo: névoa, fogo, água, luz | médio |
| canvas | partículas, traços, texturas, muitos elementos | baixo |
| d3 | dados, redes, árvores, mapas em SVG | baixo |
| anime | vários elementos entrando em sequência, com mola e atraso | baixo |

Se text, map, chart ou counter resolverem, use-os: são mais rápidos e seguros. Em um vídeo, reserve three para as 2 a 4 cenas mais fortes. Use até 3 camadas code por cena.

## A regra principal

O vídeo é desenhado por várias abas ao mesmo tempo, fora de ordem. Por isso, cada quadro é calculado só a partir de t, em segundos desde o começo da camada.

1. O código prepara tudo uma vez e termina com return (t) => { ... }, que desenha o instante t.
2. Não acumule: em vez de x += 2, use x = 2 * t.
3. Sorteie no preparo, com const r = random(1), e chame r(). O resultado é sempre o mesmo.
4. Não use requestAnimationFrame, setTimeout, Date nem internet: não há rede, arquivos nem import.
5. Simulação: calcule todos os passos no preparo, guarde em uma lista e leia o passo de t.

## O que o código recebe

- width, height, duration, fps: o tamanho em pixels da camada e a duração em segundos.
- colors: background, text e accent do vídeo.
- images: as imagens pedidas, já carregadas, na mesma ordem.
- span(t, de, até): vai de 0 a 1 com suavidade. lerp(a, b, p) e clamp(v, a, b).
- random(semente), d3 e world, os países em GeoJSON, com properties.iso (BRA) e properties.name.
- three: THREE, renderer e label(texto, { size, color, font }), que cria um texto virado para a câmera. THREE já inclui RoomEnvironment, RoundedBoxGeometry, Line2, EffectComposer, RenderPass, UnrealBloomPass, BokehPass e OutputPass.
- canvas: ctx, limpo a cada quadro.
- d3 e anime: svg, já com o tamanho da camada. anime também recebe anime.
- shader: não recebe nada disso. Escreva mainImage, como no Shadertoy, com iTime, iDuration e iResolution.

Fontes: display (títulos), sans e serifada. Fundo sem pintura é transparente e mostra a camada de trás.

## Exemplos

Globo que gira e destaca um país:

```three
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(35, width / height, 0.1, 100);
scene.environment = new THREE.PMREMGenerator(renderer).fromScene(new THREE.RoomEnvironment(), 0.04).texture;
scene.environmentIntensity = 0.35;
const sun = new THREE.DirectionalLight("#fff2d8", 2.5);
sun.position.set(-4, 3, 5);
scene.add(sun);
const paint = document.createElement("canvas");
paint.width = 2048;
paint.height = 1024;
const x = paint.getContext("2d");
const path = d3.geoPath(d3.geoEquirectangular().fitSize([2048, 1024], { type: "Sphere" }), x);
x.fillStyle = "#0d2a4d";
x.fillRect(0, 0, 2048, 1024);
for (const country of world.features) {
  x.beginPath();
  path(country);
  x.fillStyle = country.properties.iso === "BRA" ? colors.accent : "#3f7a5a";
  x.fill();
}
const map = new THREE.CanvasTexture(paint);
map.colorSpace = THREE.SRGBColorSpace;
const globe = new THREE.Mesh(new THREE.SphereGeometry(2, 96, 64), new THREE.MeshStandardMaterial({ map, roughness: 0.7 }));
globe.rotation.x = -0.15;
scene.add(globe);
return (t) => {
  const p = span(t, 0, duration);
  globe.rotation.y = lerp(-2.2, -0.6, p);
  camera.position.set(0, 0.3, lerp(11, 8, p));
  camera.lookAt(0, 0, 0);
  renderer.render(scene, camera);
};
```

A longitude L fica de frente para a câmera com globe.rotation.y = -(L + 90) * Math.PI / 180.

Partículas que se juntam:

```canvas
const r = random(3);
const dots = Array.from({ length: 700 }, (_, i) => {
  const a = i * 2.4;
  const d = Math.sqrt(i) * height * 0.012;
  return { x: r() * width, y: r() * height, a: width / 2 + Math.cos(a) * d, b: height * 0.42 + Math.sin(a) * d, wait: r() };
});
return (t) => {
  dots.forEach((q, i) => {
    const p = span(t, q.wait, q.wait + 1.4);
    ctx.fillStyle = i % 5 ? colors.text : colors.accent;
    ctx.beginPath();
    ctx.arc(lerp(q.x, q.a, p), lerp(q.y, q.b, p) + Math.sin(t * 2 + i) * 3, height * 0.005, 0, 7);
    ctx.fill();
  });
};
```

Anel de dados que se completa:

```d3
const data = [["Ásia", 60], ["África", 18], ["Américas", 13], ["Europa", 9]];
const size = Math.min(width, height);
const arc = d3.arc().innerRadius(size * 0.17).outerRadius(size * 0.33).cornerRadius(8);
const far = d3.arc().innerRadius(size * 0.38).outerRadius(size * 0.38);
const pie = d3.pie().value((d) => d[1]).padAngle(0.03)(data);
const tone = d3.scaleOrdinal([colors.accent, "#e8b13a", "#2b8a9e", "#7a9e3f"]);
const g = d3.select(svg).append("g").attr("transform", `translate(${width / 2},${height * 0.45})`);
const parts = g.selectAll("path").data(pie).join("path").attr("fill", (d, i) => tone(i));
const names = g.selectAll("text").data(pie).join("text")
  .attr("transform", (d) => `translate(${far.centroid(d)})`)
  .attr("text-anchor", (d) => ((d.startAngle + d.endAngle) / 2 > Math.PI ? "end" : "start"))
  .attr("fill", colors.text).attr("font-size", size * 0.042).attr("font-weight", 650)
  .text((d) => `${d.data[0]} ${d.data[1]}%`);
return (t) => {
  const now = span(t, 0, 1.6) * Math.PI * 2;
  parts.attr("d", (d) => arc({ ...d, startAngle: Math.min(d.startAngle, now), endAngle: Math.min(d.endAngle, now) }));
  names.attr("opacity", (d) => (now >= d.endAngle - 0.01 ? 1 : 0));
};
```

Blocos que caem com mola. Uma linha do tempo do anime.js pode ser devolvida direto:

```anime
const n = 7;
const w = width / (n * 1.6);
svg.innerHTML = d3.range(n).map((i) =>
  `<rect class="b" x="${width / 2 + (i - n / 2) * w * 1.25}" y="${height * 0.4}" width="${w}" height="${w}" rx="${w * 0.14}" fill="${i % 2 ? colors.accent : colors.text}"/>`).join("");
const line = anime.createTimeline({ autoplay: false, defaults: { duration: 1100, ease: "outElastic(1, .6)" } });
line.add(svg.querySelectorAll(".b"), { translateY: [-height * 0.6, 0], delay: anime.stagger(90) });
return line;
```

Névoa de fundo:

```shader
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fog(vec2 p) {
  float v = 0.0, a = 0.5;
  for (int i = 0; i < 4; i++) { v += a * noise(p); p *= 2.03; a *= 0.5; }
  return v;
}
void mainImage(out vec4 color, in vec2 at) {
  vec2 p = at / iResolution.y * 3.0;
  float v = fog(p + fog(p + iTime * 0.15) * 1.8);
  color = vec4(mix(vec3(0.03, 0.03, 0.08), vec3(0.75, 0.3, 0.15), v * v * 1.3), 1.0);
}
```

## Fazer 3D bonito

- Luz: um DirectionalLight quente de um lado e scene.environment fraco. Sem isso, tudo fica chapado.
- Material: MeshStandardMaterial ou MeshPhysicalMaterial, com roughness de 0.3 a 0.8. Prefira RoundedBoxGeometry a cubos de canto vivo.
- Sombra: sun.castShadow, mesh.castShadow e receiveShadow no chão. O mapa de sombras já está ligado.
- Câmera: sempre em movimento lento, com lerp e span. Um movimento por cena.
- Muitos objetos iguais: InstancedMesh, com tamanho, altura e cor levemente variados.
- Brilho: EffectComposer com UnrealBloomPass, só quando houver algo aceso. Ele custa caro.

## Conferir

1. Grave com save_production e use preview_scenes. Cada código que falha volta com o motivo e a camada.
2. "Muda conforme a ordem dos quadros" quer dizer que a regra principal foi quebrada: procure somas acumuladas e sorteios dentro de return.
3. Cena vazia: confira a posição da câmera, a luz e se o código desenha em t = 0.
4. Se um código falhar duas vezes, troque por uma versão mais simples ou por camadas prontas e siga.
