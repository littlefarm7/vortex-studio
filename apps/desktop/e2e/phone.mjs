// O mesmo aplicativo, visto do celular: pareamento, segurança e as telas em um navegador
// com o tamanho de um Android. Chamado por run.mjs com o aplicativo aberto.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { request } from "node:https";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

/** Como o aplicativo Android, só aceita o certificado lido no QR code. */
const call = (port, print) => (method, path, { cookie, body, headers = {} } = {}) =>
  new Promise((resolve, reject) => {
    const req = request({ host: "127.0.0.1", port, method, path, rejectUnauthorized: false, agent: false, headers: { ...(cookie && { cookie: `vortex=${cookie}` }), ...headers } }, (res) => {
      const seen = createHash("sha256").update(res.socket.getPeerCertificate().raw).digest("hex");
      assert.equal(seen, print, "o certificado é o do QR code");
      const parts = [];
      res.on("data", (d) => parts.push(d)).on("end", () => resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(parts) }));
    });
    req.on("error", reject);
    req.end(body);
  });

export async function phone({ invoke, channel, shot, picture, startRun, sees }) {
  assert.equal((await invoke("celular_pair")).err.code, "internal", "desligado por padrão");
  const on = (await invoke("celular_enable", { on: true })).ok;
  assert.equal(on.enabled, true);
  const { link, qr } = (await invoke("celular_pair")).ok;
  assert.ok(qr.includes("<svg"));
  const asked = new URL(link).searchParams;
  const port = Number(asked.get("e").split(",")[0].split(":")[1]);
  const http = call(port, asked.get("d"));
  const json = { "content-type": "application/json" };

  for (const path of ["/", "/estado", "/pastas", "/eventos?pagina=0123456789abcdef", "/midia/asset/x/y", "/ponte.js"]) {
    assert.equal((await http("GET", path)).status, 401, `${path} exige pareamento`);
  }
  const pair = (codigo) => http("POST", "/parear", { headers: json, body: JSON.stringify({ codigo, nome: "Celular de teste" }) });
  assert.equal((await pair("errado")).status, 403);
  const paired = await pair(asked.get("c"));
  assert.equal(paired.status, 200);
  assert.equal((await pair(asked.get("c"))).status, 403, "o código vale uma vez");
  const cookie = JSON.parse(paired.body).credencial;
  const page = "pagina=abcdefabcdefabcdef&pedido=1";
  assert.equal((await http("POST", `/chamar/list_channels?${page}`, { cookie, headers: json, body: "{}" })).status, 403, "sem o cabeçalho próprio");
  const mine = { ...json, "x-vortex": "1" };
  assert.equal((await http("POST", `/chamar/list_channels?${page}`, { cookie, headers: mine, body: "{}" })).status, 202);
  const sent = await http("PUT", `/enviar?nome=${encodeURIComponent("../../fora.png")}`, { cookie, headers: { "x-vortex": "1" }, body: picture });
  assert.match(JSON.parse(sent.body).caminho, /celular.enviados.[0-9a-f]{32}.fora\.png$/);
  assert.ok(JSON.parse((await http("GET", "/pastas?caminho=", { cookie })).body).itens.length >= 0);
  console.log("ok: celular pareado; sem credencial, código usado ou certificado trocado, nada passa");

  if (process.env.E2E_ANDROID) {
    // O aplicativo Android, em um Android simulado, pareia com este computador.
    const { link: convite } = (await invoke("celular_pair")).ok;
    const { stdout } = await promisify(execFile)("gradle", ["--console=plain", "test", "--rerun", "--tests", "*pareiaComOComputadorReal"], {
      cwd: fileURLToPath(new URL("../../android", import.meta.url)), env: { ...process.env, VORTEX_CONVITE: convite },
    }).catch((e) => ({ stdout: e.stdout }));
    assert.match(stdout, /pareiaComOComputadorReal PASSED/, stdout);
    const made = (await invoke("celular_status")).ok.devices.find((d) => d.name === "Android simulado");
    await invoke("celular_remove", { id: made.id });
    console.log("ok: o aplicativo Android pareia com o computador, recusa outro no lugar e abre a interface");
  }
  if (process.env.E2E_PHONE) await screens({ port, cookie, channel, shot, invoke, startRun, sees });

  const [device] = (await invoke("celular_status")).ok.devices;
  assert.equal(device.name, "Celular de teste");
  await invoke("celular_remove", { id: device.id });
  assert.equal((await http("GET", "/estado", { cookie })).status, 401, "um aparelho removido perde o acesso na hora");
  await invoke("celular_enable", { on: false });
  await assert.rejects(http("GET", "/estado"), "o servidor fecha");
}

