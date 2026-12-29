# Finanças: o modelo do domínio

## Descrição do domínio

É um aplicativo desktop pessoal de gestão financeira local-first e focado em privacidade que responde a uma pergunta principal todo dia: quanto dinheiro você pode gastar hoje sem comprometer suas contas, suas caixinhas ou sua aposentadoria?Ele combina dados do Open Finance e gastos em dinheiro físico para calcular o seu limite diário de forma automática e algorítmica, mostra a saúde financeira de relance por meio de um avatar simples estilo Ditto na tela inicial, acompanha metas de longo prazo, investimentos e aposentadoria, e deixa a IA (Claude) apenas para quando você pedir análises mais profundas, montar orçamentos de caixinhas ou pesquisar sobre suas ações: você conversa com o Claude pela conta logada no Claude Code do seu computador, e o app envia só um resumo com dados agregados e anonimizados e a pergunta que você escrever. As credenciais ficam guardadas apenas no seu computador.

Arquitetura e Segurança: Aplicação Desktop/Local-First. Credenciais do Open Finance configuradas via UI e salvas exclusivamente no Keychain/Credential Manager nativo do SO. Chamadas externas ocorrem apenas para o Open Finance e, sob ação explícita do usuário, para o Claude, pelo Claude Code instalado e logado no computador, sem chave de API. O Claude recebe só dados agregados/anonimizados e a pergunta, e roda sem acesso a arquivos, a comandos ou ao banco; pode apenas pesquisar na web.

Ingestão (Open Finance + Manual): Busca contas, cartões e transações; deduplica via hash (data + valor + descrição); ignora transferências internas no cálculo de despesa; permite registro manual de gastos em dinheiro físico.

Motor Algorítmico (Core): Calcula o Limite Diário ((Saldo + Receitas - Contas Fixas - Aporte Metas) / Dias Restantes). Gastos reduzem o limite do dia; excessos são diluídos nos dias restantes. Detecta desvios de gastos por médias móveis (ex: acima de 20% da média histórica por categoria).

Planejamento e Aposentadoria: Gerencia caixinhas com meta e prazo (injetando o aporte mensal no cálculo diário), consolida patrimônio/ações e gera plano de aposentadoria via questionário + cálculo de juros compostos/taxa de retirada.

Interface e Avatar: Telas limpas; tela inicial com avatar estilo Ditto que muda de cor/estado conforme o cumprimento do limite diário e das metas/contas do mês.

IA Sob Demanda: Acionada apenas por clique do usuário para analisar planos de longo prazo, sugerir orçamento de caixinhas e pesquisar informações sobre ações. O usuário conversa com o Claude na própria tela, com sugestões de perguntas, e pode conferir o texto exato que sai. Como reserva, o app monta um pedido que o usuário leva ao claude.ai, e a resposta pode ser colada de volta.

## Sobre este kit

Este kit é uma projeção determinística do seu modelo conceitual aprovado. Use-o como contexto para a IA de código continuar o desenvolvimento — o modelo de máquina vive em `model.json`, e o markdown é derivado dele. O conteúdo é o das propostas da IA que você aprovou no DIA: montar o kit não chama a IA de novo, e tudo é regenerável.

Depois da modelagem, o `model.json` recebeu as mudanças aprovadas durante a implementação ([DECISIONS.md](../../DECISIONS.md) §44). Para regenerar o markdown e os diagramas depois de mudar o `model.json`, rode `python3 tools/gen_kit.py docs/kit docs/kit` e depois `tools/render_svgs.sh`, na raiz do repositório. Reexportar o modelo do DIA sobrescreveria essas mudanças, a não ser que o modelo também seja atualizado lá.

Como usar este kit com uma IA de código: aponte o seu assistente para o `AGENTS.md`, na raiz do repositório — é o ponto de entrada único e neutro de fornecedor. Ele traz o índice do kit e os guardrails (MUST/NEVER), diz por onde começar e define a ordem de leitura. O `CLAUDE.md` e o `GEMINI.md` só o importam, para as ferramentas que não leem o `AGENTS.md` por conta própria.

## Onde fica o kit

O modelo e os documentos gerados dele ficam nesta pasta, `docs/kit`. O `AGENTS.md`, o `CLAUDE.md` e o `GEMINI.md` ficam na raiz do repositório, porque é lá que as ferramentas de IA de código os procuram. Um kit reexportado do DIA vem com tudo na raiz: ao trazê-lo, ponha os arquivos nesta divisão (DECISIONS.md §75).

## Conteúdo do kit

- [Decisões do usuário na modelagem (as perguntas do DIA e as respostas escolhidas)](modeling-decisions.md)
- [Ubiquitous Language (a espinha-guardrail)](ubiquitous-language.md)
- [Context Map (relações entre Bounded Contexts)](context-map.md)
- [Fluxo de Domain Events](event-flow.md)
- [Guia de arquitetura (postura DDD + mapa estrutural)](architecture.md)
- [Modelo em JSON (dados exatos: ids, atributos, consumidores)](model.json)
- [AGENTS.md](../../AGENTS.md)

### Por Bounded Context

- [Ingestion](contexts/ingestion/README.md)
- [Daily Limit](contexts/daily-limit/README.md)
- [Goals](contexts/goals/README.md)
- [Wealth and Retirement](contexts/wealth-retirement/README.md)
- [Avatar](contexts/avatar/README.md)
- [On-Demand AI](contexts/ai-advisor/README.md)
- [Credentials](contexts/credentials/README.md)
