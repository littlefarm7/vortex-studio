# 0005. Uso das assinaturas do Claude e do OpenCode Go

**Decisão:** a assinatura do Claude é usada pelo Claude Code original, instalado e conectado pelo próprio usuário. A do OpenCode Go é usada pelo endereço oficial do plano, com login na conta pelo navegador.
**Data:** 23/12/2026. **Estado:** aceita.

## Claude

As [regras da Anthropic](https://code.claude.com/docs/en/legal-and-compliance), lidas nesta data:

- Não permitem que outro programa ofereça o login do Claude, nem que colete, guarde ou repasse a credencial da assinatura.
- Não impedem o usuário de entrar com a própria assinatura no Claude Code sem modificações.
- A [página de ajuda](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) diz que o `claude -p` e aplicativos de terceiros consomem os limites da assinatura.

Por isso o Vortex:

1. Executa o Claude Code original (`claude -p`), sem alterar nem distribuir.
2. Não tem login próprio do Claude. O botão **Entrar com a conta Claude** só executa `claude auth login`: o Claude Code abre a página da Anthropic, recebe a resposta e guarda o acesso. O Vortex espera terminar e não lê o que ele escreve.
3. Não lê os arquivos de credencial do Claude Code. Copiar o token para chamar a API, como fazem alguns programas, foi descartado: contraria as regras e pode bloquear a conta.

### Como funciona

O Claude Code recebe só as ferramentas do Vortex, por um servidor MCP em 127.0.0.1 com segredo por conversa. As ferramentas, regras, extensões e arquivos dele ficam de fora. Cada chamada vira um passo do nosso agente, que pede as autorizações, isola os canais e registra o histórico como em qualquer outro provedor.

O MCP é um detalhe desse adaptador. Os outros provedores continuam sem ele.

## OpenCode Go

- O plano tem endereço próprio, `https://opencode.ai/inference/go`. O endereço usado antes, `/inference/openai`, é o da cobrança por uso: foi corrigido.
- O login usa o fluxo de dispositivo do OAuth que o Console do OpenCode oferece a outros programas, o mesmo do OpenClaw. O usuário confirma um código no site e escolhe a área de trabalho. O Vortex se identifica como `vortex-studio` e nunca vê a senha.
- Só o código de renovação é guardado, no cofre do sistema. O acesso, que dura pouco, fica na memória. Sem cofre, o login vale até o aplicativo fechar.
- **Sair da conta** encerra o login também no OpenCode.
- Um [código criado no Console](https://opencode.ai/docs/console/harnesses/) continua aceito, como alternativa. Ele também usa a assinatura.
- Cada pedido leva o nome do programa e o identificador da conversa, como o plano exige.
- O Go foi feito para agentes de programação e pedidos parecidos. Se o uso for considerado diferente, o OpenCode pode limitar a conta.

## Consequências

- Uma mudança nas regras da Anthropic ou nas opções do Claude Code pode exigir ajuste. O adaptador fica em um só arquivo.
- Se o Vortex for distribuído como produto, os termos comerciais da Anthropic devem ser revistos antes.
- A API paga por uso continua disponível, como opção.