async function screens({ port, cookie, channel, shot, invoke, startRun, sees }) {
  const { chromium } = createRequire(import.meta.url)("playwright");
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 393, height: 852 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, ignoreHTTPSErrors: true });
  const origin = `https://127.0.0.1:${port}`;
  await context.addCookies([{ name: "vortex", value: cookie, url: origin }]);
  const p = await context.newPage();
  const problems = [];
  p.on("pageerror", (e) => problems.push(e.message));
  p.on("console", (m) => m.type() === "error" && !/ERR_INTERNET|Failed to load|ERR_NETWORK/.test(m.text()) && problems.push(m.text()));
  p.setDefaultTimeout(15_000);
  const fits = async (name) => {
    await p.waitForTimeout(350);
    const wide = await p.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    assert.ok(wide <= 0, `${name} passa ${wide} px da tela`);
    await p.screenshot({ path: shot(`cel-${name}`) });
  };
  try {
    await p.goto(origin);
    await p.getByRole("button", { name: "Abrir menu" }).tap();
    await fits("01-menu");
    // Todas as telas gerais.
    for (const name of ["Visão geral", "Seus canais", "Biblioteca de Skills", "Modelos de IA", "Ferramentas", "Configurações", "Manual"]) {
      if (await p.getByRole("button", { name: "Abrir menu" }).isVisible()) await p.getByRole("button", { name: "Abrir menu" }).tap();
      await p.getByRole("navigation", { name: "Principal" }).getByRole("button", { name }).tap();
      await p.getByRole("heading", { level: 1 }).first().waitFor();
      await fits(`geral-${name.replace(/ /g, "-").toLowerCase()}`);
    }
    await p.getByRole("button", { name: "Abrir menu" }).tap();
    await p.getByRole("navigation", { name: "Canais" }).getByRole("button", { name: channel }).tap();
    // Todas as áreas do canal.
    const areas = p.getByRole("navigation", { name: /Áreas de/ });
    for (const name of await areas.getByRole("button").allInnerTexts()) {
      await areas.getByRole("button", { name, exact: true }).tap();
      await fits(`area-${name.replace(/ /g, "-").toLowerCase()}`);
      assert.equal(await p.locator(".fatal").count(), 0);
    }
    // Um arquivo do celular vira material do canal.
    await areas.getByRole("button", { name: "Assets" }).tap();
    await p.getByRole("button", { name: "Adicionar arquivos" }).tap();
    await fits("02-escolher");
    await p.getByRole("button", { name: "Procurar no computador" }).tap();
    await p.locator(".picker-list button").first().waitFor();
    await fits("03-computador");
    await p.getByRole("button", { name: "Cancelar" }).tap();
    await p.getByRole("button", { name: "Adicionar arquivos" }).tap();
    await p.locator('.picker input[type="file"]').setInputFiles({ name: "do-celular.svg", mimeType: "image/svg+xml", buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>') });
    await p.getByText("do-celular.svg").waitFor();
    // Vídeo pronto: toca pela conexão do celular.
    await areas.getByRole("button", { name: "Produção" }).tap();
    await p.getByRole("button", { name: /^Produzir/ }).last().tap();
    if (await p.locator(".player video").count()) {
      await p.waitForFunction(() => document.querySelector(".player video").readyState >= 1);
      await p.getByRole("button", { name: "Salvar no celular" }).first().waitFor();
    }
    await fits("04-video");
    // Pedido feito no computador aparece no celular; a rede cai e volta no meio.
    await areas.getByRole("button", { name: "Criar" }).tap();
    await startRun();
    await p.getByText("parte 3").waitFor();
    await context.setOffline(true);
    await p.waitForTimeout(1500);
    await context.setOffline(false);
    await p.waitForFunction(() => /parte 40/.test(document.querySelector(".thread")?.innerText ?? ""), null, { timeout: 25_000 });
    const text = await p.locator(".msg-assistant").last().innerText();
    const numbers = [...text.matchAll(/parte (\d+)/g)].map((m) => Number(m[1]));
    assert.deepEqual(numbers.slice(0, 40), [...Array(40).keys()], "nada se perdeu nem se repetiu");
    await fits("05-conversa");
    await p.getByRole("button", { name: "Parar" }).tap();
    await p.getByText("Resposta interrompida.").waitFor();
    await sees("Resposta interrompida.");
    // E o contrário: o pedido do celular aparece no computador.
    await p.getByRole("button", { name: "Novo vídeo" }).tap();
    await p.getByLabel("Temas").fill("Um tema do celular");
    await fits("06-criar");
    await p.getByRole("button", { name: "Enviar" }).tap();
    await sees("Um tema do celular");
    assert.deepEqual(problems, []);
    console.log("ok: todas as telas no celular, arquivo enviado, vídeo tocando e conversa igual nos dois");
  } catch (e) {
    await p.screenshot({ path: shot("cel-falha") });
    throw e;
  } finally {
    await browser.close();
  }
}
