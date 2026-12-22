# Skills

Uma Skill ensina ao agente um método de trabalho. Ela pode ter só instruções ou incluir scripts, modelos, exemplos e um teste.

## Formato

```
minha-skill/
  SKILL.md          instruções (obrigatório)
  skill.json        manifesto (opcional ao importar)
  scripts/          scripts .py, .js ou .mjs que o agente pode executar
  tests/test.py     teste próprio
  ...               outros arquivos: componentes, modelos, exemplos
```

```json
{
  "id": "mapas-animados",
  "name": "Mapas animados",
  "description": "Cria mapas com rotas. Use em vídeos que mostram fronteiras.",
  "dependencies": { "programs": ["ffmpeg"], "python": ["numpy"], "npm": [] },
  "test": "tests/test.py",
  "quality": ["Nenhum texto cortado"]
}
```

A versão é preenchida pelo aplicativo. Pastas no formato aberto Agent Skills também são aceitas: sem `skill.json`, o nome e a descrição vêm do cabeçalho do `SKILL.md`.

Limites: 200 arquivos e 20 MB. Arquivos ocultos, `node_modules` e `__pycache__` são ignorados.

## Como criar

1. Pela tela **Biblioteca de Skills**, em **Nova Skill**: para Skills só com instruções.
2. Pela tela, em **Importar pasta**: para Skills com scripts.
3. Pelo assistente do canal: peça, confira o pedido de autorização e aceite.

## Validação

1. Nome, descrição, instruções e caminhos.
2. Arquivos `.json` e sintaxe de Python e JavaScript, sem executar o código.
3. Programas e pacotes Python que faltam. Geram aviso, sem reprovar.
4. Teste próprio. Roda na raiz de uma cópia temporária da Skill, por até 180 segundos. Código de saída 0 aprova.

O teste executa código no computador. Pela tela, ele só roda ao clicar em **Executar teste**. Pelo assistente, a autorização para salvar inclui o teste.

Skills com scripts criadas pelo agente precisam de teste. Nas importadas pelo usuário, a falta de teste gera um aviso.

## Versões

- Cada mudança cria uma versão. A anterior continua em uso até a nova passar.
- **Usar esta versão** volta a qualquer versão validada.
- Não altere os arquivos dentro da pasta da versão: ela deixa de carregar. Copie a pasta, edite a cópia e use **Importar nova versão**.
