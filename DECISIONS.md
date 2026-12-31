# DECISIONS.md

> Status: **aprovado pelo usuário em 2026-12-17** (mudanças de modelo da seção 9, exceto I4). Os 12 passos do plano estão implementados; as seções mais novas são pedidos feitos depois.
> Este arquivo é exigido pelo `AGENTS.md`: registra onde segui a descrição do domínio contra o modelo, onde decidi algo que o modelo e a descrição deixam em aberto, e as mudanças de modelo que precisam do seu ok antes de virar código.

## Como ler

Cada decisão tem um tipo:

- **[ABERTO]**: o modelo e a descrição não dizem; escolhi a opção mais provável.
- **[DESCRIÇÃO]**: a descrição pede algo que o modelo não cobre; implemento dentro dos contextos e Aggregates existentes.
- **[MODELO]**: exige mudar o modelo (novo atributo, evento, comando ou consumidor). **Precisa do seu ok.** Resumo na seção 9.
- **[RISCO]**: sigo o modelo como está, mas registro um risco conhecido.

**Quando duas decisões discordam, vale a mais nova.** A antiga fica como registro e, quando contradiz a nova, ganha uma nota "Mudado pelo X".

**Os PRs e commits citados** são do repositório anterior, que é privado.

Os termos da Ubiquitous Language ficam em inglês, como no modelo.

## Índice por assunto

As seções seguem a ordem em que foram decididas. Aqui elas estão por assunto, com o número de cada uma.

- **O limite do dia**
  - 1. [Daily Limit: o cálculo](#1-daily-limit-core-o-cálculo)
  - 19. [Interface: "Quanto posso gastar hoje?"](#19-interface-quanto-posso-gastar-hoje-passo-7-pr-c)
  - 31. [Compras pendentes do cartão](#31-compras-pendentes-do-cartão-pl2-pl3)
  - 66. [O limite pelo dia da receita](#66-o-limite-pelo-dia-da-receita-pedido-do-usuário-em-2026-12-28)
- **Cartão**
  - 29. [Diagnóstico da fatura do cartão](#29-diagnóstico-da-fatura-do-cartão-pl4)
  - 65. [O ciclo da fatura do cartão](#65-o-ciclo-da-fatura-do-cartão-pedido-do-usuário-em-2026-12-28)
  - 67. [Quanto gastar no cartão por mês](#67-quanto-gastar-no-cartão-por-mês-pedido-do-usuário-em-2026-12-28)
  - 69. [Gastos que não se repetem](#69-gastos-que-não-se-repetem-pedido-do-usuário-em-2026-12-28)
  - 72. [A aba Cartão mais simples](#72-a-aba-cartão-mais-simples-pedido-do-usuário-em-2026-12-28)
- **Receitas e dinheiro**
  - 20. [Gasto em dinheiro, carteira e receitas esperadas](#20-gasto-em-dinheiro-carteira-e-receitas-esperadas-passo-8-pr-1)
  - 21. [Telas de dinheiro, carteira e receitas](#21-telas-de-dinheiro-carteira-e-receitas-passo-8-pr-2)
  - 30. [Receita esperada já importada e salário em partes](#30-receita-esperada-já-importada-e-salário-em-partes-d6)
  - 32. [Salário pelo nome da empresa](#32-salário-pelo-nome-da-empresa-d6)
  - 45. [Receita reconhecida pelo nome de quem pagou](#45-receita-reconhecida-pelo-nome-de-quem-pagou-proposta-aprovada-em-2026-12-22)
  - 71. [Receita atrasada e dados pessoais na pergunta](#71-receita-atrasada-e-dados-pessoais-na-pergunta-pedido-do-usuário-em-2026-12-28)
- **Caixinhas e contas fixas**
  - 3. [Goals](#3-goals)
  - 23. [Ligação do Goals](#23-ligação-do-goals-passo-9-pr-3)
  - 24. [Telas de caixinhas, contas fixas e empates](#24-telas-de-caixinhas-contas-fixas-e-empates-passo-9-pr-4)
  - 25. [Sugestão de contas fixas](#25-sugestão-de-contas-fixas-passo-9-pr-5)
  - 26. [Pagamento já importado quando a conta é cadastrada](#26-pagamento-já-importado-quando-a-conta-é-cadastrada-sg10)
  - 33. [Caixinhas vindas do banco, parte 1: proteção e diagnóstico](#33-caixinhas-vindas-do-banco-parte-1-proteção-e-diagnóstico-g2-pl6)
  - 34. [Caixinhas que dividem o total do banco](#34-caixinhas-que-dividem-o-total-do-banco-g2)
  - 46. [Nomes longos nas caixinhas do banco](#46-nomes-longos-nas-caixinhas-do-banco-pedido-do-usuário-em-2026-12-22)
  - 47. [Desligar do banco](#47-desligar-do-banco-pedido-do-usuário-em-2026-12-22)
  - 48. [Mover dinheiro entre o "fora" e uma caixinha](#48-mover-dinheiro-entre-o-fora-e-uma-caixinha-pedido-do-usuário-em-2026-12-22)
  - 52. [O cadastro das caixinhas](#52-o-cadastro-das-caixinhas-pedido-do-usuário-em-2026-12-23-pr-3-de-3)
  - 59. [Caixinha concluída não desconta aporte](#59-caixinha-concluída-não-desconta-aporte-pedido-do-usuário-em-2026-12-25)
- **Extrato, categorias e calendário**
  - 36. [A aba Categorias](#36-a-aba-categorias-passo-10-pr-4)
  - 54. [O extrato](#54-o-extrato-pedido-do-usuário-em-2026-12-23)
  - 76. [O dia de uma compra feita à noite](#76-o-dia-de-uma-compra-feita-à-noite-pedido-do-usuário-em-2026-12-30)
  - 55. [Os próximos dois meses em Categorias](#55-os-próximos-dois-meses-em-categorias-pedido-do-usuário-em-2026-12-23)
  - 56. [Compra de renda variável não é gasto](#56-compra-de-renda-variável-não-é-gasto-pedido-do-usuário-em-2026-12-23)
  - 57. [Trocar a categoria de um gasto](#57-trocar-a-categoria-de-um-gasto-pedido-do-usuário-em-2026-12-23)
  - 58. [Regras de categoria por nome](#58-regras-de-categoria-por-nome-pedido-do-usuário-em-2026-12-24)
  - 60. [Categorias novas](#60-categorias-novas-pedido-do-usuário-em-2026-12-25)
  - 61. [Nota no gasto e troca de uma compra só](#61-nota-no-gasto-e-troca-de-uma-compra-só-pedido-do-usuário-em-2026-12-25)
  - 62. [O calendário](#62-o-calendário-pedido-do-usuário-em-2026-12-26)
  - 68. [O resumo do mês separa a conta e o cartão](#68-o-resumo-do-mês-separa-a-conta-e-o-cartão-pedido-do-usuário-em-2026-12-28)
  - 73. [O débito e o crédito em Categorias e as cores do resumo](#73-o-débito-e-o-crédito-em-categorias-e-as-cores-do-resumo-pedido-do-usuário-em-2026-12-28)
  - 74. [O período das compras no resumo do mês](#74-o-período-das-compras-no-resumo-do-mês-pedido-do-usuário-em-2026-12-29)
- **Avatar**
  - 4. [Avatar](#4-avatar)
  - 27. [Atrasos, Avatar e desvio por categoria](#27-atrasos-avatar-e-desvio-por-categoria-passo-10)
  - 28. [O contexto Avatar no código](#28-o-contexto-avatar-no-código-passo-10-pr-2)
  - 35. [O avatar na tela inicial](#35-o-avatar-na-tela-inicial-passo-10-pr-3)
- **Patrimônio e aposentadoria**
  - 5. [Wealth and Retirement](#5-wealth-and-retirement)
  - 37. [O patrimônio](#37-o-patrimônio-passo-11-pr-w1)
  - 38. [O plano de aposentadoria](#38-o-plano-de-aposentadoria-passo-11-pr-w2)
  - 39. [As abas Patrimônio e Aposentadoria](#39-as-abas-patrimônio-e-aposentadoria-passo-11-pr-w3)
  - 49. [Patrimônio e caixinhas na mesma aba](#49-patrimônio-e-caixinhas-na-mesma-aba-pedido-do-usuário-em-2026-12-22)
  - 50. [A classe do investimento](#50-a-classe-do-investimento-pedido-do-usuário-em-2026-12-23-pr-1-de-3)
  - 51. [O patrimônio por tipo de investimento](#51-o-patrimônio-por-tipo-de-investimento-pedido-do-usuário-em-2026-12-23-pr-2-de-3)
- **IA sob demanda**
  - 6. [On-Demand AI](#6-on-demand-ai)
  - 22. [IA sob demanda sem a API do Claude](#22-ia-sob-demanda-sem-a-api-do-claude)
  - 40. [O domínio do On-Demand AI](#40-o-domínio-do-on-demand-ai-passo-12-pr-a1)
  - 41. [Os pedidos à IA no banco e no app](#41-os-pedidos-à-ia-no-banco-e-no-app-passo-12-pr-a2)
  - 42. [A aba IA](#42-a-aba-ia-passo-12-pr-a3)
  - 64. [A conversa com o Claude](#64-a-conversa-com-o-claude-pedido-do-usuário-em-2026-12-28)
- **Open Finance, credenciais e segurança**
  - 2. [Ingestion](#2-ingestion)
  - 7. [Credentials](#7-credentials)
  - 13. [Cofre do sistema e chave do banco](#13-cofre-do-sistema-e-chave-do-banco)
  - 14. [Riscos dos passos 5 e 6](#14-riscos-dos-passos-5-e-6)
  - 15. [Auditoria das dependências](#15-auditoria-das-dependências)
  - 16. [Adaptador do Pluggy](#16-adaptador-do-pluggy)
  - 18. [Interface: credenciais, conexões e sincronização](#18-interface-credenciais-conexões-e-sincronização-passo-7-pr-b)
  - 43. [Sai o provedor ClaudeApi do Credentials](#43-sai-o-provedor-claudeapi-do-credentials-proposta-do-ia1-aprovada-em-2026-12-22)
- **Banco, eventos e stack**
  - 8. [Concorrência e eventos](#8-concorrência-e-eventos)
  - 11. [Stack](#11-stack)
  - 12. [Persistência (banco local)](#12-persistência-banco-local)
- **Tela em geral**
  - 17. [Interface: inicialização](#17-interface-inicialização-passo-7-pr-a)
  - 53. [O estilo visual novo](#53-o-estilo-visual-novo-pedido-do-usuário-em-2026-12-23)
  - 63. [Tela mais larga e zoom](#63-tela-mais-larga-e-zoom-pedido-do-usuário-em-2026-12-28)
- **Modelo, documentos e revisões**
  - 9. [Resumo: mudanças de modelo](#9-resumo-mudanças-de-modelo)
  - 10. [Em aberto: decisões suas](#10-em-aberto-decisões-suas)
  - 44. [O kit atualizado com o modelo implementado](#44-o-kit-atualizado-com-o-modelo-implementado-pedido-do-usuário-em-2026-12-22)
  - 70. [Revisão das decisões e do código](#70-revisão-das-decisões-e-do-código-pedido-do-usuário-em-2026-12-28)
  - 75. [O repositório organizado para quem chega](#75-o-repositório-organizado-para-quem-chega-pedido-do-usuário-em-2026-12-29)

---

## 1. Daily Limit (Core): o cálculo

O problema central é que o mesmo dinheiro pode sair duas vezes: pelo saldo e pelo gasto do dia. As decisões D1 a D6 formam uma regra só, que garante que cada real saia uma única vez.

### D1. Quanto dinheiro está disponível: o saldo-base [ABERTO]
**Decisão:** o "Saldo" da fórmula é o **disponível**:

```
disponível = Σ saldo das contas correntes
           − Σ fatura em aberto dos cartões
           + carteira (dinheiro físico: saques − gastos em dinheiro)
```

Contas poupança, de investimento e de caixinha **não** entram (ver I2).
**Por quê:** com essa definição, todo tipo de gasto reduz o disponível **exatamente uma vez**:

| Movimento | Efeito no disponível |
|---|---|
| Débito, Pix ou boleto na conta | saldo ↓ |
| Compra no cartão | fatura em aberto ↑ (logo, disponível ↓) |
| Pagamento da fatura | saldo ↓ e fatura ↓ → efeito zero |
| Saque no caixa | saldo ↓ e carteira ↑ → efeito zero |
| Gasto em dinheiro físico | carteira ↓ |
| Transferência entre contas próprias | efeito zero |

**Mudado pelo BC9 (seção 65) e pelo PD1 (seção 66):** o disponível é o mesmo, mas o limite passa a ser o menor entre vários prazos. Com as datas do cartão, o prazo deste mês só desconta as faturas que vencem nele, e o segundo prazo desconta tudo o que já é devido.

### D2. Recalcular durante o dia sem contar de novo [ABERTO]
**Decisão:** em todo recálculo, o saldo-base do dia é:

```
saldoBaseDoDia = disponível atual + gastos de hoje já abatidos (Expense)
```

O limite de hoje sai desse saldo-base, e os gastos de hoje são subtraídos dele uma única vez.
**Por quê:** a decisão de modelagem manda recalcular sempre que o saldo muda. Sem essa soma, um gasto entraria duas vezes: uma pelo saldo novo, outra pelo `spent` do dia.
**[RISCO]:** se a transação chegar antes do saldo atualizado (ou o contrário), o número fica errado por alguns instantes. Para reduzir essa janela, a sincronização busca contas, cartões e transações juntos e publica os eventos só no fim da busca.
**Ordem de entrega (implementação):** o saldo-base do dia só é recalculado quando muda um valor-base, nunca quando um gasto é abatido. Por isso, numa sincronização, o app entrega primeiro os `TransactionImported` e depois `AccountBalanceUpdated` e `CardFetched`. Nessa ordem o número fica sempre certo. Na ordem inversa, o gasto conta duas vezes até o próximo recálculo.
**Ordem cronológica:** os `TransactionImported` de uma sincronização são entregues do mais antigo para o mais novo, para que a média de cada categoria já exista quando chegar o gasto do mês atual (D12).
**Retentativas (E2, I1):** uma reação refeita pode chegar fora dessa ordem. Por isso, quando todas as entregas de uma sincronização terminarem, o app pede ao DailyLimit um recálculo do saldo-base, o que corrige qualquer contagem dupla que tenha sobrado.

### D3. Dias restantes [ABERTO]
**Decisão:** hoje conta. No dia 17 de um mês de 31 dias, restam 15 dias.
**"Hoje" é a data local** do computador (fuso America/Sao_Paulo), nunca a data em UTC. Em UTC, o dia viraria às 21h, e D3, D14 e a virada do dia errariam toda noite. O domínio nunca lê o relógio: o app passa "hoje" (data local) e "agora" (instante) para cada comando.
**Por quê:** a pergunta é "quanto posso gastar **hoje**". Sem contar hoje, o último dia do mês dividiria por zero.

### D4. O que é um Expense [ABERTO]
**Decisão:** uma transação abate o limite do dia **somente** se:
1. é uma saída (valor negativo);
2. não está marcada como transferência interna;
3. não foi reconhecida como pagamento de FixedBill nem como aporte de SavingsBox.

Uma entrada (salário, estorno, Pix recebido) **nunca** reduz o limite. Ela aumenta o disponível pelo saldo.
**Por quê:** o modelo diz que a transação importada "reduz o limite do dia", mas não define o sinal. Uma conta fixa paga já sai de "contas a pagar"; abatê-la também como gasto contaria duas vezes.

### D5. FixedBill paga ou aporte reconhecido depois do abatimento [MODELO]
**Decisão:** o DailyLimit reage ao `TransactionImported` ao mesmo tempo que FixedBill e SavingsBox, então pode abater a transação antes de saber que é conta fixa ou aporte. Por isso, ao receber `FixedBillPaid` ou `ContributionRecorded`, o DailyLimit **desfaz o abatimento** daquela transação, se tiver havido um. A reação é idempotente por `transactionId`.
**Mudança:** o payload de `FixedBillPaid` ganha `transactionId: TransactionId`, como o `ContributionRecorded` já tem.

### D6. Receitas a receber (`pendingIncome`) [MODELO]
**Decisão:** o usuário cadastra as **receitas esperadas** do mês (por exemplo, salário: valor e dia previsto) no próprio Aggregate DailyLimit, com um novo comando `RegisterExpectedIncome`. As receitas são recorrentes: valem para todo mês até o usuário removê-las (`RemoveExpectedIncome`). Quando uma entrada de valor parecido chega perto da data prevista (regra de G4), ela é marcada como recebida e sai de `pendingIncome`. O usuário também pode marcá-la como recebida à mão.
**Por quê:** a fórmula da descrição tem "Receitas", e o DailyLimit tem `pendingIncome`, mas nada no modelo informa esse valor. Pela decisão de modelagem, só entram receitas que ainda vão acontecer no mês. Deixar o cadastro dentro do Core evita criar um contexto novo.
**Alternativa:** pôr as receitas esperadas em Goals, ao lado das contas fixas. Seria simétrico, mas mudaria a linguagem do contexto.

**Mudado pelo SL1 (seção 32), pelo BC9 (seção 65) e pelo PD1 e PD2 (seção 66):** o salário pode ser cadastrado só com o nome da empresa, as receitas do mês que vem também contam, e cada receita só entra a partir do dia dela. A atrasada sai da conta até cair.

### D7. Excesso diluído [ABERTO]
**Decisão:** se o gasto de hoje passar do limite de hoje, o excesso é dividido **em partes iguais** pelos dias seguintes do mês, sem contar hoje. No último dia do mês não há para onde diluir: o excesso fica no dia e o mês seguinte já começa com o saldo menor.

### D8. Limite negativo [ABERTO]
**Decisão:** o cálculo guarda o valor real, mesmo negativo. A tela mostra **R$ 0,00** e um aviso com o tamanho do déficit.
**Por quê:** mostrar "você pode gastar −R$ 40" confunde; esconder o déficit seria desonesto.

### D9. Virada do mês [ABERTO]
**Decisão:** existe um DailyLimit por `YearMonth`, e só um. Na virada do mês, o DailyLimit novo é criado lendo (sem alterar) as FixedBills, as SavingsBoxes e as receitas esperadas, para montar `pendingFixedBills`, `pendingGoalContributions` e `pendingIncome`.
As receitas esperadas (D6) são **copiadas** do DailyLimit do mês anterior mais recente, todas como "a receber". Assim uma receita removida não volta no mês seguinte.
Não é preciso um evento para "zerar" as contas fixas: `FixedBillStatus` já tem `month`, e a falta de status para o mês novo quer dizer "a pagar".
**Complemento [ABERTO]:** o DailyLimit novo também herda do anterior os **últimos saldos conhecidos** das contas correntes, as faturas em aberto e a carteira. As contas fixas voltam a ser "a pagar" e os aportes "a fazer", com o mesmo valor do mês anterior, até o Goals informar outro. As marcas dos saques passam também, para que um saque desmarcado depois da virada saia da carteira (D17). Sem isso, no dia 1, até a próxima sincronização, o app mostraria limite zero. O DailyLimit novo é criado sob demanda, na primeira vez que o mês é usado (consulta ou evento), e o "anterior" é o mais recente dos últimos 12 meses.

### D10. O que dispara o recálculo [DESCRIÇÃO]
**Decisão:** o DailyLimit recalcula na virada do dia e em reação a `AccountBalanceUpdated`, `CardFetched` (D11), `SavingsBoxCreated`, `ContributionRecorded`, `MonthlyContributionRecalculated`, `FixedBillRegistered` e `FixedBillPaid`.
**Por quê:** a descrição de `DailyLimitCalculated` omite `SavingsBoxCreated` e `ContributionRecorded`, mas eles mudam os valores-base, e o diagrama e a lista de consumidores os incluem. Segui o diagrama e a decisão de modelagem ("sempre que mudam os valores-base").

**Completado pelo D17, pelo GW4 (seção 23) e pelo BC8 (seção 65):** também recalculam o limite `TransactionReclassified`, `SavingsBoxUpdated`, `SavingsBoxClosed`, `FixedBillUpdated`, `FixedBillRemoved` e `CardBillsUpdated`.

### D11. Fatura em aberto do cartão [MODELO]
**Decisão:** `Card` ganha o atributo `openBill: Money` (a fatura atual, vinda do Open Finance), e o payload de `CardFetched` passa a levá-lo. O DailyLimit passa a reagir a `CardFetched` (novo consumidor; a relação Ingestion → Daily Limit já existe no Context Map).
**Por quê:** sem isso, as compras no cartão não reduziriam o disponível até a fatura ser paga (D1).

**Completado pelo CB2 (seção 29):** a fatura em aberto é o limite usado menos as parcelas futuras.

### D12. Desvio de gasto por categoria [ABERTO]
**Decisão:** segue o invariante ao pé da letra. Há desvio quando o **total do mês até agora** numa categoria passa de **1,2 × a média histórica** dela.
- **Média histórica:** média dos totais mensais da categoria nos 3 meses anteriores ao mês do gasto. Um mês sem gasto conta como zero, mas só conta se for igual ou posterior ao primeiro mês em que a categoria apareceu. Assim, uma categoria nova não tem a média "diluída" por meses em que o app ainda não existia.
- **Sem nenhum mês anterior:** não há média, e não há desvio.
- **Um alerta por mês:** cada categoria gera no máximo um `SpendingDeviationDetected` por mês.
- **Só o mês atual gera alerta:** gastos de meses passados (por exemplo, o histórico trazido na primeira sincronização) entram no histórico e na média, mas não geram desvio. Sem isso, você abriria o app com uma pilha de alertas antigos.

**Por quê:** comparar com uma média proporcional ao dia do mês daria alarmes falsos logo no começo do mês.

### D13. Arredondamento do limite [ABERTO]
**Decisão:** todo limite de dia é arredondado **para baixo**, em centavos (em direção a −∞). Os centavos que sobram da divisão não são distribuídos.
**Por quê:** o app nunca mostra mais do que você realmente tem. O arredondamento padrão do `rust_decimal` (o "bancário") poderia arredondar para cima.

### D14. Gasto com data diferente de hoje [ABERTO]
**Decisão:** só um gasto **com data de hoje** reduz o limite de hoje e gera `ExpenseDeducted`.
- **Gasto de um dia anterior** que chegou atrasado: só é registrado, para a idempotência. O efeito dele já aparece no disponível pelo saldo (D1).
- **Gasto com data futura:** é ignorado até o dia chegar.

**Por quê:** o limite dos dias que passaram já não existe mais. Abater o gasto atrasado de novo hoje contaria duas vezes.

### D15. Idempotência e ordem dos eventos no DailyLimit [ABERTO]
**Decisão:** o DailyLimit guarda os ids das transações e dos gastos em dinheiro já processados. Receber o mesmo evento de novo não muda nada.
Se `FixedBillPaid` ou `ContributionRecorded` chegar **antes** do `TransactionImported` da mesma transação, a transação fica marcada como "não é gasto" e nunca será abatida.

### D16. Carteira de dinheiro físico [ABERTO]
**Decisão:**
- Um saque (I3) soma à carteira, e um gasto em dinheiro físico subtrai dela.
- A carteira começa em zero. Um comando `AdjustWallet` deixa você informar o dinheiro que já tinha.
- A carteira pode ficar negativa, se você registrar um gasto em dinheiro sem saque correspondente. Nesse caso, o disponível cai, o que é o lado seguro.

---

### D17. Reação ao `TransactionReclassified` [MODELO, aprovado em 2026-12-17]
**DailyLimit:**
- Uma transação que **virou interna** deixa de ser gasto: sai dos gastos do dia e o limite é recalculado. Se virou saque, o valor vai para a carteira (D16).
- Uma transação que **deixou de ser interna** volta a ser gasto, se for uma saída de hoje ou de um dia futuro do mês (D14) e não for conta fixa nem aporte (D15). Se era saque, o valor sai da carteira antes.
- Uma entrada que deixou de ser interna **não** é comparada com as receitas esperadas (G4). O saldo já mostra o dinheiro, e você pode marcar a receita à mão.
- Uma entrada reconhecida como receita esperada que depois virou interna deixa a receita marcada como recebida. É o lado seguro: o limite fica mais baixo até a receita de verdade aumentar o saldo. Não há comando para desmarcá-la.

**SpendingCategory:**
- Uma transação que virou interna sai do total do mês da categoria. Uma transação que deixou de ser interna entra, e pode gerar desvio, se for do mês atual (D12).
- **Um alerta de desvio já emitido não é desfeito.** Ele fica registrado, e o próximo cálculo já usa o total corrigido.

**Nos dois:**
- O `TransactionReclassified` traz data, valor e categoria e é tratado como a versão mais nova da transação.
- Se ele chegar **antes** do `TransactionImported` (por retentativa), a transação é registrada com as marcas novas, e o `TransactionImported` que chegar depois é ignorado.
- A mesma reclassificação recebida duas vezes muda o estado uma vez só.
- Uma transação de outro mês não muda o DailyLimit do mês atual.

**Ordem de entrega:** cada reclassificação é tratada como o estado mais novo da transação. Por isso, o despachante de eventos (E2) entrega a cada consumidor na ordem da fila e, quando uma reação falha, a refaz antes de passar para o evento seguinte, sem pular. Se duas reclassificações da mesma transação chegassem fora de ordem, a mais velha prevaleceria.

## 2. Ingestion

### I1. Sincronização com o Open Finance [MODELO]
**Decisão:** um novo comando `SyncOpenFinance` em Ingestion. Ele roda ao abrir o app, a cada 6 horas com o app aberto e pelo botão "Atualizar". Uma sincronização busca contas, cartões, transações e posições e só publica os eventos no fim (D2). Se falhar, nada é publicado pela metade, e a próxima tentativa refaz a busca.
**Por quê:** o modelo fala em "busca automática", mas não tem comando nem agenda.

**Revisão na implementação (2026-12-17) [ABERTO]:** "nada é publicado pela metade" exigiria gravar todos os Aggregates de uma vez, e o `AGENTS.md` manda alterar **um Aggregate por transação**. Por isso:
- cada Aggregate é gravado na sua própria transação, com os seus eventos indo para uma **outbox única e ordenada** de Ingestion;
- a gravação segue a ordem do D2: transações (da mais antiga para a mais nova), depois contas, cartões e posições;
- se a sincronização falhar no meio, o que já foi gravado fica (são fatos verdadeiros), e a próxima sincronização completa o resto. Ela pode repetir sem efeito duplicado: deduplicação por hash e "só publica se mudou";
- um item inválido vindo da fonte é descartado e contado no relatório da sincronização, sem travar o resto.

### I2. Quais contas entram no saldo [MODELO]
**Decisão:** `Account` ganha o atributo `type`: corrente, poupança, investimento ou outra. Só as contas correntes entram no disponível (D1).
**Por quê:** se a conta da caixinha contasse como saldo, o dinheiro guardado voltaria ao limite diário.

### I3. Transferência interna [ABERTO]
**Decisão:** uma transação é marcada como transferência interna quando é:
- uma saída com uma entrada de mesmo valor em **outra conta do usuário**, até 2 dias depois;
- um **pagamento de fatura de cartão** próprio;
- um **saque** (o dinheiro vai para a carteira; ver D1);
- uma transferência para conta ou caixinha do usuário.

O usuário pode corrigir a marcação à mão pelo comando `CorrectInternalTransfer`, que ainda não tem botão na tela (RV2).

**Regras exatas (implementação) [ABERTO]:**
- **Par entre contas próprias:** uma saída numa conta e uma entrada de **mesmo valor** em **outra** conta do usuário, com datas a até 2 dias uma da outra. Se houver mais de um candidato, vale o de data mais próxima; havendo empate, nenhum é marcado (o lado seguro: a saída conta como gasto). **O par só vale se cada lado for o melhor candidato do outro**, para que um empate visto de qualquer um dos lados não marque nada, seja qual for a ordem de processamento. Uma transação já gravada forma par com no máximo uma. Se o outro lado já tinha sido importado antes, ele é reclassificado (ver abaixo).
- **Pagamento de fatura:** saída de conta cuja categoria é "Credit card payment" (ou "Pagamento de fatura"), ou cuja descrição contém "FATURA" junto de "PAG" ou "PGTO".
- **Entrada no cartão:** toda entrada num cartão (pagamento da fatura recebido ou estorno) é marcada como interna. Isso não muda o limite: o estorno já aparece na fatura em aberto (D1).
- **Saque:** **saída** com categoria "Cash withdrawal" (ou "Saque") ou descrição contendo "SAQUE". Fica marcada como interna **e** como saque (`is_cash_withdrawal`), para ir para a carteira (D16). Uma entrada com "SAQUE" (por exemplo, "ESTORNO SAQUE") não é saque: o dinheiro volta para a conta, não para a carteira.
- **Aplicação e resgate:** categoria "Investments" (ou "Investimentos") ou descrição contendo "APLICACAO", "APLICAÇÃO" ou "RESGATE". O dinheiro deixa de estar disponível (D1), mas não é gasto.
- **Contraparte informada pela fonte:** se o Pluggy informar que a contraparte é o próprio usuário (mesmo CPF), isso decide que é interna; se informar que é outra pessoa, nunca há par, nem numa sincronização futura. Para isso, `Transaction` guarda o que a fonte disse (`counterpartyIsSelf`) [MODELO]. A regra do par por valor e data só vale quando a fonte não informa, porque ela pode errar (um Pix de R$ 50 de um amigo no mesmo dia de uma compra de R$ 50 em outra conta).
- A comparação ignora maiúsculas, acentos e espaços extras.

**Correção e reclassificação [MODELO]:** o novo comando `CorrectInternalTransfer` e a reclassificação de um par já importado levantam o novo evento `TransactionReclassified`. O DailyLimit e o SpendingCategory reagem a ele (D17).

**Campo `is_cash_withdrawal` [MODELO, complemento de D16]:** `Transaction` e o payload de `TransactionImported` ganham `isCashWithdrawal`, que o DailyLimit já usa.

**Mudado pelo RV1 e pelo RV2 (seção 56):** a compra e a venda de renda variável também são transferência interna, e a regra é conferida de novo nas transações já importadas.

### I4. Hash de deduplicação [RISCO]
**Decisão:** sigo o invariante: hash = data + valor + descrição, normalizados (data em ISO, valor em centavos com sinal, descrição sem espaços extras e em maiúsculas).
**Risco:** duas compras legítimas iguais no mesmo dia (dois cafés de R$ 6,00) viram uma só.
**Sugestão:** incluir no hash o `accountId` ou o `cardId`, ou usar o id da transação que o próprio Open Finance fornece. Isso muda o invariante.
**Situação:** **não aprovada** (2026-12-17). O hash fica como no invariante. Se você quiser essa mudança, me avise.
**Formato exato [ABERTO]:** `AAAA-MM-DD|valor|DESCRIÇÃO`. O valor tem sinal e exatamente 2 casas decimais (`-50.00`). A descrição perde espaços nas pontas, tem espaços repetidos reduzidos a um e fica em maiúsculas. Não uso uma função criptográfica: o hash só identifica duplicatas dentro do seu computador, e o texto legível evita uma dependência a mais. A descrição vem por último, então um "|" dentro dela não cria ambiguidade.
**Duplicata dentro da mesma sincronização:** se duas transações com o mesmo hash chegarem juntas, só a primeira é registrada (é o invariante; ver o risco acima).

### I4b. Sinal dos valores [DECIDIDO PELO USUÁRIO]
**Decisão:** no domínio, **saída é negativa e entrada é positiva**, inclusive no cartão de crédito (uma compra no cartão é negativa). O adaptador do Pluggy converte as convenções de cada tipo de conta para essa regra antes de entregar ao domínio.

### I5. Moeda [ABERTO]
**Decisão:** só BRL. `Money` recusa somar valores de moedas diferentes. Compras no exterior usam o valor em BRL que o Open Finance informa.

### I6. Categoria [ABERTO]
**Decisão:** a categoria das transações é a que o Open Finance traz. Para gastos em dinheiro, o usuário escolhe na mesma lista. Transação sem categoria cai em "Outros". Um SpendingCategory é criado no primeiro gasto daquela categoria.

**Mudado pelo TC1 (seção 57), pelo RN1 (seção 58) e pelo NC1 (seção 60):** o usuário pode trocar a categoria de um gasto, criar uma regra por nome e criar uma categoria nova.

### I7. Posição de investimento que sumiu [ABERTO]
**Decisão:** quando uma posição não vem mais na sincronização (foi vendida), Ingestion publica `InvestmentPositionUpdated` com valor zero, e Wealth remove posições zeradas. Nenhum evento novo. **Mudado pelo CX1 (seção 33):** só depois de faltar em 3 dias diferentes.
**Só publica se mudou:** conta, cartão e posição só levantam evento quando são novos ou quando algum valor mudou. Uma posição zerada não é zerada de novo a cada sincronização.
**Proteção do patrimônio** (veja também o risco PL6, de ativos que o conector não cobre):
- A fonte informa as posições como "lista completa" ou "não buscadas". Se a busca de investimentos falhar ou não for feita, nada é zerado. Sem essa distinção, uma falha só nessa busca zeraria todo o patrimônio.
- Uma posição que veio da fonte, mas com dados inválidos, é descartada e contada, mas **não** é tratada como sumida.

### I9. Gasto em dinheiro físico [ABERTO]
**Decisão:** `RecordCashExpense` recusa valor ≤ 0, data no futuro (depois de hoje, data local), e descrição ou categoria vazias, longas demais ou com caracteres de controle. O id do gasto vem da tela, um por envio do formulário. Assim, o mesmo envio repetido (clique duplo) não cria dois gastos, enquanto dois registros iguais feitos de propósito continuam valendo, cada um com o seu id.

### I8. Acesso ao Open Finance: Meu Pluggy [DECIDIDO PELO USUÁRIO]
**Decisão:** o acesso é feito pelo **Meu Pluggy**. Você conecta suas contas no Meu Pluggy e o app lê os dados pela API da Pluggy. A "credencial do Open Finance" (`CredentialProvider` = Open Finance) passa a ser o **Client ID e o Client Secret da Pluggy**, guardados no Keychain. Ingestion troca esse par por um token de acesso de curta duração a cada sincronização e não guarda o token.
**Conferido na implementação (2026-12-20):** as chaves e o id de cada conexão vêm da tela "Acesso à API" do Meu Pluggy; ver PL1 e PL2.

---

## 3. Goals

### G1. Aporte mensal: bordas da fórmula [ABERTO]
**Decisão:**
- Meses restantes = meses do mês atual até o mês do prazo, **contando os dois**. Prazo no mês atual = 1 mês.
- Prazo vencido → aporte = 0, e a caixinha aparece como "prazo vencido" até o usuário definir um novo prazo.
- Valor guardado ≥ meta → aporte = 0, caixinha concluída.
- Arredondamento para cima, em centavos.
- Uma caixinha criada no meio do mês já tem aporte nesse mês.

**Por quê:** reservar a meta inteira de uma vez quando o prazo vence derrubaria o limite diário de uma hora para outra.

### G2. Valor guardado, rendimentos e resgates [DECIDIDO PELO USUÁRIO + MODELO]
**Decisão:** a caixinha acompanha rendimentos e resgates. Para isso, a SavingsBox pode ser **vinculada** (por id) a uma Account ou a uma InvestmentPosition vinda do Pluggy, onde o dinheiro dela fica de fato:
- **Caixinha vinculada:** `savedAmount` = saldo atual do item vinculado. Rendimentos e resgates aparecem sozinhos no saldo. A SavingsBox passa a reagir a `AccountBalanceUpdated` e `InvestmentPositionUpdated` do item vinculado e levanta o novo evento `SavingsBoxBalanceUpdated`, com a diferença classificada:
  - **aporte:** se casar com um `ContributionRecorded`;
  - **resgate:** se casar com uma entrada reconhecida na conta corrente (regra de G4);
  - **rendimento:** o restante.
- **Caixinha sem vínculo:** `savedAmount` = valor inicial + aportes − resgates reconhecidos por transação (palavra-chave, G4) + rendimentos informados à mão pelo usuário (novo comando `RecordSavingsBoxYield`).

**Efeitos:**
- O dinheiro resgatado entra na conta corrente e aumenta o disponível (D1). Isso é correto: o dinheiro voltou para o dia a dia.
- O aporte mensal sobe na virada do mês, porque ficou faltando mais para a meta (G1).
- Um resgate **não** desfaz o cumprimento do aporte do mês (G3), que conta só os aportes.

**Mudança no modelo:** novos atributos em `SavingsBox` (`linkedAccountId` ou `linkedInvestmentPositionId`, opcionais), o Value Object `SavingsBoxMovement` (tipo aporte, resgate ou rendimento, mais o valor e o mês), o evento `SavingsBoxBalanceUpdated`, o comando `RecordSavingsBoxYield` e dois consumidores novos. A relação Ingestion → Goals já existe.

**Mudado pelo SL5 (seção 32) e pelo CX7 e CX8 (seção 34):** só conta o aporte feito depois da criação da caixinha, e a caixinha do banco segue um `SavingsGroup`, e não uma conta ou posição.

### G3. Quando o aporte do mês está cumprido [ABERTO]
**Decisão:** quando a soma dos aportes reconhecidos no mês é ≥ `monthlyContribution`. Aportes parciais somam.

### G4. Como reconhecer pagamentos, aportes e receitas [ABERTO]
**Decisão:** a transação é ligada a uma FixedBill, a uma SavingsBox ou a uma receita esperada (D6) quando:
- a descrição contém a **palavra-chave** que o usuário definiu no cadastro (por exemplo, "ALUGUEL" ou "CAIXINHA VIAGEM"); **ou**
- o valor fica dentro de ±5% do esperado **e** a data fica a até 5 dias do dia previsto.

Cada item é ligado a no máximo uma transação por mês: a primeira que bater. Quando há empate, nada é ligado sozinho: o app pede para o usuário escolher.
**Mudança pequena:** FixedBill e SavingsBox ganham o atributo opcional `matchKeyword`. [MODELO]

**Mudado pelo IR1 (seção 30), pelo SL5 (seção 32) e pelo CP3 (seção 45):** nas receitas, o empate é desfeito pelo dia mais próximo, e a palavra-chave também casa com o nome de quem pagou. Um aporte só vale depois da criação da caixinha.

### G5. Atraso de conta e de aporte [MODELO]
**Decisão:** dois eventos novos, disparados pela virada do dia:
- `FixedBillOverdue` (FixedBill): a conta não está paga 2 dias depois do `dueDay`. A tolerância cobre o atraso de compensação.
- `ContributionMissed` (SavingsBox): o aporte do mês não está cumprido até o **dia do aporte**, um novo atributo opcional `contributionDay`.

**Dia do aporte [DECIDIDO PELO USUÁRIO]:** o padrão é **dia 10**, configurável na tela de ajustes do app. Cada caixinha também pode ter o seu próprio dia; sem um dia próprio, vale o padrão dos ajustes. Mudar o padrão vale do mês atual em diante e não gera falha para trás.

O Avatar reage aos dois (a relação Goals → Avatar já existe no Context Map).
**Por quê:** sem eventos de falha, o Avatar nunca chegaria a "atenção" ou "mal" pelo lado das metas e contas.
**Dia 10:** dá tempo de o salário cair (até o 5º dia útil). Se o aporte vencesse só no fim do mês, a falha quase nunca apareceria.

### G6. Sugestão de contas fixas [DESCRIÇÃO]
**Decisão:** o app sugere uma conta fixa quando uma saída de valor parecido (±10%) e descrição parecida aparece em pelo menos 3 meses seguidos, perto do mesmo dia (±5 dias). A sugestão só aparece na tela. Ela só vira FixedBill quando o usuário a cadastra (`RegisterFixedBill`), como diz o invariante.

### G7. Edição e exclusão [MODELO]
**Decisão:** novos comandos `UpdateSavingsBox`, `CloseSavingsBox`, `UpdateFixedBill` e `RemoveFixedBill`. O DailyLimit reage aos eventos que eles levantam e recalcula.
**Por quê:** sem eles, um erro de digitação no cadastro não teria correção.

### G8. Crate `goals` [ABERTO]
**Decisão:** o contexto vira o crate `goals`, de domínio puro, como o `daily-limit`: sem relógio, banco, rede ou cofre, com "hoje" e "agora" recebidos como parâmetro. `Money`, `YearMonth` e os ids são do próprio Goals, mesmo com o mesmo nome dos do Daily Limit. O `AGENTS.md` proíbe unificar termos de contextos diferentes.

### G9. Eventos dos comandos de edição (G7) [ABERTO]
**Decisão:** o G7 criou os comandos, mas não deu nome aos eventos. Ficam:
- `SavingsBoxUpdated` (id, aporte mensal novo);
- `SavingsBoxClosed` (id);
- `FixedBillUpdated` (id, valor, dia);
- `FixedBillRemoved` (id).

O Daily Limit reage a eles no PR 2. Uma caixinha encerrada ou uma conta removida não é apagada: fica marcada, sai das listas e não reage mais a transações. Assim, um evento atrasado não a recria.

### G10. Base do aporte do mês [ABERTO]
**Decisão:** o aporte do mês é calculado sobre o valor guardado **no começo do mês**: o guardado menos os movimentos do próprio mês. O aporte fica fixo durante o mês. Editar a meta ou o prazo recalcula sobre a mesma base.
**Por quê:** o invariante manda recalcular "a cada mês". Se cada aporte feito diminuísse o aporte do mesmo mês, a soma nunca chegaria a ele, e o mês nunca ficaria cumprido (G3).

**Mudado pelo CO1 (seção 59):** se a caixinha conclui no meio do mês, o aporte que falta vai a zero.

### G11. Regras de criação e edição da caixinha [ABERTO]
**Decisão:**
- **Meta:** maior que zero.
- **Prazo:** obrigatório, e não pode ser de um mês anterior ao atual.
- **Valor inicial:** zero ou mais. Um valor inicial que já cobre a meta cria a caixinha concluída.
- **Nome:** de 1 a 200 caracteres, sem caractere de controle.
- **Dia do aporte, se houver:** de 1 a 31. A palavra-chave segue a mesma regra das receitas: até 64 caracteres, guardada em maiúsculas.
- **Situação:** em andamento, cumprida no mês (G3), prazo vencido (G1), concluída (meta atingida) ou encerrada.

### G12. Aportes parciais (G3) e uma ligação por mês (G4) [ABERTO]
**Contradição:** o G3 soma aportes parciais, o que pede várias transações no mês. O G4 diz que cada item é ligado a no máximo uma transação por mês.
**Decisão:**
- **Conta fixa:** no máximo uma transação de pagamento por mês, como diz o G4.
- **Caixinha:** a ligação por **valor e data** vale uma vez por mês, como diz o G4. Já a ligação pela **palavra-chave** pode acontecer várias vezes no mês, e esses aportes somam (G3). Quem quer aportar em partes usa a palavra-chave.

Nos dois casos, a mesma transação nunca conta duas vezes.

### G13. Detalhes do reconhecimento (G4) [ABERTO]
**Decisão:**
- **Aporte e pagamento de conta fixa:** só saídas, e o valor é comparado em absoluto. A transferência para a caixinha costuma vir marcada como transferência interna (I3), e mesmo assim conta como aporte.
- **Resgate de caixinha sem vínculo (G2):** só entrada com a palavra-chave da caixinha. Sem palavra-chave, nenhum resgate é reconhecido sozinho.
- **Palavra-chave antes de valor e data:** se algum item bate pela palavra-chave, só esses itens são candidatos.
- **Valor esperado:** o valor da conta, ou o aporte do mês da caixinha. Com aporte zero, a caixinha só é reconhecida pela palavra-chave.
- **Data:** a distância em dias até o dia previsto no mês da transação. Um dia previsto maior que o último dia do mês vira o último dia. O dia previsto da caixinha é o dia do aporte dela ou o padrão dos ajustes (G5), que o app informa.
- **Itens fora:** um item já ligado no mês (pela regra do G12), uma conta removida ou uma caixinha encerrada não são candidatos.
- **Empate** entre dois ou mais candidatos: nada é ligado. O resultado traz os candidatos, e o app pede para você escolher (PR 3).
- **Mês:** a transação conta para o mês da data dela.

### G14. Rendimento informado à mão (G2) [ABERTO]
**Decisão:** `RecordSavingsBoxYield` aceita um valor positivo (rendimento) ou negativo (perda), diferente de zero, desde que o guardado não fique negativo. O comando levanta `SavingsBoxBalanceUpdated`, com o movimento do tipo rendimento. Um resgate reconhecido também levanta esse evento, com o tipo resgate.

### G15. Conta fixa paga sem transação [ABERTO]
**Decisão:** por enquanto, uma conta fixa só fica paga quando uma transação é reconhecida (pela regra do G4 ou pela sua escolha num empate), como diz o modelo. Uma conta paga em dinheiro não tem caminho próprio neste passo. Se fizer falta, ele será proposto como mudança de modelo.

### G16. Mês do aporte no `ContributionRecorded` [MODELO, aprovado pelo usuário em 2026-12-20]
**Mudança:** o payload de `ContributionRecorded` ganha `month: YearMonth`, o mês da transação do aporte. O Daily Limit só desconta do aporte a fazer os aportes do próprio mês. Um aporte de outro mês, chegado por exemplo numa sincronização atrasada, não mexe no limite de hoje.
**Por quê:** sem o mês, um aporte de novembro importado em dezembro diminuiria o que falta aportar em dezembro, e o limite ficaria maior do que deveria. O `FixedBillPaid` já leva o mês, em `monthStatus`.

---

## 4. Avatar

### A1. Cumprimento do limite do dia [MODELO]
**Decisão:** o Avatar passa a reagir também a `DailyLimitCalculated`. A cada evento, ele recalcula `dailyLimitMet` a partir do dia de hoje no payload (gasto ≤ limite). Na virada do dia, `dailyLimitMet` volta a ser verdadeiro.
**Por quê:** sem isso, o "limite estourado" de ontem ficaria para sempre.

### A2. Cumprimento das metas e contas [ABERTO]
**Decisão:** o Avatar guarda o conjunto de **pendências do mês** (ids de FixedBills atrasadas e de SavingsBoxes com aporte perdido). `goalsAndBillsMet` é verdadeiro quando esse conjunto está vazio:
- `FixedBillOverdue` e `ContributionMissed` adicionam uma pendência;
- `FixedBillPaid` e `ContributionRecorded` removem a pendência correspondente.

A reação é idempotente. Na virada do mês, o conjunto é zerado.

### A3. Cores [ABERTO]
**Decisão:** bem = verde, atenção = amarelo, mal = vermelho. A forma também muda (não só a cor), para quem tem daltonismo.

### A4. Visual [ABERTO]
**Decisão:** um personagem **original**, uma "gota" maleável que muda de forma e de expressão, inspirado na ideia de um avatar que se transforma. Não copio a arte nem o nome do Ditto, que é um personagem da Nintendo.

---

## 5. Wealth and Retirement

### W1. O que entra no patrimônio [DECIDIDO PELO USUÁRIO]
**Decisão:** o patrimônio é **apenas investimentos**: a soma das posições de investimento e de ações, como diz o invariante. O saldo das contas e as faturas não entram.
**Caixinhas:** uma caixinha cujo dinheiro está numa InvestmentPosition (por exemplo, um CDB de liquidez diária) entra no patrimônio, porque é um investimento de fato. Não há contagem dupla: o patrimônio e as caixinhas nunca são somados entre si.

### W2. Questionário de aposentadoria [ABERTO]
**Decisão:** as perguntas são: idade atual, idade em que quer se aposentar, renda mensal desejada (em reais de hoje), aporte mensal planejado, rentabilidade real anual esperada e taxa de retirada.
- `targetAmount` = renda mensal desejada × 12 ÷ taxa de retirada.
- `monthlyWithdrawal` = `targetAmount` × taxa de retirada ÷ 12.
- A projeção por juros compostos parte do patrimônio atual (lido de Wealth, sem alterá-lo) mais os aportes, até a idade de aposentadoria, e diz se o valor-alvo é alcançado.

**Validação:** a taxa de retirada tem de ser > 0 e ≤ 100. Zero dividiria por zero, embora o VO diga "entre 0 e 100".

---

## 6. On-Demand AI

### CA1. Falha na chamada ao Claude [MODELO]
**Decisão:** novo evento `AnalysisFailed`. O AnalysisRequest passa a ter três estados: solicitado → respondido | falhou. A falha não é refeita sozinha, porque a chamada custa dinheiro e precisa de um clique. O usuário refaz criando um pedido novo.

**Sem efeito desde o IA1 (seção 22):** o evento não existe. Na conversa, uma pergunta que falha não é gravada (CC2, seção 64).

### CA2. Fronteira de consistência [DESCRIÇÃO]
**Decisão:** o pedido é gravado numa transação (`AnalysisRequested`) e a resposta em outra (`AnalysisAnswered` ou `AnalysisFailed`).
**Por quê:** a fronteira diz "pedido e resposta na mesma transação", mas há uma chamada externa no meio. Segurar uma transação aberta durante a chamada não é viável. Esta é uma contradição interna do modelo, e a resolvo assim.

**Mudado pelo IA1 (seção 22) e pelo CC2 (seção 64):** no pedido à mão, a resposta é colada pelo usuário; na conversa, só a pergunta já respondida é gravada.

### CA3. O que é "agregado e anonimizado" [ABERTO]
**Decisão:**
- **Pode ser enviado:** totais e percentuais por categoria, valores arredondados para a centena, metas e prazos das caixinhas (sem nomes), respostas numéricas do questionário e tickers das ações (são informação pública).
- **Nunca é enviado:** nomes de conta, banco ou instituição, descrições de transações, nomes de caixinhas ou de contas fixas, quantidade de ações combinada com o valor, nem qualquer id.

Antes de enviar, o app mostra ao usuário **exatamente** o que vai ser enviado.

**Mudado pelo AI1 a AI4 (seção 40) e pelo CC3 (seção 64):** os valores vão em reais inteiros, e não em centenas. Só saem os nomes de categoria conhecidos.

### CA4. Modelo do Claude [ABERTO]
**Decisão:** configurável na tela de ajustes. Padrão: o modelo mais recente e capaz da família Claude 5 disponível para a chave do usuário.

**Mudado pelo CC1 (seção 64):** não há ajuste na tela. O app usa o Sonnet, com a conta do Claude Code.

---

## 7. Credentials

### C1. Uma credencial por provedor [ABERTO]
**Decisão:** existe no máximo uma Credential por `CredentialProvider`. Um novo `ConfigureCredential` para o mesmo provedor **substitui** a anterior.

### C2. Remover credencial [MODELO]
**Decisão:** novo comando `RemoveCredential`, que apaga o segredo do Keychain e a Credential.

### C3. O segredo nunca sai do cofre [ABERTO]
**Logs:** tipos do domínio (Aggregates, eventos, `Money`) **nunca** vão para log com `{:?}`, porque mostram saldos e valores. Os eventos de entrada escondem valor e descrição no `Debug`, mas isso é só uma segunda barreira, não a proteção. Os logs registram ids e tipos de erro, nunca valores.
**Decisão:** o segredo nunca vai para log, banco, mensagem de erro ou payload de evento. `GetSecret` é a única porta de leitura. Nos testes, o Keychain é trocado por uma implementação falsa (Ports & Adapters).

---

## 8. Concorrência e eventos

### E1. Testes com duas chamadas simultâneas [ABERTO]
Regra de unicidade ou de limite com teste de concorrência (exigência do `AGENTS.md`):
- não registrar duas Transactions com o mesmo hash;
- um único DailyLimit por `YearMonth`;
- uma única Credential por provedor;
- um único Avatar e um único Wealth;
- um aporte (`Contribution`) por `transactionId`;
- uma única ligação por item e por mês (G4).

### E2. Propagação dos eventos [ABERTO]
**Decisão:** in-process, com uma **outbox** no banco local. O evento é gravado na mesma transação do Aggregate e entregue depois. Se a entrega falhar, ela é refeita. Cada reação guarda os ids dos eventos já processados (idempotência). Uma recusa por regra é registrada e não é refeita.
**Por quê:** é um app desktop de um só usuário; mensageria externa seria exagero.
**Como funciona (crate `app`) [ABERTO]:**
- Cada evento da outbox tem um número de sequência, e cada consumidor (DailyLimit, SpendingCategory) guarda um cursor: o próximo número a receber. A entrega segue a ordem da fila (ver D17).
- **Falha técnica** (repositório indisponível): a reação é refeita na próxima entrega, e o consumidor não recebe nenhum evento posterior antes dela. Os outros consumidores seguem.
- **Conflito de versão:** a reação relê o Aggregate e refaz o comando, até 5 vezes; depois, conta como falha técnica.
- **Recusa por regra** (moeda inválida, valor fora da regra): é registrada com o número do evento e o motivo, sem dados financeiros, e o cursor avança. Não é refeita.
- Há um só despachante por processo; duas entregas simultâneas são feitas uma depois da outra, e cada evento é aplicado uma vez.
- Todos os eventos vão para o DailyLimit do **mês de hoje** (a data local). O próprio DailyLimit ignora o que não é do mês (D14, D17).
- **SpendingCategory:** a categoria é criada na primeira saída que conta como gasto nela; uma transação interna ou uma entrada não cria categoria.

### E3. Vagas e contagens seguradas [ABERTO]
O modelo não tem Aggregate que segure vaga ou contagem para outro, então a regra de devolução do `AGENTS.md` não se aplica. Se isso mudar, ela volta a valer.

---

## 9. Resumo: mudanças de modelo

**Aprovadas pelo usuário em 2026-12-17**, exceto I4 (não aprovada; o hash segue o invariante).

| # | Contexto | Mudança |
|---|---|---|
| D5 | Goals → Daily Limit | `FixedBillPaid` ganha `transactionId`; o DailyLimit desfaz o abatimento ao reconhecer conta fixa ou aporte |
| D6 | Daily Limit | Receitas esperadas no DailyLimit: comandos `RegisterExpectedIncome` e `RemoveExpectedIncome` |
| D11 | Ingestion → Daily Limit | `Card.openBill`; `CardFetched` leva a fatura; o DailyLimit passa a consumir `CardFetched` |
| I1 | Ingestion | Comando `SyncOpenFinance` |
| I2 | Ingestion | `Account.type` |
| ~~I4~~ | Ingestion | ~~incluir conta ou cartão no hash~~ (não aprovada) |
| G4 | Goals | `matchKeyword` em FixedBill e SavingsBox |
| G5 | Goals → Avatar | Eventos `FixedBillOverdue` e `ContributionMissed`; `SavingsBox.contributionDay` |
| G7 | Goals | Comandos de edição e exclusão de caixinha e conta fixa |
| A1 | Daily Limit → Avatar | O Avatar consome `DailyLimitCalculated` |
| G2 | Ingestion → Goals | Vínculo da SavingsBox a Account ou InvestmentPosition; `SavingsBoxMovement`; evento `SavingsBoxBalanceUpdated`; comando `RecordSavingsBoxYield`; SavingsBox consome `AccountBalanceUpdated` e `InvestmentPositionUpdated` |
| ~~CA1~~ | On-Demand AI | ~~Evento `AnalysisFailed`~~ (sem efeito: o IA1 tirou a chamada à API, e não há falha de chamada) |
| C2 | Credentials | Comando `RemoveCredential` |

**Aprovadas pelo usuário em 2026-12-17** (merge do PR #1 e confirmação em seguida):

| # | Contexto | Mudança |
|---|---|---|
| I3 | Ingestion | `isCashWithdrawal` em `Transaction` e em `TransactionImported` (complemento de D16) |
| I3 | Ingestion | Comando `CorrectInternalTransfer` e evento `TransactionReclassified`. O payload leva `date`, `amount` e `category`, além das marcas, para os consumidores não precisarem guardar cópias das transações (D17) |
| I3 | Ingestion | `Transaction.counterpartyIsSelf`: o que a fonte disse da contraparte, guardado para os pares futuros |
| D17 | Ingestion → Daily Limit | DailyLimit e SpendingCategory reagem a `TransactionReclassified` |

Nenhuma dessas mudanças cria relação nova no Context Map: todas usam relações que já existem.

## 10. Em aberto: decisões suas

- **Dois ou mais cartões com datas (OC4):** cada teto usa o espaço inteiro do mês, e os dois somados podem passar do orçamento. Adiado pelo usuário em 2026-12-28. Volta a valer quando houver um segundo cartão com datas.

### Já respondidas
- Agregador de Open Finance: **Meu Pluggy** (I8).
- Patrimônio: **apenas investimentos** (W1).
- Caixinhas: **acompanham rendimentos e resgates** (G2).
- Dia padrão do aporte: **dia 10, configurável no app** (G5).
- Stack: **Rust + Dioxus desktop** (S1).
- Mudanças de modelo da seção 9: **aprovadas** (2026-12-17), exceto I4.

---

## 11. Stack

### S1. Rust + Dioxus desktop [DECIDIDO PELO USUÁRIO]
**Decisão:** tudo em Rust, sem TypeScript. A interface usa **Dioxus** no modo desktop.

| Peça | Escolha |
|---|---|
| Interface | `dioxus` (desktop): componentes em RSX, estilo em CSS, avatar e gráficos em SVG |
| Dinheiro | `rust_decimal` |
| Banco local | `rusqlite` (SQLite), com a outbox de E2 |
| Cofre | `keyring` (Keychain, Credential Manager ou Secret Service/libsecret) |
| HTTP (Pluggy e Claude) | `ureq` (com `rustls`) + `serde`, porque não há SDK oficial em Rust; trocado de `reqwest` no PL5 |
| Datas | `time` |
| Testes | `cargo test` + `proptest` para as fórmulas |

**Por quê:** é o front Rust que mais facilita levar o app para a web depois. Os mesmos componentes compilam para WASM, e o modo fullstack do Dioxus junta servidor e cliente no mesmo projeto.

**Segredos:** no modo desktop, a lógica dos componentes roda no processo Rust; a webview só desenha a tela. Segredos e dados nunca passam por código JavaScript.

**Estrutura do workspace:**

```
crates/<contexto>/   domínio puro, um crate por Bounded Context; não depende de Dioxus, banco nem cofre
crates/adapters/     rusqlite, keyring, cliente Pluggy, cliente Claude, outbox
crates/app/          serviços de aplicação: a única porta que a interface usa
ui/                  Dioxus: só tela; chama crates/app, nunca os adaptadores
```

**Regra para manter aberta a ida para a web:** a interface nunca chama `keyring`, `rusqlite` nem HTTP diretamente; só os serviços de `crates/app`, com entrada e saída serializáveis (serde). Numa versão web, esses serviços viram as funções de servidor do Dioxus fullstack sem mudar a interface. A versão web contradiz o local-first da descrição e exigiria uma mudança de modelo; isso fica para quando chegar a hora.

**Mudado pelo CR1 (seção 43) e pelo CC1 (seção 64):** não há cliente HTTP nem chave do Claude. O `adapters` chama o programa `claude`. O `proptest` não é usado: as fórmulas têm testes comuns.

## 12. Persistência (banco local)

### P1. Snapshot e restauração no domínio [ABERTO]
**Decisão:**
- Cada Aggregate tem `snapshot()`, que o transforma só em dados, e `restore(snapshot)`, que o reconstrói passando pelas mesmas validações dos comandos. Um arquivo alterado à mão não cria um Aggregate inválido.
- O que pode ser recalculado (disponível, valores pendentes, limites dos dias, hash da transação) não é guardado. O **saldo-base do dia** é guardado: o D2 o mantém fixo quando entra um gasto, e recalculá-lo na leitura inflaria o limite.
- A serialização (`serde`) fica numa feature opcional dos crates de domínio. Ids, dinheiro, moeda e textos só são lidos pelos seus construtores, e campos desconhecidos são recusados. Valores decimais são guardados como texto, sem perder precisão.
- `set_version` passa a ser público: só os repositórios o chamam, depois de gravar.

### P2. SQLite criptografado [ABERTO]
**Decisão:**
- **SQLCipher** (`rusqlite` com OpenSSL embutido), chave aleatória de 256 bits passada **crua**, sem derivação. A chave é o primeiro comando depois de abrir o arquivo. Em seguida, o app exige que o SQLCipher responda (`cipher_version`): se não responder, o banco não abre, em vez de gravar sem criptografia.
- Chave errada ou arquivo corrompido dão um erro sem detalhes. A chave não tem `Debug` nem `Display`, e nenhum erro do SQLite que poderia conter a chave é repassado.
- Arquivo criado com permissão 0600 (só a usuária).
- **Uma conexão para o arquivo inteiro**, protegida por um Mutex, como o repositório em memória. O banco abre em modo exclusivo: **um segundo app aberto ao mesmo tempo recebe "banco em uso"** em vez de disputar a entrega dos eventos.

### P3. Tabelas [ABERTO]
**Decisão:**
- Uma tabela por Aggregate: id, versão, as colunas de busca (hash, data, mês, nome normalizado) e o estado em JSON.
- As regras de unicidade são restrições do banco: hash da transação, um DailyLimit por mês, uma categoria por nome. O nome normalizado é calculado no Rust, porque o SQLite só ignora maiúsculas em letras sem acento.
- Gravar é uma transação: `UPDATE ... WHERE id = ? AND version = ?` e os eventos na outbox. Se nenhuma linha mudou, a resposta é `NotFound` ou `Conflict`, conforme a linha exista ou não. A versão do objeto só muda depois do commit.
- Uma outbox para todos os contextos, com número de sequência crescente. O despachante lê os eventos de Ingestion "depois do último entregue"; os números podem ter buracos.
- Cursores e recusas do despachante ficam no banco. A recusa tem unicidade por consumidor e número do evento: se o app cair entre a reação e o avanço do cursor, o evento é reentregue (o domínio é idempotente) e a recusa não se repete.
- O formato das tabelas tem versão (`user_version`). Um banco novo recebe o formato atual; um banco de versão mais nova que o app é recusado.

### P4. Formato gravado e onde o banco é aberto [ABERTO]
**Decisão:**
- **Os snapshots e os eventos em JSON também são o formato do disco.** Qualquer mudança de campo num snapshot ou num evento exige aumentar a versão do formato (`user_version`) e escrever uma migração que reescreva as linhas já gravadas. Um teste fixa o formato 1 e falha se ele mudar sem isso.
- **Uma linha que não passa na restauração é falha técnica.** A entrega dos eventos para, e a consulta do limite responde "armazenamento indisponível", em vez de mostrar um limite errado.
- **Onde o banco é aberto:** `adapters::open_app(caminho, chave, relógio)` monta o `App` sobre o banco. O `app` não pode depender de `adapters` (é o contrário), por isso não existe `App::open`. Só o código de inicialização do executável chama `open_app`; os componentes da interface recebem um `App` pronto e nunca chamam os adaptadores (S1).

### P6. Persistência do Goals (formato 4) [ABERTO]
**Decisão:**
- **Tabelas:** a migração 4 cria `savings_boxes` e `fixed_bills`, com id, versão e estado em JSON, como as outras.
- **Leitura:** o estado volta pelo `restore` do Goals, que valida tudo de novo:
  - moeda BRL;
  - meta e valores;
  - textos e palavra-chave em maiúsculas;
  - dias de 1 a 31;
  - guardado não negativo;
  - nenhuma transação repetida entre aportes e resgates;
  - no máximo uma ligação por valor e data por mês (G12).
- **Eventos:** os eventos do Goals vão para a mesma outbox, com `context = goals`, na mesma transação do Aggregate. A limpeza da fila (P5) **não** apaga eventos do Goals pela regra dos 30 dias, porque eles têm consumidor (o Daily Limit) a partir do próximo PR. Lá, eles passam a sair quando forem entregues. **Atualizado no PR 3 (GW3):** eles saem quando todos os consumidores do Goals os receberam.
- **Empates do reconhecimento:** a tabela que guarda os empates à espera da sua escolha entra no próximo PR, junto com o código que a usa. Assim, nenhuma tabela fica sem uso.

## 13. Cofre do sistema e chave do banco

### K1. A chave do banco fica no cofre, mas não é uma Credential [ABERTO]
**Decisão:**
- Na primeira abertura, o app gera 256 bits com o gerador aleatório do sistema operacional, guarda a chave no cofre (Keychain, Credential Manager ou Secret Service) e só então cria o banco.
- Nas aberturas seguintes, a chave vem do cofre.
- **Banco existe e a chave não está no cofre:** o app não gera outra chave; pede o código de recuperação.
- **Chave no cofre e banco inexistente:** o app cria um banco novo com essa chave.
- **Sem cofre disponível:** o app não abre. A chave nunca é guardada num arquivo comum.
- **A chave do banco não é uma `Credential`:** o modelo diz que uma credencial é do Open Finance ou da API do Claude. A chave é infraestrutura de `adapters`, guardada pela mesma porta do cofre (`Keychain`).

**Mudado pelo CR1 (seção 43):** uma `Credential` é só do Open Finance. A chave do banco continua fora dela.

### K2. Código de recuperação [ABERTO]
**Decisão:**
- **Formato:** a chave em base32 de Crockford, 52 caracteres em grupos de 4, mais um caractere verificador (módulo 37 sobre os dígitos). O verificador pega qualquer caractere trocado e quaisquer dois vizinhos invertidos; os testes conferem todos os casos. Os 4 bits de sobra do último dígito têm de ser zero. Na leitura, maiúsculas e minúsculas são iguais, `I` e `L` valem `1`, `O` vale `0`, e hífens e espaços são ignorados.
- **Quando aparece:** o código é a própria chave em outra forma, então não é guardado em lugar nenhum além do cofre. O banco guarda só se ele já foi **confirmado**. Até a confirmação, o código volta a cada abertura: se o app cair antes de mostrá-lo, ele aparece na próxima vez, e o banco nunca fica sem código.
- **Recuperar:** o código só vai para o cofre depois de abrir o banco com sucesso, e conta como confirmado. Um código válido de outra chave dá "chave errada" e não toca no cofre.
- **Código novo:** a chave nova vai primeiro para uma vaga pendente do cofre; depois o banco é recifrado (`PRAGMA rekey`, com o WAL esvaziado antes e depois); só então a chave nova vira a atual e a vaga é apagada. Na abertura, se a chave atual não abre o banco, o app tenta a pendente e a promove. Depois que a vaga pendente é gravada, nenhum erro a apaga: se o rekey chegou a acontecer, ela é a única cópia da chave que abre o banco. Na próxima abertura, a chave que abrir o banco fica, e uma vaga pendente que sobrou de uma troca que não chegou ao rekey é descartada. O código novo fica sem confirmação e volta até ser confirmado; o antigo deixa de valer.
- **Chave errada no cofre:** se a chave do cofre (e a pendente, se houver) não abre o banco, o app pede o código, como quando a chave sumiu. Um valor no cofre que não tem 32 bytes conta como ausente. "Chave errada ou banco corrompido" fica para o código digitado que não abre o banco.
- **Arquivo vazio:** um arquivo de banco com 0 bytes conta como banco novo.

### K3. Quem abre o banco [ABERTO]
**Decisão:** `adapters::open_app(caminho, cofre, relógio)` e `recover_app` recebem o cofre como parâmetro. Só o código de inicialização do executável cria o cofre do sistema (`OsKeychain`) e usa o `LocalDatabase` devolvido, para mostrar e confirmar o código antes de entregar o `App` à interface. **Um nome de serviço por banco:** as vagas do cofre (`database/key`, `database/key-pending`, `credential/*`) valem para o nome de serviço do `OsKeychain`. O executável escolhe esse nome, e qualquer banco que não seja o de uso real (desenvolvimento, testes à mão) usa outro nome. Sem isso, abrir o outro banco apagaria os segredos das credenciais reais (C5), e um código novo nele sobrescreveria a chave do banco real. Os testes, inclusive no CI, usam um cofre falso; o teste do cofre real roda só à mão (`cargo test -p adapters -- --ignored`). O app usa o `keyring-core` e o cofre de cada sistema, como o `keyring` recomenda para apps. No Linux, o Secret Service é acessado pela `libdbus`, compilada junto (`vendored`), sem pacote de sistema. O caminho pelo `zbus` foi descartado porque três crates dele estão sem manutenção (RUSTSEC-2026-0370, 0371 e 0372) e a auditoria do CI recusa avisos.

### C4. Credentials: cofre e registro sem transação comum [ABERTO]
**Decisão:**
- **Ordem:** `ConfigureCredential` grava o segredo no cofre e depois registra a `Credential`. Se o registro falhar, o cofre volta a ter o que tinha antes: o segredo anterior, se havia, ou nada. A referência no cofre é fixa por provedor, então substituir uma credencial (C1) sobrescreve o segredo.
- **Remoção:** `RemoveCredential` apaga o registro e depois o segredo. Se o cofre falhar, o registro já não existe, e o segredo que sobrou é sobrescrito na próxima configuração.
- **Segredos:** Open Finance (Pluggy) é Client ID + Client Secret; Claude é a chave da API. Cada valor tem de 1 a 512 caracteres, sem espaços nem caracteres de controle.
- **Proteção do segredo:** ele não tem `Debug`, é apagado da memória ao sair e nunca vai para o banco, o evento ou o erro.
- **Formato do banco:** a tabela de credenciais é a versão 2 do formato (P4), com migração a partir da versão 1. A identidade da `Credential` é fixa por provedor (`credential-open-finance`, `credential-claude-api`), porque existe uma só por provedor (C1).
- **Interface:** recebe só se a credencial está configurada e desde quando. `GetSecret` existe no contexto, mas o `app` ainda não o expõe: o adaptador do Pluggy, no próximo passo, vai usá-lo.

**Mudado pelo CR1 (seção 43):** o provedor do Claude saiu, com a chave e a identidade dele.

## 14. Riscos dos passos 5 e 6

### K4. Uma cópia do app por banco, desde antes do cofre [ABERTO]
**Decisão:** `open_app` e `recover_app` pegam uma trava exclusiva no arquivo `<banco>.lock` (criado com permissão 0600) antes de ler o cofre, e a seguram enquanto o banco estiver aberto: a trava fica presa à conexão, então continua valendo mesmo depois que a inicialização descarta o controle do banco e entrega só o `App` à interface. Uma segunda cópia recebe "banco em uso" sem tocar no cofre, então duas cópias na primeira abertura não gravam duas chaves diferentes. A trava do SQLite (modo exclusivo, P2) continua valendo.

### P5. Limpeza da fila de eventos [ABERTO]
**Decisão:**
- **Eventos com consumidor (Ingestion):** depois de cada entrega, saem da fila os eventos que todos os consumidores já receberam (até o menor cursor). Um consumidor que nunca recebeu nada segura a fila inteira.
- **Eventos sem consumidor (Daily Limit, Spending Category, Credentials):** ficam 30 dias na fila e depois saem. Quando um desses contextos ganhar consumidor, passa a seguir a regra do cursor e o prazo é revisto.
- A numeração nunca é reaproveitada (`AUTOINCREMENT`), então um evento novo sempre vem depois do último entregue.
- **Consumidor novo:** como a fila é limpa, ela não serve para reconstruir o passado. Um consumidor que entrar depois (Goals ou Wealth nos eventos de Ingestion, Avatar nos do Daily Limit) começa do estado atual dos repositórios, não reprocessando a fila; entrar em `Consumer::ALL` com o cursor 0 só entrega o que ainda estiver nela.
- As recusas registradas ficam: elas são o histórico do que foi recusado.
- A limpeza é manutenção: se falhar, a entrega não para.
- **Formato 3:** a fila ganha a coluna `recorded_at` (UTC, gravada pelo banco). As linhas que já existiam recebem uma data antiga, então os eventos antigos sem consumidor saem na primeira limpeza.

**Mudado pelo GW3 (seção 23) e pelo AV4 (seção 27):** os eventos do Goals e do Daily Limit têm consumidores e seguem a regra do cursor. Os de `SpendingCategory`, sem consumidor, continuam saindo depois de 30 dias.

### C5. Segredo que sobrou no cofre [ABERTO]
**Decisão:** se `RemoveCredential` apagou o registro mas o cofre falhou, o segredo sobra no cofre. A cada abertura, o app apaga do cofre o segredo de todo provedor sem registro. A abertura é o único momento seguro: ninguém está configurando uma credencial ao mesmo tempo (K4). A limpeza depende de um nome de serviço do cofre por banco (K3). Os erros do cofre do sistema que trazem bytes têm esses bytes apagados da memória antes de serem descartados.

### K5. Requisitos da tela do código de recuperação [ABERTO]
**Decisão** (implementada no passo da interface):
- **Aviso:** "Guarde num gerenciador de senhas ou no papel. Quem tiver este código e o arquivo do banco lê seus dados. Sem ele e sem o cofre do sistema, os dados se perdem."
- **Confirmação:** para marcar como guardado, pede para redigitar 4 caracteres de posições sorteadas do código.
- **Área de transferência:** o código só vai para lá se você pedir.
- **Sem cópias:** o código não aparece em log, notificação ou captura automática.

## 15. Auditoria das dependências

### CI1. Avisos da auditoria [ABERTO]
**Decisão:**
- **Quando roda:** a auditoria (`cargo audit --deny warnings`) roda em cada PR, a cada merge na `main` e toda segunda-feira às 9h UTC, porque avisos novos aparecem mesmo sem mudança no código. É um check obrigatório: com aviso, nada é mesclado.
- **Aviso visível:** se a auditoria agendada falhar, o CI abre uma issue "Weekly security audit failed" no repositório, ou comenta na que já estiver aberta. Só esse job tem permissão de escrita, e só em issues.
- **O que fazer com um aviso:** primeiro, atualizar ou trocar a dependência, como na troca do `zbus` pelo `dbus` (K3).
- **Ignorar um aviso** só com o ok da dona do projeto. A exceção vai em `.cargo/audit.toml` (`[advisories] ignore = ["RUSTSEC-..."]`) e é registrada aqui, com o ID, o motivo, por que não houve alternativa e uma data para rever. Na data, a exceção sai ou é renovada com novo ok.
- **Exceções em vigor** (aprovadas pela dona do projeto em 2026-12-20, revisão em **2027-03-20** ou quando sair o Dioxus 0.8 estável, o que vier antes). Todas entram pelo Dioxus 0.7.10 (UI4), a última versão estável, e nenhuma tem versão corrigida que o Dioxus aceite. Nenhuma é vulnerabilidade:
  - `RUSTSEC-2025-0057` (`fxhash`, sem manutenção) e `RUSTSEC-2026-0097` (`rand` 0.7.3, "unsound" com um logger próprio): vêm do `kuchikiki`, que o `wry` só usa no Android. Estão no `Cargo.lock`, mas não são compilados no app.
  - `RUSTSEC-2024-0436` (`paste`, sem manutenção) e `RUSTSEC-2024-0370` (`proc-macro-error`, sem manutenção): macros que rodam só na compilação, pelo `image` e pelo `glib-macros`.
  - `RUSTSEC-2024-0429` (`glib` 0.18, "unsound" no `VariantStrIter`): os bindings do GTK3 que o Dioxus usa no Linux. O app não chama o `glib` diretamente.
  - `RUSTSEC-2026-0717` (`tao` 0.34.8, "unsound"; **aprovada em 2026-12-23**, com a mesma data de revisão): no Linux, sem Wayland e sem conseguir abrir a tela X11, o app pode fechar sozinho. O aviso não fala em exposição de dados. A correção está no `tao` 0.37.2, mas o Dioxus 0.7.10 só aceita o 0.34. O Dioxus 0.8 aceita o corrigido desde a alpha.3, ainda sem versão estável.
  - **Alternativas avaliadas:** trocar de biblioteca de interface mudaria o S1; o Dioxus 0.8 ainda é alfa.

## 16. Adaptador do Pluggy

Fonte: documentação pública da Pluggy, lida em 2026-12-20 (`docs.pluggy.ai`: autenticação, itens, contas, transações, investimentos, erros, limites e o guia do Meu Pluggy para uso pessoal).

### PL1. Conexões do Meu Pluggy [DECIDIDO PELO USUÁRIO]
**Decisão:**
- No Meu Pluggy, a API não deixa o app listar as conexões (`GET /v2/items` não pode ser ligado em contas de uso pessoal). Você informa o id de cada conexão (`itemId`), que o Meu Pluggy mostra em "Acesso à API".
- **Onde ficam:** no banco criptografado, na tabela `settings`, e não no cofre. O id não dá acesso a nada sem a credencial, e guardá-lo fora do segredo evita mudar o contexto Credentials (opção A, escolhida em 2026-12-20).
- **Validação:** cada id é um UUID; no máximo 20 conexões, sem repetição.
- **Remoção:** remover a credencial do Open Finance apaga também os ids das conexões.

### PL2. Como o app lê o Pluggy [ABERTO]
**Decisão:**
- Cada sincronização troca o Client ID e o Client Secret por uma chave de 2 horas (`POST /auth`). A chave fica só na memória, é apagada depois do uso e nunca aparece em erro ou log (I8).
- O app **não pede atualização** à Pluggy (`PATCH /items`): o Meu Pluggy atualiza as conexões sozinho a cada 24 horas.
- **Estado da conexão, conferido antes de qualquer leitura** (`GET /items/{id}`), porque uma autorização vencida devolve listas vazias, e uma lista vazia de investimentos zeraria o patrimônio (I7):
  - `UPDATED` com `SUCCESS`: lê tudo.
  - `UPDATED` com `PARTIAL_SUCCESS`: lê contas, cartões e transações, mas as posições não são tocadas.
  - `LOGIN_ERROR`, `WAITING_USER_INPUT`, `WAITING_USER_ACTION` ou conexão que não existe (404): para a sincronização inteira com o erro novo `ConnectionExpired` ("renove a conexão no Meu Pluggy"). A autorização do Meu Pluggy dura 1 ano.
  - Qualquer outro estado (`UPDATING`, `OUTDATED`...): tenta de novo na próxima sincronização.
- **Investimentos:** a lista só é completa (I7) quando todas as páginas de todas as conexões foram lidas. Se uma conexão falhar, as posições não são tocadas.
- **Transações:** pelo `/v2/transactions` (o endpoint antigo fecha em 2026-12-31), dos últimos 40 dias: cobre o mês atual, a janela de pares (I3) e lançamentos atrasados. Repetir a busca não duplica nada (I4). **Mudado pelo SL2 (seção 32):** 90 dias.
- **Erros:** chave recusada ou vencida (401/403, inclusive o Client Secret, que vence em 180 dias) vira `Unauthorized` ("reconfigure a credencial"). Excesso de pedidos (429), falha do servidor ou da rede viram `Unavailable` e ficam para a próxima sincronização, sem nova tentativa imediata. Resposta fora do formato vira `InvalidResponse`. Nenhum erro carrega o texto da resposta.

**Mudado pelo PP1 (seção 31):** as compras pendentes do cartão com data até hoje também entram.

### PL3. Campos congelados pela deduplicação [ABERTO]
O hash (I4) usa data + valor + descrição. Mudar qualquer destas escolhas depois da primeira sincronização real importaria tudo de novo, como transações novas.
- **Data:** a data UTC que a Pluggy manda (`2026-12-19T00:00:00.000Z` → 19/12). Converter para o horário de Brasília jogaria todas as transações para o dia anterior. **Mudado pelo HR2 (seção 76):** com hora, vale o dia em São Paulo.
- **Descrição:** o campo `description`.
- **Valor:** em reais (I5): `amountInAccountCurrency` quando vier, senão `amount`.
- **Só transações lançadas (`POSTED`).** Uma pendente pode mudar de descrição ou de valor ao ser lançada e contaria duas vezes. Custo: uma compra no cartão feita hoje só reduz o limite quando for lançada. **Mudado pelo PP1 (seção 31):** as pendentes do cartão com data até hoje também entram.

### PL4. Sinais e contas [RISCO]
- **Cartão de crédito:** a Pluggy documenta compra positiva e pagamento negativo; o adaptador inverte o sinal (I4b). O campo `type` (`DEBIT`/`CREDIT`) não é usado, porque a própria documentação se contradiz nele.
- **Conta corrente e poupança [ABERTO]:** a documentação não diz a regra; os exemplos mostram saída negativa. O valor entra como vem.
- **Fatura do cartão [RISCO]:** a documentação não define o `balance` de uma conta de cartão. O adaptador o usa como a fatura em aberto, positiva = devida, que é o que o Daily Limit subtrai do disponível. Se estiver errado, o app mostra mais dinheiro do que você tem. Um teste manual (`#[ignore]`, rodado na sua máquina com a sua credencial) confere os sinais com os dados reais sem imprimir nenhum valor; ele deve passar antes de confiar no limite.
- **Tipos de conta:** `CHECKING_ACCOUNT` → corrente; `SAVINGS_ACCOUNT` → poupança; outro tipo de conta bancária → outra; conta de crédito → cartão, e as transações dela levam o id do cartão.
- **Posição:** valor = `balance` (valor atual); quantidade ausente vira zero; o código do ativo (`code`) vira o ticker.
- **Contraparte (I3):** numa saída, o recebedor; numa entrada, o pagador. Se o CPF ou CNPJ dele, só com os dígitos, é igual ao da conta (`taxNumber`), a contraparte é você; se é diferente, é outra pessoa; se falta um dos dois, a fonte não informou. A comparação acontece só na memória: o CPF nunca é gravado nem aparece em erro.

**Resolvido pelo CB2 (seção 29) e conferido no BC4 (seção 65):** o `balance` do cartão não é a fatura em aberto. Ela é o limite usado menos as parcelas futuras.

### PL5. Segurança do cliente HTTP [ABERTO]
- **Biblioteca:** `ureq` (com `rustls`), e não `reqwest` como dizia o S1: a sincronização é bloqueante, e o `ureq` não puxa o `tokio` e traz menos dependências para a auditoria. Na interface, a sincronização roda fora da linha da tela (`spawn_blocking`), para não travá-la.
- **Destino fixo:** só `https://api.pluggy.ai`, sem seguir redirecionamentos (a chave não vaza para outro endereço) e sem proxy do ambiente. Os testes usam um servidor local; o endereço local só é aceito com `http://127.0.0.1` ou `http://localhost`.
- **Paginação:** do `next` da resposta, o app usa só o valor de `after`, enviado ao endereço fixo. Uma URL vinda da resposta nunca é seguida.
- **Limites:** 16 MiB por resposta, 30 segundos por pedido, 100 páginas por lista; uma página repetida é recusada. O limite de itens da sincronização (I1) continua valendo.
- **Valores:** lidos do texto do JSON direto para decimal, sem passar por ponto flutuante.

### PL6. Ativos que o conector não cobre [RISCO, DECIDIDO PELO USUÁRIO: opção a]
A Pluggy avisa que a cobertura e o detalhe dos ativos, como certas posições de renda fixa, variam conforme o conector e a instituição. Dois efeitos possíveis:
- **Ativo nunca informado:** se o banco não informa um ativo, o app não sabe que ele existe, e o patrimônio fica menor do que é.
- **Ativo que para de vir:** se um ativo que vinha deixa de vir por mudança de cobertura, e não por venda, a sincronização ainda chega como lista completa. Pelo I7, o app o trata como vendido e o zera. Isso mostraria um patrimônio menor (Wealth) e uma caixinha vinculada àquela posição com saldo zero (G2).

**Já protegido (I7, PL2):** uma falha na busca de investimentos ou uma conexão com `PARTIAL_SUCCESS` não zera nenhuma posição, e uma posição com dados inválidos não conta como vendida.
**Resolvido em parte pelo CX1 (seção 33):** um ativo só é zerado depois de faltar em 3 dias diferentes. O ativo que o banco nunca informa continua em aberto. **Decidido pelo usuário (2026-12-21, opção a):** aceitar o risco do ativo nunca informado e avisar na tela Patrimônio que ele mostra só o que o banco informa. Não há cadastro de ativo à mão. O CX2 mostrou que o Open Finance manda os tipos comuns de investimento (veja a seção 37).

### Mudanças aprovadas (2026-12-20)
| # | Contexto | Mudança |
|---|---|---|
| PL2 | Ingestion | `SourceError::ConnectionExpired` |
| PL1 | app | Ids das conexões (`ConnectionSettings`) e o comando de sincronização que lê o segredo do cofre (`sync_open_finance_now`) |

## 17. Interface: inicialização (passo 7, PR A)

### UI1. Relógio real [DECIDIDO PELO USUÁRIO]
**Decisão:** `adapters::SystemClock` dá a data de hoje em America/Sao_Paulo (D3) pelo crate `jiff`. No Linux e no macOS, o fuso vem da base do sistema (`/usr/share/zoneinfo`), que o sistema atualiza; no Windows, de uma base embutida no executável (`tzdb-bundle-platform`). O fuso é lido uma vez, ao abrir: se faltar, o app mostra um erro em vez de errar a data em silêncio. "Agora" é o instante em UTC.
**Por quê:** se o Brasil voltar a ter horário de verão, a base de fusos acompanha. Um offset fixo de -03:00 viraria o dia uma hora antes durante o verão.

### UI2. Pasta do banco [DECIDIDO PELO USUÁRIO + ABERTO]
**Decisão:** o banco fica em `<pasta de dados local do usuário>/financas/financas.db`, pelo crate `directories`: `~/.local/share/financas` no Linux, `~/Library/Application Support/financas` no macOS e `%LOCALAPPDATA%\financas` no Windows. No Unix, a pasta é criada com permissão 0700, e a permissão é refeita a cada abertura.
- **[ABERTO] Pasta local, não a que acompanha o perfil:** no Windows, a pasta `Roaming` copiaria o banco para outras máquinas da rede.
- **[ABERTO] Banco de teste:** a variável de ambiente `FINANCAS_DATA_DIR` troca a pasta de dados, para abrir um banco de desenvolvimento ou de teste à mão. Pelo UI3, o outro banco tem outro nome de serviço no cofre e não toca nos segredos reais.

### UI3. Nome do serviço no cofre [DECIDIDO PELO USUÁRIO]
**Decisão:** `financas:` seguido dos 16 primeiros dígitos hexadecimais do SHA-256 do caminho canônico do banco: a pasta canonizada e o nome do arquivo. Cada banco tem o seu nome (K3). O SHA-256 vem do `sha2`, que já estava no `Cargo.lock`.
**O formato é congelado.** Se ele mudar, o app procura outro nome no cofre e pede o código de recuperação. Um teste fixa o resultado para um caminho conhecido. O hasher padrão do Rust não serve, porque o resultado dele pode mudar entre versões.

### UI4. Crate da interface [ABERTO]
**Decisão:** o crate `ui/` fica na raiz, como no mapa do S1, e usa o Dioxus 0.7.10 desktop, a última versão estável, sem os recursos padrão. Ele chama só o `app` e as funções de inicialização de `adapters` (`open_app`, `recover_app`, `SystemClock`, `OsKeychain`, a pasta e o nome do serviço). A lógica das telas fica em funções testáveis fora dos componentes. O CI instala as bibliotecas do webview no Linux (`libwebkit2gtk-4.1-dev`, `libxdo-dev`, `libayatana-appindicator3-dev`) para compilar o crate. As exceções da auditoria que ele trouxe estão no CI1.

### UI5. Telas da inicialização [ABERTO]
**Decisão:** o resultado de `open_app` escolhe a tela:
- **banco aberto, com código não confirmado:** a tela do código (UI6);
- **banco aberto e código confirmado:** a tela principal (por enquanto só diz que o banco está aberto; o PR C a completa);
- **`RecoveryNeeded`:** campo para digitar o código, que chama `recover_app`. Um código errado (`InvalidRecoveryCode` ou chave que não abre o banco) mostra "código inválido" e deixa tentar de novo. O campo é do tipo senha e só é lido ao enviar: com o valor controlado pela tela, teclas digitadas depressa se perdiam no teste com o app aberto;
- **banco em uso (`InUse`):** "o app já está aberto";
- **`KeychainUnavailable`:** explica que o app precisa do cofre do sistema destravado;
- **outros erros** (pasta, fuso, gerador aleatório, banco ilegível): mensagens próprias, sem detalhes internos.
Nenhuma tela mostra texto de erro do sistema, caminho de arquivo ou segredo, e nada disso vai para log.

### UI6. Tela do código de recuperação [ABERTO]
**Decisão** (implementa o K5):
- **Primeiro passo:** mostra o código e o aviso do K5, com os botões "Copiar" e "Já guardei".
- **Segundo passo:** esconde o código e pede 4 caracteres de posições sorteadas, por exemplo "o 3º, o 17º, o 30º e o 48º". As posições são distintas, contadas só entre os 52 caracteres de dado, sem os hífens e sem o verificador. A comparação segue a leitura do código: maiúsculas e minúsculas são iguais, `I` e `L` valem `1`, e `O` vale `0`. Errou: a mensagem pede para conferir, e as posições continuam as mesmas. "Ver o código de novo" volta ao primeiro passo, e as posições são sorteadas outra vez. Acertou: `acknowledge_recovery_code` e a tela principal.
- **Sorteio:** pelo gerador do sistema (`getrandom`). Se ele falhar, a tela mostra um erro e não confirma.
- **Área de transferência:** só pelo botão "Copiar". O código vai ao webview por um canal de mensagem, nunca montado dentro do texto do script.
- **[RISCO] Cópias na memória:** para mostrar o código, o texto dele passa pelo webview, fora do `Zeroizing`. Ele some quando a tela fecha, mas a memória não é apagada à força.


## 18. Interface: credenciais, conexões e sincronização (passo 7, PR B)

### UI7. Tela de credenciais [ABERTO]
**Decisão:** dois blocos, Meu Pluggy (Client ID e Client Secret) e Claude (chave da API). Os campos são do tipo senha, lidos só ao enviar, e o formulário é recriado depois do envio, o que limpa os campos. O status mostra só "Configurado desde DD/MM/AAAA", na data de São Paulo (UI1), ou "Não configurado" (C3). "Remover" pede um segundo clique; no Meu Pluggy, o aviso diz que as conexões também serão apagadas (PL1). O retorno de cada formulário aparece no topo da tela, perto do título; no fim da página, ficava fora da janela.

**Mudado pelo CR1 (seção 43) e pelo VS8 (seção 53):** não há mais o bloco do Claude, e as credenciais e as conexões ficam em Configurações.

### UI8. Tela de conexões [ABERTO]
**Decisão:** uma caixa de texto com um id de conexão por linha. Linhas vazias são ignoradas. Ao salvar, a lista inteira é trocada; se algum id for inválido ou houver mais de 20, nada muda e a tela mostra o erro (PL1). Com erro, o texto digitado fica na caixa para ser corrigido; depois de salvar, a caixa mostra a lista salva, já normalizada.

**Mudado pelo VS8 (seção 53):** as conexões ficam em Configurações, com as credenciais.

### UI9. Quando e como sincronizar [ABERTO]
**Decisão** (I1, PL5):
- **Quando:** ao abrir o app, a cada 6 horas com o app aberto e pelo botão "Atualizar". A contagem das 6 horas começa na última sincronização automática; o botão não a reinicia.
- **Sem credencial:** se o Meu Pluggy não está configurado, a sincronização automática não tenta, e a tela sugere configurar. O botão tenta e mostra o erro.
- **Fora da linha da tela:** a sincronização roda numa thread de trabalho do `tokio` (`spawn_blocking`), que o Dioxus desktop já traz.
- **Uma de cada vez:** um portão deixa só uma sincronização rodar por vez. Quem chega com outra em andamento recebe "já está atualizando", sem esperar. O portão se abre de novo quando a sincronização termina, mesmo com erro.
- **Resumo:** só contagens (importadas, duplicadas, reclassificadas, recusadas) e a hora, guardados em memória: somem ao fechar o app.

### UI10. Mensagens de erro da sincronização e das credenciais [ABERTO]
**Decisão:** cada `AppError` tem uma mensagem própria, sem detalhes da fonte:
- `ConnectionExpired`: renove a conexão no Meu Pluggy;
- `SourceUnauthorized`: reconfigure a credencial (o Client Secret vence em 180 dias);
- `NoConnections`: informe as conexões;
- `CredentialMissing`: configure a credencial de novo;
- `SourceUnavailable` e `SourceInvalidResponse`: tente mais tarde;
- `InvalidCredential`, `InvalidConnection`, `KeychainUnavailable` e `StorageUnavailable`: mensagens próprias.

### UI11. Testes da sincronização na interface [ABERTO]
**Decisão:** a interface testa a sincronização com `App::in_memory` e um conector falso, que implementa o `OpenFinanceConnector` do `app`. O servidor falso do Pluggy continua só nos testes do adaptador, que já cobrem o HTTP.

## 19. Interface: "Quanto posso gastar hoje?" (passo 7, PR C)

### UI12. A tela principal [ABERTO]
**Decisão:**
- **Destaque:** "Você pode gastar hoje" com o `available_to_spend` (nunca abaixo de zero, D8) e a data por extenso, por exemplo "domingo, 20/12/2026".
- **Abaixo:** o limite de hoje e o que já foi gasto.
- **Passou do limite:** quando o restante é negativo, uma linha diz quanto passou e que o excesso é diluído nos próximos dias (D7, D8).
- **Sem dados:** com limite e gasto zerados e nenhuma sincronização bem-sucedida desde que o app abriu, a tela sugere configurar o Meu Pluggy e atualizar, em vez de mostrar R$ 0,00. O resumo da sincronização só fica em memória (UI9), então a tela não sabe se houve uma antes de abrir.
- **Valores:** em reais, como no Brasil: "R$ 1.234,50", com ponto nos milhares e vírgula nos centavos. A conversão parte do texto do `TodayLimitView`, sem ponto flutuante.

**Mudado pelo UI25 (seção 35):** o limite que já nasce negativo e o gasto que passou do limite são duas linhas diferentes.

### UI13. Quando recalcular [ABERTO]
**Decisão:** ao abrir, depois de cada sincronização bem-sucedida e na virada do dia (meia-noite em São Paulo, UI1) com o app aberto. O cálculo roda numa thread de trabalho, como a sincronização, porque `today_limit` entrega antes os eventos pendentes e grava no banco.

## 20. Gasto em dinheiro, carteira e receitas esperadas (passo 8, PR 1)

As contas fixas saem deste passo. No modelo, `FixedBill` é um Aggregate de Goals, e o DailyLimit só reage ao `FixedBillRegistered` e ao `FixedBillPaid`. Elas chegam com o contexto Goals.

### AP1. Serviços do app [DESCRIÇÃO]
**Decisão:** o `app` ganha serviços para o que a descrição pede e o modelo já tem em comandos, mas a interface ainda não alcança:
- `record_cash_expense` (Ingestion, I9). O id vem da tela, um por envio do formulário: o mesmo envio repetido não cria dois gastos.
- `wallet` e `set_wallet` (DailyLimit, D16).
- `expected_incomes`, `register_expected_income`, `remove_expected_income` e `mark_expected_income_received` (DailyLimit, D6). O id também vem da tela. Cadastrar de novo com o mesmo id edita a receita e mantém a marca de recebida.
- `limit_breakdown`: a composição do limite de hoje, só para mostrar.

Os valores entram como `Decimal` em reais. A leitura do texto digitado ("1.234,50") fica na interface.

### AP2. Carteira: "tenho agora R$ X" [DECIDIDO PELO USUÁRIO]
**Decisão:** você informa quanto tem na carteira, e o `app` calcula a diferença para o valor atual e chama `AdjustWallet` com ela. A leitura, o cálculo e a gravação acontecem na mesma tentativa, com versão. Se um gasto em dinheiro ou um saque entrar no meio, a gravação dá conflito, e o comando é refeito sobre o estado novo, então a carteira fica com o valor que você informou. Um valor negativo é recusado. A carteira ainda pode ficar negativa pelos gastos (D16), mas não por um valor que você digita.

### AP3. Composição do limite [DECIDIDO PELO USUÁRIO + ABERTO]
**Decisão:** o `app` devolve, em texto com 2 casas como o `TodayLimitView`:
- o saldo disponível (D1), com a carteira em separado, porque ela já está dentro do saldo;
- as receitas a receber, as contas fixas a pagar e os aportes a fazer até o fim do mês;
- os dias restantes, contando hoje (D3).

A tela mostra a composição recolhível, abaixo do valor do dia. Ela é só uma explicação: o cálculo continua no Aggregate.

### AP4. Concorrência nos serviços [ABERTO]
**Decisão:** cada serviço altera um só Aggregate: o DailyLimit do mês, ou o CashExpense. Num conflito de versão, relê e refaz o comando até 5 vezes (`MAX_ATTEMPTS`, como nas reações). Se ainda assim não gravar, a falha conta como técnica (`StorageUnavailable`). O mesmo gasto enviado duas vezes ao mesmo tempo é gravado uma vez só, e isso ganha teste com duas chamadas simultâneas.

### AP5. Leitura das receitas esperadas no DailyLimit [MODELO, aprovado em 2026-12-20]
**Mudança:** `DailyLimit::expected_incomes()`, só de leitura, devolve as receitas esperadas com os seus ids. Não muda atributo, evento, comando nem invariante. Antes, só dava para ler uma por id, e a tela precisa da lista.

### AP6. Erros novos do app [ABERTO]
**Decisão:** novos `AppError`, sem dados:
- `InvalidExpense`: o gasto em dinheiro recusado pelo I9 (valor ≤ 0, data no futuro, texto vazio, longo demais ou com caractere de controle);
- `InvalidIncome`: a receita recusada pelo D6 (valor ≤ 0, dia fora de 1 a 31, texto inválido);
- `InvalidWalletAmount`: um valor negativo para a carteira;
- `UnknownIncome`: marcar como recebida uma receita que não existe mais.

## 21. Telas de dinheiro, carteira e receitas (passo 8, PR 2)

### UI14. Como os valores são digitados [ABERTO]
**Decisão:** os campos de valor aceitam o jeito brasileiro: "1.234,56", "1234,56", "R$ 50" e "50". A vírgula separa os centavos, e o ponto separa os milhares, em grupos de 3. Sem vírgula, um ponto seguido de 1 ou 2 dígitos no fim conta como separador de centavos ("12.5" = 12,50); seguido de 3 dígitos, conta como milhar ("1.234" = 1.234,00). Mais de 2 casas decimais, letras ou mais de um sinal são recusados na tela, antes de chegar ao `app`. A conversão é feita sobre o texto, sem ponto flutuante.

### UI15. Id de cada envio [ABERTO]
**Decisão:** cada formulário de gasto ou de receita nova nasce com um id aleatório (UUID v4, pelo `getrandom`). Ele só muda depois de um envio que deu certo. Um clique duplo manda o mesmo id, e o app responde "esse gasto já tinha sido registrado" (I9, AP1). Editar uma receita usa o id dela.

### UI16. Abas Dinheiro e Receitas [ABERTO]
**Decisão:**
- **Dinheiro:**
  - um formulário de gasto, com valor, data (hoje por padrão), descrição e categoria. A categoria vem com sugestões, mas aceita qualquer texto;
  - abaixo, a carteira: o valor atual e o campo "Tenho agora" (AP2).
- **Receitas:**
  - a lista pelo dia previsto, com a descrição, o valor, o dia e a situação ("a receber" ou "recebida");
  - em cada uma, "Marcar como recebida", "Editar", que preenche o formulário com ela, e "Remover", com um segundo clique para confirmar;
  - o formulário tem descrição, valor, dia (1 a 31) e uma palavra-chave opcional para reconhecer a entrada (G4).
- Toda mudança recalcula o valor do Início.

### UI17. Composição no Início [DECIDIDO PELO USUÁRIO]
**Decisão:** abaixo do valor do dia, um "Como esse valor é calculado" fechado por padrão, que abre ao clicar (o elemento `details` do HTML). Ele mostra:
- o saldo disponível, com "inclui R$ X na carteira";
- \+ as receitas a receber;
- − as contas fixas a pagar e − os aportes a fazer. Enquanto não houver contas fixas nem caixinhas, as duas linhas dizem "chegam com as caixinhas";
- ÷ os dias restantes, contando hoje.

**Ajuste (encontrado no teste manual):** o limite de hoje não sai do saldo de agora, e sim do saldo-base do dia (D2), que soma de volta os gastos de hoje. Com só o saldo de agora, a conta da composição não fechava: um gasto de R$ 12,50 numa carteira de R$ 300,00 mostrava R$ 287,50 ÷ 12 dias, mas o limite era R$ 25,00. Por isso:
- a primeira linha é **"Saldo no começo do dia"**, o saldo-base do dia. Quando ele difere do saldo de agora, a nota diz "agora R$ X"; quando há carteira, a nota diz "inclui R$ Y na carteira";
- uma última linha, **"= Limite de hoje"**, fecha a conta;
- `LimitBreakdownView` ganha `day_base` e `today_limit`. O app lê o saldo-base pelo `snapshot()` público do `DailyLimit`, sem mudar o domínio.

## 22. IA sob demanda sem a API do Claude

### IA1. O app monta o pedido, e o usuário o leva ao Claude [MODELO, aprovado pelo usuário em 2026-12-20]
**Por quê:** o plano do Claude do usuário não inclui a API. A descrição do domínio supunha uma chave da API no cofre.
**Mudança:**
- **`RequestAnalysis`** monta o texto do pedido (analisar planos de longo prazo, sugerir orçamento de caixinhas ou pesquisar informações sobre ações). O app mostra o texto inteiro para o usuário conferir e o copia para a área de transferência. O usuário cola no claude.ai, que também faz a pesquisa na web sobre as ações.
- **`AnalysisRequested`** passa a querer dizer "pedido montado e entregue ao usuário". O app não envia nada.
- **`AnalysisAnswered`** é opcional: só quando o usuário cola a resposta de volta no app para guardá-la. A resposta continua sem alterar as caixinhas.
- **A invariante "só dados agregados e anonimizados" continua**, agora conferida sobre o texto montado, que sai do computador pelas mãos do usuário. Cada tipo de pedido terá um teste: o texto não pode levar descrição de transação, nome de contraparte, CPF, id de conta ou de conexão.
- **Chamadas externas:** o app passa a falar só com o Open Finance (Pluggy).
- **Credencial do Claude:** a interface deixa de oferecer o campo "Claude" na aba Credenciais. O provedor `ClaudeApi` do contexto Credentials fica no código, sem uso, por enquanto: tirá-lo cruza a fronteira de um contexto e será proposto à parte.
- **Opção para depois:** enviar o mesmo texto pela API paga por uso continua possível, por cima desta construção, se um dia houver uma chave.

**Mudado pelo CC1 (seção 64):** o app também chama o Claude, pelo programa `claude` do computador. Este caminho à mão fica como reserva. O provedor `ClaudeApi` saiu no CR1 (seção 43).

## 23. Ligação do Goals (passo 9, PR 3)

### GW1. Consumidores e ordem da entrega [MODELO + ABERTO]
**Decisão:** o fluxo de eventos já liga Ingestion → Goals (FixedBill e SavingsBox reagem a `TransactionImported`) e Goals → Daily Limit. As duas relações estão no Context Map. O despachante ganha dois consumidores:
- **`Goals`**, que lê os eventos de Ingestion. Para cada `TransactionImported`, roda o reconhecimento (G4, G13) sobre todas as contas e caixinhas e manda o comando a um só Aggregate. Num conflito de versão, relê tudo e reconhece de novo, até 5 vezes. Uma recusa do domínio (por exemplo, `AlreadyLinkedThisMonth`) é registrada e não é refeita. Os outros eventos de Ingestion não interessam ao Goals.
- **`DailyLimitFromGoals`**, que lê os eventos do Goals e manda ao DailyLimit do mês de hoje:
  - `SavingsBoxCreated`, `SavingsBoxUpdated` e `MonthlyContributionRecalculated` atualizam o aporte a fazer;
  - `ContributionRecorded` registra o aporte;
  - `FixedBillRegistered` e `FixedBillUpdated` atualizam a conta, mantendo se já está paga;
  - `FixedBillPaid` marca a conta como paga;
  - `SavingsBoxClosed` e `FixedBillRemoved` tiram o item do limite (GW4);
  - `SavingsBoxBalanceUpdated` não muda o limite (G10).

**Ordem, a cada entrega:**
1. Virada do mês das caixinhas (GW2).
2. Os consumidores de Ingestion: DailyLimit, SpendingCategory e Goals.
3. O DailyLimitFromGoals.

Assim, um aporte reconhecido nesta entrega já aparece no limite que a tela pede em seguida.

**Mudado pelo PB1 (seção 26) e pelo AV9 (seção 28):** há mais consumidores, e a ordem completa está no AV9.

### GW2. Virada do mês das caixinhas [ABERTO]
**Decisão:** no começo de cada entrega, toda caixinha com mês anterior ao de hoje vira o mês (`turn_month`), uma caixinha por transação, com nova leitura num conflito. A caixinha encerrada vira sem evento. Vir antes do reconhecimento faz uma transação de janeiro ser comparada com o aporte de janeiro, e não com o de dezembro.

### GW3. Limpeza da fila por origem [ABERTO]
**Decisão:** cada origem da fila tem os seus consumidores:
- `ingestion`: DailyLimit, SpendingCategory e Goals;
- `goals`: DailyLimitFromGoals.

A limpeza (P5) apaga os eventos de cada origem que todos os consumidores **daquela origem** já receberam. Sem isso, um consumidor parado no zero (por exemplo, o do Goals sem nenhuma caixinha) impediria a limpeza da outra origem. Quando o Avatar passar a ler os eventos do Goals, ele começa pelo que ainda estiver na fila.

### GW4. Reações novas do DailyLimit [MODELO, aprovado em G7 e G9]
**Decisão:**
- `remove_fixed_bill` e `remove_goal_contribution` tiram o item do mês, e o `start_next` não o leva ao mês seguinte. As transações que já deixaram de contar como gasto continuam assim. Remover o que não existe não faz nada: a reação aguenta o evento repetido.
- **G16 no domínio:** `record_goal_contribution` e `mark_fixed_bill_paid` recebem o mês. A transação deixa de ser gasto em qualquer caso (D5). Só um aporte ou pagamento **do mês do DailyLimit** conta como feito: uma conta de novembro paga com atraso não marca como paga a conta de dezembro.

### GW5. Empates do reconhecimento [ABERTO]
**Decisão:**
- **Guarda:** um empate fica numa tabela própria do app, `goal_ties` (migração 5), com o id da transação, os candidatos e se o empate foi pela palavra-chave ou por valor e data. O `Recognition::Tie` do Goals passa a dizer isso também. Um empate por transação: a mesma entrega repetida não cria outro.
- **A transação não é copiada:** para mostrar o empate, o app lê a transação no Ingestion pelo id.
- **Escolha:** você escolhe um dos candidatos ou descarta o empate. Antes do comando, o app tira o empate da tabela, e só quem o tirou segue. Assim, duas escolhas ao mesmo tempo não ligam a mesma transação a dois itens. Se o comando falhar, o empate volta para a tabela.
- **Candidato que não serve mais** (por exemplo, a conta já foi paga por outra transação): a escolha é recusada, e o empate continua para outra escolha.

### GW6. Dia padrão do aporte nos ajustes [DECIDIDO PELO USUÁRIO em G5]
**Decisão:** o dia padrão fica na tabela de ajustes do banco. Vale 10 até você mudar e aceita de 1 a 31. O reconhecimento usa o dia da caixinha ou, sem ele, este padrão.

### GW7. Serviços do app para o Goals [DESCRIÇÃO]
**Decisão:**
- **Serviços:** criar, editar e encerrar caixinha; informar rendimento; cadastrar, editar e remover conta fixa; listar caixinhas e contas, sem as encerradas e removidas; listar empates; escolher ou descartar um empate; ler e mudar o dia padrão do aporte.
- **Entrega:** depois de cada comando, o app entrega os eventos, e o limite já mostra a mudança.
- **Ids:** o id de uma caixinha ou conta nova vem da tela, como nas receitas (UI15).
- **Erros na tela:** os erros do domínio viram erros do app, sem dados.

### GW8. DailyLimit sem mês anterior [ABERTO]
**Decisão:** se não houver DailyLimit nos últimos 12 meses (D9), o do mês novo começa sem contas fixas. As caixinhas voltam na virada do mês (GW2); as contas, quando forem editadas. Isso só acontece se o app ficar um ano sem uso, então não justifica ler o Goals ao criar o mês.

## 24. Telas de caixinhas, contas fixas e empates (passo 9, PR 4)

### UI19. Abas Caixinhas e Contas fixas [ABERTO]
**Decisão:** duas abas novas, depois de Receitas: **Caixinhas** e **Contas fixas**. Com sete abas, a barra quebra em duas linhas se a janela for estreita. Toda mudança nessas abas recalcula o valor do Início.

### UI20. Aba Caixinhas [ABERTO]
**Decisão:**
- **Lista:** as caixinhas abertas, em ordem de nome. Cada uma mostra:
  - nome, "R$ guardado de R$ meta" e o prazo (mês/ano);
  - o aporte do mês e quanto já foi aportado no mês;
  - a situação: em andamento, aporte do mês cumprido, prazo vencido ou concluída.
- **Ações em cada caixinha:**
  - "Editar" preenche o formulário;
  - "Informar rendimento" abre um campo de valor com "Rendeu" ou "Perdeu" (G14);
  - "Encerrar" pede um segundo clique para confirmar.
- **Formulário:**
  - nome e meta;
  - prazo, escolhido como mês e ano: a caixinha vence no último dia desse mês;
  - "já guardado", só na criação: a edição não muda o guardado (G2);
  - dia do aporte (opcional) e palavra-chave (opcional).
- **Dia padrão do aporte (G5):** fica num formulário pequeno no fim desta aba, porque o app ainda não tem uma tela de ajustes.

**Mudado pelo NB1 e NB5 (seção 52):** cada caixinha é um bloco com as ações dela, e o cadastro começa por "Onde está o dinheiro?".

### UI21. Aba Contas fixas [ABERTO]
**Decisão:**
- **Lista:** as contas ativas, pelo dia de vencimento, com descrição, valor, dia e "paga" ou "a pagar" neste mês.
- **Ações:** "Editar" e "Remover", com um segundo clique para confirmar.
- **Formulário:** descrição, valor, dia de vencimento (1 a 31) e palavra-chave (opcional).

### UI22. Empates no Início [ABERTO]
**Decisão:** quando há empates (GW5), o Início mostra a seção **"Transações para você escolher"**, abaixo do valor do dia.
- **Cada empate mostra:** a data, a descrição e o valor da transação, mais um botão por candidato ("Conta Luz", "Aporte em Viagem", "Resgate de Viagem") e "Nenhuma destas".
- **Depois da escolha:** a lista e o valor do dia são recalculados.
- **Onde aparece:** a seção fica no Início porque é lá que o valor muda, e um empate pode envolver contas e caixinhas ao mesmo tempo. A descrição só aparece na tela, no seu computador.

### UI23. Composição com valores reais [ABERTO]
**Decisão:** as linhas "− Contas fixas a pagar" e "− Aportes das caixinhas" mostram o valor de verdade, inclusive R$ 0,00. O texto "chegam com as caixinhas" (UI17) sai.


## 25. Sugestão de contas fixas (passo 9, PR 5)

Detalha o G6. Não há Aggregate nem evento novo: a sugestão é um cálculo sobre as transações lidas do Ingestion (conformista, como no reconhecimento) e as contas fixas já cadastradas.

### SG1. Onde fica [DESCRIÇÃO + MODELO]
**Decisão:** uma função pura do Goals, `suggest_fixed_bills`, no módulo `suggestion`, devolve uma lista de `SuggestedFixedBill` (termo da Ubiquitous Language). Ela recebe as transações no tipo do próprio Goals (`TransactionToMatch`), as contas fixas e "hoje". O app lê as transações com `transactions_between` e traduz.
**Por quê:** o invariante do FixedBill diz que "a sugestão do app não a cria sozinha". Por isso a função só lê e não grava nada. A conta só nasce pelo `RegisterFixedBill`.

### SG2. Janela de meses [ABERTO]
**Decisão:** a função olha do dia 1 do mês de 5 meses atrás até hoje, ou seja, 6 meses. Uma sugestão pede pelo menos 3 meses seguidos, e a sequência tem de terminar no mês atual ou no anterior.
**Por quê:** um padrão que parou (uma assinatura cancelada) não deve ser sugerido. O mês anterior conta porque a conta deste mês pode ainda não ter vencido.

### SG3. Quais transações contam [ABERTO]
**Decisão:** só saídas (valor negativo). Ficam de fora a transferência interna e o saque em dinheiro, que são marcas do Ingestion e por isso o app as filtra antes. O Ingestion sempre marca o saque também como transferência interna, então basta a regra de despesa dele (`is_expense`). O gasto em dinheiro não é transação e nunca conta.

### SG4. Descrição parecida [ABERTO]
**Decisão:** a descrição é normalizada assim:
- passa para maiúsculas e perde os acentos;
- números e pontuação viram espaço;
- espaços seguidos viram um só;
- o texto é cortado em 200 caracteres.

Descrições com o mesmo texto normalizado são a mesma descrição. Uma descrição que fica vazia é ignorada. O texto normalizado é a **chave** da sugestão.
**Por quê:** os números saem para que "PARC 03/12" e datas na descrição não quebrem o padrão. Uma chave genérica, como "PIX ENVIADO", pode juntar transferências sem relação entre si. Descartá-la (SG8) esconde todas de vez. Isso é aceitável: o usuário vê o valor e o dia antes de descartar.

### SG5. Valor e dia [ABERTO]
**Decisão:**
- **Referência:** a ocorrência mais recente da chave que forma um padrão. As ocorrências são testadas da mais recente para a mais antiga (pela data, com empate decidido pelo id).
- **Cada mês anterior:** conta se tem uma saída da mesma chave com valor a ±10% da referência e dia do mês a até 5 dias do dia dela. Basta uma no mês.
- **Diferença de dias:** é simples, sem dar a volta no fim do mês. O dia 30 e o dia 2 estão a 28 dias.

**Por quê:** uma compra avulsa com a mesma descrição no mês atual não esconde a conta de todo mês. Testar a partir dela falha, e a ocorrência anterior forma o padrão.

### SG6. O que a sugestão mostra [ABERTO]
**Decisão:**
- **Descrição, valor e dia:** os da referência. O valor aparece sem sinal.
- **Meses:** quantos meses seguidos o padrão aparece.
- **Palavra-chave sugerida:** as primeiras palavras comuns a todas as ocorrências, no texto original em maiúsculas, até 64 caracteres. Sem palavra comum, fica vazia.
- **Ordem:** pelo valor, da maior para a menor.

**Por quê:** a palavra-chave da conta fixa é procurada no texto original da transação (G4). Uma chave normalizada, sem acento e sem números, não seria achada nele. "PAGTO ÁGUA" viraria "PAGTO AGUA" e a conta cadastrada nunca seria reconhecida pela palavra-chave. O limite de 64 é o da palavra-chave (G11).

### SG7. Sugestão já coberta por uma conta [ABERTO]
**Decisão:** a sugestão some quando alguma ocorrência do padrão bate com uma conta fixa ativa, de três jeitos:
- a transação já está ligada à conta;
- a palavra-chave da conta está na descrição;
- o valor está a ±5% e o dia a até 5 dias (a regra do G4).

A conta não precisa estar "a pagar": uma conta já paga neste mês também esconde a sugestão. Uma conta removida não esconde.
**Por quê:** depois que o usuário cadastra a conta, a sugestão some sozinha.

### SG8. "Não é conta fixa" [ABERTO]
**Decisão:** o botão grava a chave da sugestão, que não volta mais. A chave fica no banco, formato 6, numa tabela `dismissed_bill_suggestions` com a chave como chave primária, atrás de uma porta do app (como os empates). Descartar de novo não muda nada. A chave recebida é conferida: não pode ser vazia, nem passar de 200 caracteres, nem ter caractere de controle.

### UI24. Sugestões na aba Contas fixas [ABERTO]
**Decisão:** a seção **"Sugestões"** fica no alto da aba Contas fixas e só aparece quando há alguma. Cada sugestão mostra, por exemplo, "LUZ ENEL · R$ 142,86 · por volta do dia 20 · 3 meses seguidos", com dois botões:
- **"Cadastrar"** preenche o formulário de nova conta (um cadastro, não uma edição). Só o "Salvar" chama o `RegisterFixedBill` que já existe;
- **"Não é conta fixa"** descarta a sugestão (SG8).

Não há comando novo. A descrição só aparece na tela, no seu computador.

### SG9. PR em cima do #23 [ABERTO]
**Decisão:** este PR sai da branch do PR #23, a limpeza ainda aberta, e não da `main`. Ele aponta para essa branch.
**Por quê:** o #23 reescreveu a aba Contas fixas, onde as sugestões entram. Sair da `main` daria conflito no mesmo arquivo. O repositório não apaga a branch ao fazer o merge, então, depois que o #23 entrar, a base deste PR precisa ser trocada para a `main` à mão.

### SG10. Pagamento do mês já importado [ABERTO, resolvido na seção 26]
**Situação:** o reconhecimento (G4) só olha transações novas. Uma conta cadastrada a partir de uma sugestão fica "a pagar" no mês, mesmo com o pagamento deste mês já importado. O limite do dia desconta o valor duas vezes: uma no saldo, outra como conta a pagar. Exemplo medido: com saldo de R$ 1.500,00, o limite cai de R$ 100,00 para R$ 90,47.
**Por quê fica para depois:** corrigir pede reconhecer, no `RegisterFixedBill`, as saídas deste mês já importadas e ainda sem ligação. Isso muda um comando que vale para todas as contas e pode criar empates novos. É proposta para um PR próprio, não parte deste.

## 26. Pagamento já importado quando a conta é cadastrada (SG10)

Fecha a lacuna da SG10. O reconhecimento (G4) também passa a olhar as transações já importadas quando uma conta fixa é cadastrada ou editada.

### PB1. Uma reação nova do Goals aos próprios eventos [ABERTO]
**Decisão:** um consumidor novo da fila do Goals, `GoalsCatchUp`, reage a `FixedBillRegistered` e `FixedBillUpdated`. Ele é entregue antes do `DailyLimitFromGoals`, para que o `FixedBillPaid` levantado por ele chegue ao limite na mesma entrega. A limpeza da fila do Goals espera os dois consumidores.
**Por quê:** pela fila, uma falha técnica é refeita e uma recusa fica registrada, como nas outras reações. A reação é do Goals ao próprio Goals, então não cruza a fronteira de nenhum contexto. O FixedBill que reage é um só Aggregate por transação.

### PB2. O que a reação faz [ABERTO]
**Decisão:** para cada transação importada do mês, a reação roda o mesmo reconhecimento da importação (G4) e só olha o resultado que envolve a conta do evento:
- **A conta já está paga no mês, foi removida ou não existe mais:** nada acontece.
- **Uma ou mais transações batem só com a conta:** a mais antiga (pela data, com empate decidido pelo id) paga a conta. Um pagamento claro vale mais que um empate.
- **Sem pagamento claro, mas com empates que incluem a conta:** cada empate vai para a lista de escolha (GW5). Uma transação que já tem um empate guardado fica com o empate antigo.
- **Qualquer outro resultado** (outra conta, caixinha, transação já ligada) é ignorado. Assim, a reação nunca liga uma transação a outro item.

### PB3. Só o mês do evento [ABERTO]
**Decisão:** a reação olha as transações do mês em que o evento aconteceu, do dia 1 ao último dia.
**Por quê:** só o mês atual mexe no limite do dia. Meses anteriores ficariam "pagos" sem efeito nenhum.

### PB4. Repetição e concorrência [ABERTO]
**Decisão:** o mesmo evento entregue de novo não muda nada, porque a conta já está paga. Se a importação ligar o pagamento ao mesmo tempo, a recusa "já paga no mês" conta como sucesso. Um conflito de versão faz reler e reconhecer de novo.

### PB5. Caixinhas ficam de fora [ABERTO]
**Decisão:** a reação não procura aportes já importados para uma caixinha nova ou editada.
**Por quê:** no cadastro da caixinha, o campo "já guardado" (G2) cobre o que já foi aportado. Se isso fizer falta, entra depois com a mesma reação.

## 27. Atrasos, Avatar e desvio por categoria (passo 10)

Detalha o G5 e o A1–A4, e a tela do desvio (D12). São quatro PRs: atrasos no Goals, o contexto Avatar, o avatar na tela inicial e a aba Categorias.

### OV1. Conta atrasada (`FixedBillOverdue`) [MODELO G5 + ABERTO]
**Decisão:** a conta fica atrasada quando o dia de hoje passa do vencimento mais 2 dias e a conta não está paga no mês. A conta guarda os meses em que já ficou atrasada, e por isso levanta `FixedBillOverdue` no máximo uma vez por mês. O payload leva o mês.
**Mês acabando:** uma conta que vence nos 3 últimos dias do mês não chega a ficar atrasada naquele mês, porque o mês acaba antes da tolerância. O Avatar zera as pendências na virada do mês (A2), então um atraso descoberto no mês seguinte não mudaria nada.

### OV2. Aporte perdido (`ContributionMissed`) [MODELO G5 + ABERTO]
**Decisão:** o aporte do mês está perdido quando o dia de hoje passa do dia do aporte e o que foi aportado no mês não chega ao aporte mensal. O dia do aporte é o da caixinha ou, sem ele, o padrão. Um dia maior que o mês nunca passa, e o aporte daquele mês não é cobrado como perdido. Ficam de fora a caixinha encerrada, a concluída, a de prazo vencido e a de aporte mensal zero. A caixinha levanta `ContributionMissed` no máximo uma vez por mês, com o mês no payload.

### OV3. Caixinha nova [ABERTO]
**Decisão:** uma caixinha criada depois do dia do aporte não perde o aporte no mês da criação. Para isso, ela passa a guardar a data de criação. As caixinhas que já existiam não têm essa data e são checadas normalmente.
**Banco:** os campos novos (`created_on`, `missed_months`, `overdue_months`) têm valor padrão. As linhas gravadas antes continuam legíveis e não precisam de migração, então o formato do banco não muda. Um teste guarda uma linha antiga e confere que ela ainda é lida.
**Contas:** uma conta cadastrada depois do vencimento pode ficar atrasada no mesmo mês. Antes da checagem, a reação da SG10 procura o pagamento que já tinha sido importado.

### OV4. Pagamento ou aporte atrasado [ABERTO]
**Decisão:** o evento de atraso fica registrado. O pagamento ou o aporte que chega depois tira a pendência no Avatar (A2). Na tela, a conta paga deixa de aparecer como atrasada, e a caixinha com o aporte cumprido deixa de mostrar "aporte perdido".

### OV5. Quando a checagem roda [ABERTO]
**Decisão:** a checagem roda a cada entrega da fila, depois das reações do Goals. Assim, um pagamento importado ou achado pela SG10 na mesma entrega já conta. Cada item é um Aggregate e uma transação, com nova tentativa no conflito de versão. Uma falha técnica fica para a próxima entrega, como na virada do mês (GW2). Mudar o dia do aporte só vale para as checagens seguintes: um aporte perdido já levantado não é desfeito.

### AV1. Crate `avatar` [MODELO + ABERTO]
**Decisão:** o contexto vira o crate `avatar`, de domínio puro, sem relógio nem banco. O app tem um avatar só. O `AvatarState` vale bem, atenção ou mal, cada um com a sua cor (A3).

### AV2. Reações do Avatar [MODELO A1, A2 + ABERTO]
**Decisão:**
- **Limite do dia:** `DailyLimitCalculated` (o dia de hoje no payload) e `ExpenseDeducted` (só quando a data é hoje) marcam `dailyLimitMet` como gasto ≤ limite. `ExcessDiluted` não muda nada, porque o `ExpenseDeducted` do mesmo gasto já traz o dia.
- **Pendências:** `FixedBillOverdue` e `ContributionMissed` do mês atual acrescentam uma pendência. `FixedBillPaid` e `ContributionRecorded` do mesmo mês tiram a pendência daquele item. Um aporte parcial também tira, porque o Avatar só interpreta os eventos, sem calcular se o aporte foi cumprido.
- **Itens que saem:** `FixedBillRemoved` e `SavingsBoxClosed` também tiram a pendência. Sem isso, o avatar ficaria em "atenção" o mês inteiro por algo que o usuário já resolveu. O modelo não lista esses dois eventos.

### AV3. Viradas do Avatar [MODELO A1, A2]
**Decisão:** num dia novo, `dailyLimitMet` volta a ser verdadeiro até chegar o cálculo do dia. Num mês novo, as pendências são zeradas. A virada roda antes de cada entrega e também ao ler o avatar.

### AV4. Filas lidas pelo Avatar [ABERTO]
**Decisão:** dois consumidores novos:
- `AvatarFromDailyLimit` lê a fila do Daily Limit, que ninguém lia até agora;
- `AvatarFromGoals` lê a fila do Goals, depois do `GoalsCatchUp` e do `DailyLimitFromGoals`.

A limpeza da fila do Daily Limit passa a esperar o Avatar, como a do Goals espera os consumidores dela.

### AV5. Banco [ABERTO]
**Decisão:** formato 7, com a tabela `avatars` (id, versão, estado em JSON), gravada com concorrência otimista como os outros Aggregates.

### AV6. Começo [ABERTO]
**Decisão:** o avatar nasce "bem" e não reprocessa o passado. Ele recebe só o que ainda estiver nas filas (P5).

### AV7. Avatar na tela inicial [ABERTO, A4]
**Decisão:** uma gota original em SVG, acima do valor do dia:
- **bem:** redonda e sorrindo, verde;
- **atenção:** ondulada e neutra, amarela;
- **mal:** caída e triste, vermelha.

Ao lado, o estado e o motivo, por exemplo "Limite de hoje estourado" ou "1 conta atrasada, 1 aporte perdido".

### AV8. Atrasos nas abas [ABERTO]
**Decisão:** em Contas fixas, uma conta atrasada e ainda não paga aparece como "atrasada", no lugar de "a pagar". Em Caixinhas, uma caixinha com o aporte perdido e ainda não cumprido mostra "aporte do mês perdido".

### DV1. Aba Categorias [ABERTO, D12]
**Decisão:** uma aba nova com cada categoria de gasto que tem gasto no mês ou média. Cada uma mostra:
- o total do mês;
- a média dos 3 meses anteriores, pela regra do D12;
- quanto o total é da média.

A categoria acima de 120% da média fica destacada. A ordem é da maior porcentagem para a menor, e as categorias sem média aparecem por último, como "sem histórico".

**Mudado pelo VS2 (seção 53) e pelo PI2 (seção 55):** a aba mostra também os meses anteriores e os 2 seguintes.

## 28. O contexto Avatar no código (passo 10, PR 2)

Detalha o AV1–AV6 no crate `avatar` e na ligação do app.

### AV9. Ordem na entrega [ABERTO, AV4]
**Decisão:** os consumidores do Avatar rodam no fim da entrega, nesta ordem:
1. virada do mês das caixinhas;
2. consumidores de Ingestion;
3. `GoalsCatchUp` e `DailyLimitFromGoals`;
4. checagem de atrasos (OV5);
5. `AvatarFromGoals`;
6. `AvatarFromDailyLimit`, depois dos dois que geram eventos do Daily Limit;
7. limpeza da fila.

Assim, um atraso descoberto na checagem já chega ao avatar na mesma entrega. A ordem continua cumprindo o AV4 ("depois do `GoalsCatchUp` e do `DailyLimitFromGoals`").

### AV10. O Avatar não levanta eventos [MODELO]
**Decisão:** o modelo não lista nenhum evento levantado pelo Avatar, então ele não grava nada na fila. A tabela `avatars` guarda só o estado.

### AV11. Limite do dia cumprido [MODELO A1 + ABERTO]
**Decisão:** o app traduz o evento do Daily Limit e compara gasto ≤ limite. O Avatar recebe só o resultado, porque ele interpreta e não calcula. No `DailyLimitCalculated`, vale o dia do payload cuja data é hoje. Sem esse dia (um evento antigo que ainda estava na fila), nada muda.
**Limite negativo:** quando as contas do mês passam do saldo, o limite do dia fica negativo. Isso acontece, por exemplo, antes da primeira sincronização, com o saldo ainda zero. Nesse caso, o dia sem gasto conta como cumprido, e qualquer gasto conta como estouro: a regra é gasto ≤ o maior entre o limite e zero. Sem isso, cadastrar uma conta fixa sem ter sincronizado deixaria o avatar em "atenção" sem gasto nenhum.

### AV12. O que o Avatar guarda [ABERTO]
**Decisão:** o Avatar guarda o dia a que o `dailyLimitMet` se refere e as pendências do mês, separadas em contas e caixinhas. Assim, a tela do PR 3 pode dizer "1 conta atrasada, 1 aporte perdido". O mês das pendências é o mês desse dia.
- **Estado:** o estado e a cor são calculados do cumprimento e não são gravados. Assim, nunca ficam diferentes dele.
- **Cor:** a cor vem como nome (verde, amarelo, vermelho), e a tela escolhe o tom.

### AV13. Virada dentro de cada comando [ABERTO, AV3]
**Decisão:** cada comando do Avatar recebe o dia de hoje e faz a virada antes de reagir. Isso cumpre a "virada antes de cada entrega" do AV3, porque cada reação passa por ela. Também não deixa um cumprimento de ontem ao lado de um evento de hoje.
- **Relógio para trás:** se o dia de hoje é anterior ao guardado, não há virada.
- **Na leitura:** o `avatar()` entrega o que está pendente e aplica a virada numa cópia, só para mostrar. A leitura não grava nada.
- **Antes do primeiro evento:** enquanto o avatar não existe no banco, a leitura mostra um avatar novo, "bem" (AV6). Ele só é gravado na primeira reação. Duas reações simultâneas criando o avatar resultam num só: a segunda relê e refaz.

## 29. Diagnóstico da fatura do cartão (PL4)

O app usa o `balance` da conta de cartão como a fatura em aberto. Mas a documentação do Pluggy diz que, nos conectores do Open Finance (o caso do Meu Pluggy), o `balance` do cartão é o **limite usado**. O limite usado inclui as parcelas futuras e a fatura fechada que ainda não foi paga. Na prática, o limite do dia ficou menor do que devia. A documentação não diz como calcular a fatura atual. Ela só dá pistas: as transações da fatura que ainda não venceu vêm sem `billId`, e as parcelas futuras vêm como `PENDING`.

### CB1. Medir antes de escolher a fórmula [ABERTO]
**Decisão:** antes de mudar o cálculo, um teste manual (`#[ignore]`, como o do PL4) lê os dados reais da sua conexão. Para cada cartão, ele mostra só contagens e proporções, nunca valores, ids ou nomes:
- transações lançadas com e sem `billId`;
- transações pendentes até hoje e com data futura;
- quantas faturas o `/bills` devolve;
- proporções em relação ao `balance`:
  - a soma das lançadas sem `billId`;
  - o `balance` menos as pendentes futuras;
  - o limite usado (`creditLimit − availableCreditLimit`);
  - a última fatura do `/bills`;
- se a última fatura ainda vence depois de hoje.

A fórmula da fatura é escolhida com esse resultado, num PR seguinte.
**Janela:** 90 dias de transações, para ver a fatura fechada e a aberta inteiras.
**Segurança:** a leitura usa a mesma credencial e o mesmo cliente HTTP da sincronização (PL5). O diagnóstico não grava nada e não é usado pelo app.

### CB2. A fatura em aberto [ABERTO, resolve o risco do PL4]
**Resultado do diagnóstico (2026-12-21):**
- o limite usado é igual ao `balance`;
- todas as transações lançadas têm `billId`;
- há transações pendentes com data até hoje e com data futura;
- o `balance` menos as pendentes futuras é bem menor que ele;
- a última fatura fechada já venceu.

Conclusão: o `balance` inclui as parcelas futuras. As compras da fatura atual chegam como pendentes, e a última fatura fechada foi paga.
**Decisão:** fatura em aberto = `balance` − a soma das transações pendentes do cartão com data depois de hoje.
- **Valor:** o de cada transação em reais (`amountInAccountCurrency` quando vier, senão `amount`).
- **Sem negativo:** se a soma passar do `balance`, a fatura fica zero.
- **Fatura fechada:** a que ainda não foi paga continua contando, porque é devida.
- **Banco que não manda as parcelas futuras:** a fatura fica igual ao `balance`, como antes. O erro fica do lado seguro.
- **Transações pendentes:** continuam sem entrar como gasto (PL2). Elas só servem para calcular a fatura. **Mudado pelo PP1 (seção 31):** as do cartão com data até hoje passam a entrar como gasto.
**Alternativa descartada:** somar as pendentes até hoje. Deixaria de fora uma fatura fechada e não paga, e o app mostraria dinheiro a mais.

## 30. Receita esperada já importada e salário em partes (D6)

O Daily Limit só reconhecia uma receita esperada quando a transação era importada. Uma receita cadastrada depois de o depósito chegar nunca era reconhecida. Ela continuava "a receber" e somava ao disponível o mesmo dinheiro que já estava no saldo. Um salário pago em duas partes com a mesma descrição também não podia usar uma só palavra-chave: o primeiro depósito casava com as duas receitas, e nenhuma era marcada.

### IR1. Desempate pelo dia mais próximo [ABERTO, D6 + G4]
**Decisão:** quando mais de uma receita pendente casa com o depósito, vence a de dia previsto mais próximo da data do depósito, se só uma for a mais próxima. Se duas ficarem à mesma distância, nenhuma é marcada, como antes. O desempate vale tanto para a palavra-chave quanto para a regra de valor e dia. O dia previsto é limitado ao último dia do mês, como na regra de valor e dia.

### IR2. Procurar o depósito já importado [ABERTO, D6]
**Decisão:** ao cadastrar ou editar uma receita esperada, o app procura nas transações do mês atual que já foram importadas. Elas são lidas do Ingestion, como na SG10. A busca acontece no mesmo comando e na mesma gravação do cadastro, numa transação só.
- **Regras:** valem as mesmas do reconhecimento na importação, inclusive o IR1. Só a receita cadastrada pode ser marcada.
- **Ordem:** as transações são vistas em ordem de data, e vence a primeira que casa com essa receita.
- **Fica de fora:** transações de outro mês, saídas, transferências entre suas contas, saques e moedas que não sejam BRL.
- **Receita já recebida:** se ela já está marcada como recebida, nada muda.

### IR3. Um depósito, uma receita [ABERTO]
**Decisão:** a receita guarda a transação que a marcou como recebida. Uma transação que já marcou uma receita não marca outra, nem na busca do IR2 nem na importação. Assim, a primeira parte do salário não serve para as duas receitas.
- **Marcação à mão:** não guarda transação nenhuma.
- **Virada do mês:** a transação guardada sai junto com a marca de recebida.
- **Banco:** o campo novo tem valor padrão. As linhas antigas continuam legíveis, então o formato do banco não muda.

### IR4. Palavra-chave só no mês do depósito [ABERTO, D6]
**Decisão:** a palavra-chave também exige que o depósito seja do mês da receita, como a regra de valor e dia já exigia. Antes, um depósito do mês anterior com a palavra-chave podia marcar a receita do mês atual. Isso acontecia, por exemplo, com o salário passado trazido na primeira sincronização, e o limite ficava menor do que devia.

## 31. Compras pendentes do cartão (PL2, PL3)

No seu banco, uma compra no cartão fica pendente (`PENDING`) até a fatura vencer (CB2). O app só importava transações lançadas, então a compra só aparecia como gasto do dia, e na categoria dela, semanas depois. O limite já estava certo, porque a compra entra pela fatura em aberto (CB2).

### PP1. Compra pendente do cartão com data até hoje entra como gasto [ABERTO, muda PL2 e PL3]
**Decisão:** o adaptador do Pluggy importa uma transação pendente de um cartão, com data até hoje, como se fosse lançada. Muda o último item do PL3: agora são "transações lançadas, mais as pendentes do cartão com data até hoje".
- **Pendente com data futura:** continua fora. Ela é parcela futura e só serve para a fatura (CB2).
- **Pendente de conta corrente ou poupança:** continua fora. Pode ser um pagamento agendado, que ainda não saiu.
- **Quando ela é lançada:** o id costuma ficar o mesmo (documentação do Pluggy), e o Ingestion recusa um id repetido. Se o id mudar e a data, o valor e a descrição continuarem iguais, o hash (I4) recusa. As duas contam como duplicatas.
- **Limite contado uma vez:** a compra entra na fatura e nos gastos de hoje. Quando a fatura muda, o saldo-base do dia (D2) soma de volta os gastos de hoje, como já acontecia com uma compra lançada. Uma compra pendente com data anterior a hoje não muda o limite de hoje: ela só entra no histórico e na categoria.
- **Transações já gravadas:** não são importadas de novo. Nada que era lançado muda de hash.

### PP2. Riscos aceitos [RISCO]
- **Compra duplicada:** perto do fechamento da fatura, o Pluggy pode apagar a transação e criá-la de novo com outro id. Se a data, o valor ou a descrição também mudarem, ela entra duas vezes. O limite fica menor do que devia.
- **Compra cancelada:** o app nunca apaga uma transação importada. Se uma compra pendente for cancelada, ela continua como gasto, e o limite fica menor do que devia.
- **Exceção, limite maior:** uma compra pendente no cartão pode marcar uma conta fixa como paga (G4 aceita transações do cartão, como uma assinatura). Se essa compra for cancelada, a conta continua paga e a compra sai da fatura. Então o limite fica maior do que devia, até você desmarcar a conta. O mesmo já podia acontecer com um estorno de compra lançada.
- **Fatura antes da transação:** se uma sincronização trouxer a fatura com uma compra de hoje e só a seguinte trouxer a compra, com a fatura igual, a compra conta duas vezes até o fim do dia. Na virada do dia o saldo-base é refeito. O mesmo já acontecia com o saldo de conta corrente. Os dois vêm da mesma atualização do Meu Pluggy, então isso deve ser raro.
- **Se algum desses aparecer na prática:** marcar a transação como provisória e conferir a cada sincronização. Isso muda o modelo do Ingestion e do Daily Limit, e fica para outro PR.

### PP3. PR em cima do #32 [ABERTO]
**Decisão:** este PR sai da branch do #32 (CB2), ainda aberto, porque muda o mesmo laço de transações do adaptador. Depois que o #32 entrar, a base deste PR precisa ser trocada para a `main` à mão.

## 32. Salário pelo nome da empresa (D6)

Você não quer cadastrar o salário com valor e dia, só informar o nome da empresa. O app deduz o resto do extrato. Isso muda o D6, que pedia valor e dia no cadastro (decisão sua de 2026-12-21).

### SL1. Achar o salário pelo nome [DECIDIDO PELO USUÁRIO]
**Decisão:** você digita o nome da empresa. O app procura, nas transações já importadas dos últimos 90 dias, os depósitos com esse nome na descrição.
- **Depósitos que contam:** entradas em reais, que não sejam transferência entre suas contas nem saque. Uma entrada no cartão já é marcada como interna, então só sobram as de conta. Maiúsculas e minúsculas não importam.
- **Mês de referência:** o mês mais recente antes do atual com algum depósito. Se não houver, o mês atual. O mês anterior vem antes porque, no meio do mês, a segunda parte do salário pode ainda não ter chegado.
- **Partes:** cada depósito do mês de referência é uma parte, com o valor e o dia dele.
- **Prévia:** a tela mostra as partes, cada uma com uma caixa de marcar, e você confirma. Assim dá para tirar um 13º ou um bônus.
- **Confirmar:** cada parte marcada vira uma receita esperada (D6), com o nome como palavra-chave (G4) e a descrição "Salário <nome>" (com "parte N" se houver mais de uma). Tudo numa gravação só. No mesmo comando, o app procura o depósito do mês atual (IR2), e o IR1 liga cada depósito à parte de dia mais próximo.
- **Nada encontrado:** a tela avisa. Isso quer dizer que o seu banco não põe o nome na descrição do PIX. O próximo passo seria ler o nome do pagador que o Pluggy manda à parte (`paymentData.payer`), o que muda o Ingestion.
- **Receitas que já tinham esse nome:** são removidas na mesma gravação, e as novas entram no lugar. Se ficassem, a parte antiga já recebida prenderia o depósito do mês (IR3), e as partes de mesmo dia empatariam (IR1). Resultado: o app contaria com um salário que já entrou. Uma receita antiga com outra palavra-chave, ou sem nenhuma, não é reconhecida: remova-a à mão.
- **Ids:** cada parte usa o id do formulário mais "-1", "-2"... Repetir a confirmação do mesmo formulário (um clique duplo, duas chamadas ao mesmo tempo) grava as mesmas receitas, sem duplicar.
- **Segurança:** a busca lê só o banco local. O nome fica só na receita, como a palavra-chave já ficava.

### SL2. 90 dias de transações [ABERTO, muda PL2]
**Decisão:** a sincronização passa a pedir 90 dias de transações, em vez de 40. Com 40 dias, no meio do mês o mês anterior não vem inteiro, e o SL1 acharia só uma das partes. Também ajuda a média de 3 meses por categoria. Transações de dias passados não mudam o limite de hoje pelo Daily Limit: um gasto antigo é ignorado, e uma receita só é reconhecida no mês dela (IR4).
- **Limite de itens (I1):** 20.000 por tipo, bem acima do volume de uma pessoa em 90 dias.
- **Risco no Goals:** uma transferência antiga podia contar como aporte de uma caixinha criada depois dela. Resolvido pelo SL5.

### SL3. O valor esperado aprende com o depósito [ABERTO, D6 + D9]
**Decisão:** quando uma receita é marcada como recebida por uma transação, ela guarda o valor e o dia do depósito. Na virada do mês (D9):
- **Valor:** o menor entre o depósito deste mês e o do mês anterior. Sem depósito do mês anterior guardado, o menor entre o depósito e o valor esperado. Um aumento passa a contar no segundo mês com o valor novo. Um mês com bônus ou 13º não faz o app contar com dinheiro que não vem.
- **Dia:** o do último depósito.
- **Receita não recebida no mês:** valor e dia ficam como estavam.
- **Marcação à mão:** não ensina nada, porque não há depósito.
- **Editar a receita:** o valor digitado vira a referência, e o depósito do mês anterior guardado é esquecido.
- **Vale para toda receita reconhecida por transação**, não só para o salário pelo nome, porque a regra é a mesma.
- **Banco:** os campos novos têm valor padrão. Linhas antigas continuam legíveis, e o formato do banco não muda.

### SL4. Cadastro à mão continua [ABERTO]
**Decisão:** o formulário com valor, dia e palavra-chave continua, recolhido em "Outra receita", para rendas que não chegam por PIX com um nome fixo.

### SL5. Aporte só depois da criação da caixinha [DECIDIDO PELO USUÁRIO, muda G2 e G4]
**Decisão:** uma caixinha só reconhece aportes e resgates com data a partir do dia em que foi criada (decisão sua de 2026-12-21). O que veio antes já está no valor inicial que você digitou.
- **Por quê:** com 90 dias de transações (SL2), uma transferência antiga com a palavra-chave da caixinha contava como aporte. O valor guardado subia por cima do valor inicial, o aporte mensal caía, e o limite ficava maior do que devia.
- **No reconhecimento (G4):** uma transação de antes da criação não é candidata da caixinha, nem pela palavra-chave nem pelo valor e dia. Então ela também não cria empate com uma conta fixa: um pagamento de antes da caixinha existir vai só para a conta.
- **No Aggregate:** `RecordContribution` e o resgate com data anterior à criação são recusados com o erro novo `BeforeCreation`. A recusa é por regra e não é refeita.
- **O dia da criação conta:** o mais comum é criar a caixinha e transferir o primeiro aporte no mesmo dia. O risco contrário, um aporte de hoje que já entrou no valor inicial, contaria duas vezes até você corrigir o valor guardado.
- **Caixinhas antigas sem data de criação gravada:** continuam aceitando tudo, como antes.
- **Conta fixa:** não muda. Um pagamento antigo marca só o mês dele.
## 33. Caixinhas vindas do banco, parte 1: proteção e diagnóstico (G2, PL6)

Você quer que as caixinhas venham do banco e informar só a meta e o prazo (decisão sua de 2026-12-21). A caixinha vai seguir o saldo de um investimento ou de uma poupança do Open Finance (G2). Antes disso, dois passos: proteger o saldo contra um investimento que some da lista por falha de cobertura (PL6), e medir como as suas caixinhas chegam.

### CX1. Investimento só é zerado depois de faltar em 3 dias [DECIDIDO PELO USUÁRIO, muda I7, resolve a parte "ativo que para de vir" do PL6]
**Decisão:** quando um investimento não vem numa sincronização com a lista completa, ele não é zerado na hora. O app conta em quantos **dias diferentes** ele faltou, e só no 3º dia o trata como vendido (valor zero, como no I7).
- **Por quê dias, e não sincronizações:** o Meu Pluggy atualiza uma vez por dia. Apertar Atualizar três vezes seguidas não é evidência nova.
- **Dia:** a data UTC do momento da sincronização. O Ingestion não conhece fuso; o que importa é contar dias diferentes.
- **Voltou:** se o investimento aparece de novo, a contagem recomeça do zero.
- **Sincronização sem a lista completa** (falha ou conexão parcial, I7 e PL2): não conta.
- **Enquanto falta:** o investimento mantém o último valor conhecido e não levanta evento. Se ele foi mesmo vendido, o patrimônio fica maior do que é por até 3 dias. Quando ele for ligado a uma caixinha, o saldo dela fica parado nesse período. O dinheiro da venda entra na conta e aparece no saldo do dia normalmente.
- **Banco:** os campos novos têm valor padrão. As linhas antigas continuam legíveis, e o formato do banco não muda.

### CX2. Diagnóstico das caixinhas [ABERTO]
**Decisão:** um teste manual (`#[ignore]`, como o CB1) lê os investimentos e as contas da sua conexão e mostra só contagens, nunca nomes, ids ou valores:
- quantos investimentos há por tipo e subtipo, os códigos da Pluggy (por exemplo `FIXED_INCOME / CDB`);
- quantos trazem o valor aplicado (`amountOriginal`), separado do rendimento;
- quantas contas de poupança há.

O resultado decide, no PR seguinte, como o aporte do mês de uma caixinha vinculada é reconhecido: pela subida do valor aplicado, se o banco o informa, ou pela transferência no extrato, como hoje.
**Segurança:** a mesma credencial e o mesmo cliente HTTP da sincronização (PL5); nada é gravado.

**Resultado do CX2 (2026-12-21):** o dinheiro das caixinhas vem como renda fixa, e não como conta de poupança. A renda fixa traz o valor aplicado, que em parte dela é diferente do saldo.
- **Conclusão:** as caixinhas chegam como investimentos de renda fixa (CDB), não como poupança. O banco informa o valor aplicado, então o aporte do mês pode sair dele (CX6).
- **Pergunta nova:** cada aplicação numa caixinha pode virar um CDB separado. Nesse caso, a caixinha seria um grupo de investimentos, e cada aporte criaria mais um.

### CX2b. Medir os grupos pelo nome [ABERTO]
**Decisão:** o diagnóstico passa a contar também, só para renda fixa, sem mostrar nenhum nome:
- quantos nomes diferentes existem;
- o tamanho do maior grupo com o mesmo nome;
- quantos nomes se repetem em mais de um investimento;
- em quantos o valor aplicado difere do saldo, por tipo e subtipo.

Com isso se decide, no PR seguinte, se a caixinha segue um investimento ou um grupo pelo nome.

**Resultado do CX2b (2026-12-21):** os investimentos de renda fixa têm poucos nomes diferentes, e quase todos dividem o mesmo.
- **Conclusão:** o nome do investimento é o do produto ou do emissor, não o da caixinha. Pelo nome, o app não separa as caixinhas.
- **O que você informou:** só uma parte da renda fixa é de caixinhas. O resto, com as ações, é patrimônio (Wealth).

### CX2c. Procurar os nomes das suas caixinhas [ABERTO]
**Decisão:** um teste manual recebe os nomes das caixinhas numa variável de ambiente e procura cada um, sem diferenciar acentos, maiúsculas e espaços repetidos:
- em todos os campos de texto de cada investimento, inclusive os que o app ainda não lê;
- em todos os campos de texto das transações das contas (não dos cartões) dos últimos 90 dias.

Para cada caixinha ele mostra só quantos investimentos e quantas transações (entradas e saídas) têm o nome, e em quais campos da Pluggy. Os nomes procurados, os ids e os valores não aparecem; um nome de campo que não seja um identificador simples vira "OUTRO". Um nome com menos de 3 letras não é procurado.
O resultado decide como a caixinha é ligada ao banco: por um campo do investimento que traga o nome, pelo extrato, ou pelo total do grupo.


**Resultado do CX2c (2026-12-21):** nenhum dos nomes das caixinhas, nem as variações deles, aparece em campo algum dos investimentos nem nas transações da conta dos últimos 90 dias. O Open Finance não diz qual dinheiro é de qual caixinha.

## 34. Caixinhas que dividem o total do banco (G2)

Você escolheu (2026-12-21) ter as caixinhas no app dividindo o total que o banco informa. O banco manda cada aplicação como um CDB separado, com o valor aplicado e o saldo, mas sem dizer de qual caixinha ela é. Então o app pergunta, a cada aplicação ou resgate novo, de qual caixinha foi, e reparte o rendimento na proporção do que cada uma tem. A soma das caixinhas sempre bate com o banco.

**O plano aprovado (três PRs):**
- **PR A, CX6:** o investimento guarda o valor aplicado.
- **PR B, CX7 a CX9, Goals:** o grupo do banco (`SavingsGroup`), os movimentos sem caixinha, a atribuição a uma caixinha e o saldo pelo aplicado mais a parte no rendimento.
- **PR C, a tela:** a configuração "Do banco" e as perguntas na tela inicial.

### CX6. O valor aplicado do investimento [DECIDIDO PELO USUÁRIO, muda o InvestmentPosition]
**Decisão:** o investimento passa a guardar o **valor aplicado** (`amountOriginal` da Pluggy), além do saldo. O evento `InvestmentPositionUpdated` passa a levá-lo.
- **Sem o valor aplicado:** o investimento fica com o saldo do dia em que apareceu, e o que crescer depois é rendimento. Assim o rendimento nunca parece uma aplicação nova.
- **O valor aplicado deixa de vir:** fica o último conhecido.
- **Evento:** sai também quando só o valor aplicado muda (um resgate parcial pode baixar o aplicado antes do saldo).
- **Valor:** não pode ser negativo e tem a moeda do saldo. Um valor fora disso descarta a leitura, como um saldo inválido (I7).
- **Banco e eventos antigos:** o campo novo é opcional na leitura. Ele só é gravado quando difere do saldo; sem ele, vale o saldo. Assim uma linha antiga continua igual e o formato do banco não muda. Um evento antigo é lido sem ele.

### CX7. O grupo do banco (`SavingsGroup`) [DECIDIDO PELO USUÁRIO, termo novo]
**Termo novo da Ubiquitous Language:** `SavingsGroup` é um Aggregate novo do Goals. Ele representa o dinheiro que o banco informa sob um mesmo nome de investimento (por exemplo, os CDBs das caixinhas) e como esse total se divide.

**Ligação nova entre contextos:** o Goals passa a reagir ao `InvestmentPositionUpdated` do Ingestion. No modelo, esse evento só tem o Wealth como consumidor. O Context Map já liga Ingestion ao Goals (pelo `TransactionImported`), então a ligação vale pelo passo 4 do AGENTS.md e fica registrada aqui.

**Regras:**
- **Quais aplicações:** as do mesmo nome de investimento, comparado sem diferenciar maiúsculas e espaços nas pontas. O id do grupo é esse nome normalizado, com até 100 letras, para caber no id do movimento (`grupo:<id>:<número>`, até 128). Por isso há no máximo um grupo por nome, e duas criações simultâneas deixam só uma gravar.
- **O dono de cada real:** o grupo guarda quanto do total é de cada caixinha e quanto está "fora das caixinhas". A soma dessas partes, mais os movimentos sem caixinha, é sempre igual ao total que o banco informa.
- **Criação:** o app lê as aplicações que já existem e as entrega ao grupo, junto com quanto cada caixinha tem hoje, como você informar. O que sobra fica "fora das caixinhas", e não com a última caixinha. Assim, CDBs com o mesmo nome que não são de caixinha nunca entram numa caixinha sem você dizer. A soma informada não pode passar do total.
- **Leitura nova de uma aplicação:**
  - **Aplicação nova** (id que o grupo não conhece, com o nome do grupo e saldo positivo): movimento de aplicação no valor aplicado. O que o saldo tiver além disso é rendimento.
  - **Valor aplicado que sobe ou desce:** aplicação ou resgate da diferença.
  - **Saldo zero:** a aplicação acabou, porque o CX1 zera o saldo e mantém o aplicado. Isso é um resgate do último saldo dela, com o rendimento, que é o valor que o banco mostra saindo. Ela sai do grupo.
  - **O resto da mudança do saldo é rendimento**, dividido entre as caixinhas e o "fora" na proporção do que cada parte tem, em centavos, pelo maior resto, com desempate pela ordem das partes. Sem partes com saldo, vai para o "fora".
  - **A mesma leitura duas vezes não muda nada.**
- **Movimento sem caixinha:** tem um número próprio, crescente dentro do grupo, o tipo (aplicação ou resgate), o valor e a data. A data é a do dia da sincronização, porque o Open Finance não informa o dia da aplicação.
- **Atribuição:** você atribui o movimento a uma caixinha ou ao "fora". A parte escolhida recebe o valor, ou perde no resgate. Um resgate maior que a parte é recusado. Atribuir de novo à mesma parte não faz nada, e atribuir a outra é recusado. Com caixinha, o próprio evento da atribuição leva a parte nova dela, com a versão, para a caixinha ligar, contar o movimento e ficar com a parte de uma vez só.
- **Devolução (o que foi segurado volta):**
  - se a caixinha recusar o movimento, ele volta a ficar sem caixinha. Se ela já tiver saído do grupo, o valor sai do "fora" e ela não volta;
  - se a caixinha recusar a parte dela (já ligada a outro grupo), ou for encerrada, essa parte vai para o "fora".
- **Partes das caixinhas:** toda mudança na parte de alguma caixinha publica as partes de todas, com uma versão crescente.

**Mudado pelo LN1 (seção 46) e pelo UG1 (seção 47):** um nome com mais de 100 letras também vira grupo, e um grupo pode ser desligado do banco.

### CX8. A caixinha ligada ao grupo [DECIDIDO PELO USUÁRIO]
- **Ligar:** a primeira parte publicada liga a caixinha ao grupo, ou a primeira atribuição a ela. O valor guardado passa a ser essa parte (na atribuição, sem o movimento, que conta como aporte), e o aporte do mês é recalculado sobre ele, como numa edição (G7, G10).
- **Um grupo só:** uma caixinha fica ligada a um único grupo; a parte de outro grupo é recusada.
- **Atualizar:** a parte de uma versão nova vira o valor guardado. A diferença que não veio de um movimento atribuído conta como rendimento do mês (G10, G14). Uma versão já vista não muda nada, então a mesma parte entregue duas vezes não conta em dobro.
- **Movimento atribuído:**
  - uma aplicação vira um aporte do mês, ligado como `Assigned`, com o id `grupo:<grupo>:<número>` no lugar da transação;
  - um resgate vira um resgate da caixinha;
  - o mesmo movimento nunca conta duas vezes, e uma atribuição já vista (pela versão) não muda nada;
  - um movimento de antes da criação da caixinha já estava no valor inicial (SL5): ele não vira aporte, e a parte vira o novo valor guardado.
- **O que deixa de valer para a caixinha ligada:**
  - o rendimento digitado à mão é recusado, porque vem do banco;
  - o reconhecimento pelo extrato (G4, G12, G13) não a usa mais. Assim, a saída "Aplicação" do extrato não conta como um segundo aporte.
- **Encerrada:** ignora as partes.

### CX9. Riscos registrados
- **Resgate total atrasado:** só aparece depois dos 3 dias do CX1. O dinheiro já está no saldo da conta, então o limite do dia fica certo; só a caixinha atrasa.
- **Resgate parcial sem mudança no aplicado:** se o banco baixar só o saldo, sem baixar o valor aplicado, o app lê como rendimento negativo, dividido entre as partes.
- **Saída da aplicação que não parece aplicação:** se o extrato não a reconhecer como transferência interna (I3, "APLICACAO" ou categoria de investimentos), ela conta como gasto. O comando para marcá-la como transferência interna existe, mas ainda não tem botão na tela (RV2).
- **Conferir o total:** a tela (PR C) mostra o total do grupo e o "fora das caixinhas", para você conferir com o app do banco.
- **Divisão do PR B:**
  - **B1:** o domínio do Goals (o `SavingsGroup`, a caixinha ligada e o reconhecimento) e o repositório em memória.
  - **B2:** a ligação no app, as reações e devoluções, o SQLite e o teste de ponta a ponta.

### CX10. O grupo ligado no app (PR B2) [DECIDIDO PELO USUÁRIO]
- **Leitura do banco:** o consumidor `Goals`, que já recebe os eventos do Ingestion, passa a traduzir também o `InvestmentPositionUpdated` e entrega a leitura a cada grupo, um por gravação. Só vale para BRL e para eventos com o valor aplicado (CX6); um evento antigo, sem ele, é ignorado. A data do movimento é o dia da entrega.
- **Reações do Goals ao próprio Goals:** ficam no consumidor `GoalsCatchUp`, que já é o Goals reagindo aos seus eventos e roda antes do Daily Limit. Assim, o aporte que nasce de uma atribuição chega ao limite na mesma entrega.
  - `SavingsGroupShared`: cada caixinha recebe a sua parte.
  - `GroupMovementAssigned`: a caixinha conta o movimento.
  - `SavingsBoxClosed`: cada grupo leva a parte da caixinha para o "fora".
- **Devoluções:**
  - **Caixinha que recusa o movimento** (encerrada, de outro grupo ou sumida): o movimento volta a ficar sem caixinha e a parte dela sai do grupo.
  - **Caixinha que recusa a parte** (de outro grupo ou sumida): a parte sai do grupo.
  - A devolução é a reação, e não uma recusa registrada.
- **Comandos para a tela:**
  - `bank_group_options`: os nomes de investimento em BRL com saldo, ainda sem grupo, com quantas aplicações e o total de cada um.
  - `create_savings_group`: o nome e quanto cada caixinha tem. O app lê as aplicações de hoje no Ingestion, o que é ler outro Aggregate antes de decidir. As caixinhas precisam existir, estar abertas e não ter grupo.
  - `savings_groups`: o total, o "fora", as partes e os movimentos sem caixinha de cada grupo.
  - `assign_group_movement`: atribui o movimento a uma caixinha, ou ao "fora" sem caixinha, e entrega os eventos. Se a caixinha recusar e o movimento voltar, o comando avisa que foi recusado.
- **Banco local:** tabela `savings_groups` no formato 8, com concorrência otimista e a outbox do Goals na mesma transação.
- **Limitação: resgate maior que qualquer parte.** Um movimento vai inteiro para uma parte só. Um resgate de uma aplicação antiga com dinheiro de duas caixinhas, maior que a parte de cada uma, só pode ir para o "fora" se o "fora" tiver o bastante. Dividir um movimento entre partes fica para a PR C, se você quiser.

### CX11. A tela das caixinhas do banco e a divisão de um movimento (PR C) [DECIDIDO PELO USUÁRIO]
**A divisão** (você pediu, 2026-12-21):
- **No domínio:** um movimento sem caixinha pode ser dividido em partes. Cada parte vira um movimento novo sem caixinha, com número próprio, o mesmo tipo e a mesma data.
- **Regras:** as partes somam exatamente o valor do movimento; são pelo menos duas; e cada uma é positiva.
- **Atribuição:** cada parte é atribuída como qualquer movimento, e as devoluções continuam iguais.
- **Uma gravação só:** o app divide e atribui as partes na mesma gravação do grupo. Se o grupo recusar uma parte (por exemplo, um resgate maior que a parte da caixinha), nada muda. Se a caixinha recusar a parte depois (encerrada, ou seguindo outro grupo), só essa parte volta a ficar sem caixinha; as outras ficam.

**A tela:**
- **Caixinhas, seção "Do banco":**
  - **Sem grupo:** a seção lista os nomes de investimento com saldo, com quantas aplicações e o total. Você escolhe um e informa quanto cada caixinha aberta tem hoje.
  - **"Fica com o resto":** você marca "Fica com o resto" numa caixinha deixada em branco, e ela recebe o que sobra do total. O plano aprovado preenchia a última caixinha; o botão deixa você escolher qual. O que não for de nenhuma fica "fora das caixinhas".
  - **Com grupo:** a seção mostra o total do banco, as partes e o "fora", para você conferir com o app do banco.
- **Caixinha que segue o banco:** mostra "segue o banco" e não tem o botão "Informar rendimento".
- **Início:**
  - cada movimento sem caixinha aparece como "Nova aplicação de R$ X em DD/MM/AAAA" ou "Resgate de R$ X em DD/MM/AAAA";
  - há um botão por caixinha que pode recebê-lo (as do grupo e as abertas sem grupo), mais "Fora das caixinhas" e "Dividir";
  - "Dividir" abre um valor por caixinha e um para o "fora", que precisam somar o valor do movimento.

**Mudado pelo NB5 (seção 52):** a seção "Do banco" saiu, com o "Fica com o resto". Cada caixinha é ligada no bloco dela. A divisão de um movimento e o Início continuam.

## 35. O avatar na tela inicial (passo 10, PR 3)

Detalha o AV7 na tela Início.

### AV14. O texto do avatar [ABERTO, AV7]
**Decisão:** ao lado da gota ficam o estado e o motivo.
- **Estado:** "Bem", "Atenção" ou "Mal", com a primeira letra maiúscula.
- **Motivo:** feito das partes que não estão cumpridas, nesta ordem, separadas por ", ":
  - "Limite de hoje estourado", quando o gasto de hoje passou do limite (o `dailyLimitMet` é sempre o de hoje, A1);
  - "1 conta atrasada" ou "N contas atrasadas";
  - "1 aporte perdido" ou "N aportes perdidos".
- **Contagem zero:** a parte some.
- **Tudo cumprido:** "Tudo em dia". Isso acontece exatamente quando o estado é "Bem".

**Mudado pelo VS7 (seção 53):** o avatar fica no centro do Início. O texto é o mesmo.

### AV15. A gota [MODELO A3, A4]
**Decisão:** um desenho original em SVG, feito no próprio código, sem imagem de fora:
- **bem:** redonda, com sorriso, verde;
- **atenção:** com a borda ondulada e a boca reta, amarela;
- **mal:** caída, mais larga embaixo, com a boca triste, vermelha.

A forma e a boca mudam junto com a cor, para quem não distingue as cores. O desenho tem `role="img"` e um rótulo com o estado e o motivo, para leitores de tela.

### AV16. Quando o avatar some [ABERTO]
**Decisão:** o avatar não aparece:
- enquanto carrega;
- quando a leitura falha. A tela continua com o valor do dia, sem uma segunda mensagem de erro;
- quando ainda não há dados ("Ainda não há dados") ou o valor do dia não pôde ser lido. Antes da primeira sincronização o avatar nasce "bem" (AV6), e uma gota sorrindo ao lado de "Ainda não há dados" daria a impressão errada.

### AV17. Quando o avatar é relido [ABERTO]
**Decisão:** junto com o valor do dia. Toda vez que o valor do dia é recalculado (ao abrir, depois de uma sincronização, de um cadastro numa aba ou da virada do dia), o avatar é lido de novo, numa thread de trabalho, porque a leitura entrega antes os eventos pendentes e grava no banco (UI13).

### UI25. Déficit e estouro separados no Início [ABERTO, ajusta o UI12, D8]
**Situação:** o UI12 chamava todo restante negativo de "passou do limite". Mas o restante também fica negativo sem gasto nenhum, quando as contas e os aportes do mês passam do saldo e o limite do dia já nasce negativo. Nesse caso a tela dizia "Você passou R$ 9,10 do limite de hoje", enquanto o avatar, pelo AV11, dizia que o limite estava cumprido.
**Decisão:** com o restante negativo, o valor grande continua R$ 0,00 (D8), e a tela separa as duas causas:
- **Déficit**, quando o limite de hoje é negativo: "As contas e os aportes do mês passam do seu saldo em R$ X. Não sobra limite para hoje." X é o tamanho do limite negativo, o aviso que o D8 pede.
- **Estouro**, quando o gasto de hoje passa do maior entre o limite e zero (a mesma regra do AV11): "Você passou R$ Y do limite de hoje. O excesso é diluído nos próximos dias." Y é o gasto menos esse maior.
- **Os dois juntos:** as duas linhas aparecem.

Assim a tela só diz "você passou" quando o avatar diz "Limite de hoje estourado". A mudança é só na tela: nenhuma regra do domínio muda.

## 36. A aba Categorias (passo 10, PR 4)

Detalha o DV1.

### DV2. Quais categorias aparecem [ABERTO, DV1]
**Decisão:** aparece a categoria com gasto no mês atual ou com média maior que zero. A média conta como zero os meses sem gasto a partir do primeiro (D12). Então uma categoria sem gasto há mais de 3 meses tem média zero e não aparece, em vez de ficar na lista como "R$ 0,00 de R$ 0,00".

### DV3. Média zero com gasto no mês [ABERTO, D12]
**Decisão:** a categoria tinha meses anteriores, mas sem gasto neles, e agora tem gasto. Pela regra do D12 (total > 1,2 × 0), isso é desvio. Ela aparece destacada e no topo da lista, porque a porcentagem seria infinita. No lugar da porcentagem aparece "sem gasto nos meses anteriores".

### DV4. De onde vem o destaque [ABERTO, D12]
**Decisão:** do cálculo de agora, com a mesma regra e o mesmo fator do D12, que o domínio expõe numa consulta só, usada também na detecção. Não vem dos alertas já emitidos: uma reclassificação pode baixar o total depois do alerta, e o alerta não é desfeito (D12). A tela mostra o mês atual.

### DV5. A porcentagem [ABERTO]
**Decisão:** o total dividido pela média, vezes 100, arredondado para cima até um número inteiro. Assim um destaque nunca mostra "120%": 120,00% fica 120% sem destaque, e 120,01% fica 121% com destaque. A conta é feita em decimal, sem ponto flutuante (UI12).

### DV6. Ordem [ABERTO, DV1]
**Decisão:**
1. as de média zero com gasto (DV3);
2. as com média, da maior proporção exata para a menor;
3. as sem histórico.

Os empates vão pelo nome, sem diferenciar maiúsculas.

### DV7. Quando a aba é lida [ABERTO]
**Decisão:** ao abrir a aba e sempre que o valor do dia é recalculado, numa thread de trabalho, porque a leitura entrega antes os eventos pendentes, como no AV17. Se a leitura falhar, a aba mostra o erro, como as outras abas.

## 37. O patrimônio (passo 11, PR W1)

O Aggregate Wealth no crate `wealth`, ligado ao Ingestion pelo `InvestmentPositionUpdated`. Ligação já prevista no Context Map e no fluxo de eventos.

### WL1. Um Wealth só [MODELO E1]
**Decisão:** o app tem um Wealth, de id fixo `wealth`. Duas criações simultâneas deixam um só (E1).

### WL2. A posição que vale [ABERTO]
**Decisão:** o `InvestmentPositionUpdated` traz o estado inteiro da posição. Wealth troca a posição pelo que o evento traz:
- **Valor zero:** a posição sai (I7, CX1). Uma posição que não existe e chega com zero não muda nada.
- **Evento mais antigo:** Wealth guarda o `occurredOn` do último evento aplicado a cada posição e ignora um evento estritamente mais antigo para a mesma posição. Um evento com o mesmo `occurredOn` é aplicado: a entrega repetida dá o mesmo resultado, e os testes usam um relógio fixo.
- **Campo novo:** o `occurredOn` da posição não está no `ConsolidatedPosition` do modelo. É o que torna a reação segura para eventos repetidos ou fora de ordem.
- **Posição removida:** o `occurredOn` dela vai embora junto. Um evento mais antigo da mesma posição a traria de volta, mas a entrega segue a ordem da fila, então isso só aconteceria com o relógio voltando no tempo entre duas sincronizações. Aceito, para não guardar posições que não existem mais.
- **Relógio para trás:** se o relógio voltar entre duas sincronizações, o evento novo de uma posição pode parecer mais antigo e ser ignorado até a próxima mudança dela. Aceito pelo mesmo motivo.

### WL3. Moeda e validação [ABERTO]
**Decisão:** o patrimônio é em reais. Wealth recusa uma posição com outra moeda, com valor negativo, ou com nome ou ticker fora das regras do Ingestion (nome obrigatório até 200 caracteres, ticker até 20, sem caractere de controle). A recusa é registrada pelo despachante, como nos outros consumidores. Somar moedas diferentes daria um total errado, e esconder a posição em silêncio também. O total é somado sem estouro: um total que estouraria é recusado.

### WL4. Quando sai o WealthConsolidated [ABERTO]
**Decisão:** quando a posição ou o total mudam, e uma vez na criação do Wealth. Um evento ignorado ou que não muda nada não levanta evento. O evento vai para a outbox com a origem `wealth`. Ninguém reage a ele ainda, então ele segue a regra dos eventos sem consumidor e sai da fila depois de 30 dias (P5).

### WL5. O Wealth nasce das posições que já existem [ABERTO, P5]
**Decisão:** como a fila é limpa (P5), o consumidor novo não pode reconstruir o patrimônio a partir dela. Na entrega, antes do consumidor do Wealth, se o Wealth ainda não existe:
1. o app lê o número do último evento do Ingestion na fila;
2. lê as posições atuais do Ingestion (só leitura, sem alterar o Ingestion), inclusive as que estão faltando há menos de 3 dias, que guardam o último valor (CX1), e cria o Wealth com as de valor maior que zero;
3. move o cursor do consumidor do Wealth para aquele número.

Ler o número antes das posições garante que as posições já contêm tudo até ele; os eventos depois dele são entregues normalmente e só repetem ou atualizam o que já está lá. As posições criadas assim não têm `occurredOn` e aceitam qualquer evento.
- **Falha no meio:** se o Wealth foi criado e o cursor não andou, a próxima entrega repassa o que ainda está na fila, em ordem, e chega ao mesmo resultado.
- **Posição recusada pelas regras do WL3:** fica de fora da criação, porque não há evento para registrar a recusa.
- Um banco novo, sem posições, cria um Wealth vazio na primeira entrega.

### WL6. O consumidor `Wealth` [ABERTO, E2]
**Decisão:** o consumidor novo `Wealth` lê os eventos do Ingestion, depois do Goals (é o último de `OF_INGESTION`). Só o `InvestmentPositionUpdated` o interessa; os outros eventos são entregues sem fazer nada. Enquanto ele não receber, a fila do Ingestion não é limpa além do cursor dele (P5).

### WL7. A consulta do patrimônio [ABERTO]
**Decisão:** `App::wealth()` entrega antes o que estiver pendente e devolve o total e as posições, do maior valor para o menor (empate pelo nome). Os valores vão em texto com 2 casas, como nas outras telas. Se o Wealth não existir depois da entrega, a criação falhou e a consulta devolve "armazenamento indisponível", em vez de mostrar um patrimônio zero que não é verdade.

### WL8. Formato 9 do banco [ABERTO, P3]
**Decisão:** a tabela `wealth` (id, versão, estado em JSON), como as outras. A linha volta pelo `restore` do domínio, que confere de novo o total igual à soma das posições.


## 38. O plano de aposentadoria (passo 11, PR W2)

O Aggregate RetirementPlan no crate `wealth`, ao lado do Wealth, porque é o mesmo Bounded Context. As 6 perguntas, as fórmulas, a projeção anual e as validações da taxa de retirada e das idades foram aprovadas no plano do passo 11.

O usuário aprovou em 22/12/2026 estes 9 pontos que estavam em aberto:
- os limites de idade, renda, aporte e rentabilidade;
- o arredondamento;
- o "atinge a meta";
- o recálculo manual;
- o Wealth ausente;
- as respostas guardadas;
- os campos novos da projeção.

Os detalhes abaixo são decisões minhas, ainda não vistas pelo usuário:
- a taxa de retirada com até 4 casas (RP3);
- o `wealthUsed` guardado sem arredondar (RP8);
- um evento novo a cada cálculo (RP10);
- o estouro tratado como questionário inválido (RP11);
- a recusa da linha cuja projeção não bate com as respostas (RP2, RP7);
- a data do cálculo mostrada no dia de São Paulo (RP11).

### RP1. Um plano só [MODELO E1]
**Decisão:** o app tem um RetirementPlan, de id fixo `retirement`. Ele nasce na primeira resposta do questionário. Duas primeiras respostas simultâneas deixam um plano só: a que chega depois relê e responde de novo sobre o plano que já existe.

### RP2. As 6 perguntas [ABERTO, aprovado no plano]
**Decisão:** o questionário tem 6 perguntas: idade atual, idade da aposentadoria, renda mensal desejada em reais de hoje, aporte mensal planejado, rentabilidade real anual (%) e taxa de retirada (%).
- **Como ficam guardadas:** como no modelo, uma lista de `QuestionnaireAnswer { question, answer }` em texto. A pergunta é uma chave fixa (`current_age`, `retirement_age`, `desired_monthly_income`, `monthly_contribution`, `annual_real_return`, `withdrawal_rate`), não o texto da tela: mudar o texto da tela não torna ilegíveis os planos gravados.
- **A taxa de retirada:** fica também em `withdrawalRate`, como no modelo. Ao ler do banco, a lista precisa ter as 6 chaves, sem repetição nem chave desconhecida, e o `withdrawalRate` precisa ser igual à resposta da taxa; senão a linha é recusada.

### RP3. Limites das respostas [ABERTO]
**Decisão:**
- **Idades:** inteiras, de 0 a 120. A idade da aposentadoria é maior que a atual (aprovado no plano), então a projeção tem de 1 a 120 anos.
- **Renda mensal desejada:** maior que 0, até 2 casas. Com renda 0, a meta seria zero e o plano não teria sentido.
- **Aporte mensal:** 0 ou mais, até 2 casas.
- **Rentabilidade real anual:** maior que −100 e até 100, até 4 casas. O negativo é aceito porque o retorno real pode ficar abaixo da inflação.
- **Taxa de retirada:** maior que 0 e até 100 (aprovado no plano), também até 4 casas, a mesma precisão da rentabilidade.
- Uma resposta fora disso recusa o questionário inteiro, e nada muda.

### RP4. As contas [ABERTO, aprovado no plano]
**Decisão:**
- `targetAmount = renda × 12 ÷ (taxa ÷ 100)`;
- `monthlyWithdrawal = targetAmount × (taxa ÷ 100) ÷ 12`, calculada sobre a meta antes do arredondamento;
- **projeção:** começa no patrimônio usado e, a cada ano até a aposentadoria, `saldo = saldo × (1 + r) + 12 × aporte`.

Tudo em `Decimal` com operações conferidas, sem ponto flutuante nem potência fracionária. Uma conta que estouraria recusa o questionário.

### RP5. Arredondamento [ABERTO]
**Decisão:** o arredondamento é o comum, metade para cima (0,005 vira 0,01). O saldo da projeção é arredondado para centavos ao fim de cada ano, como um extrato. A meta e a retirada mensal são arredondadas uma vez, no fim.

### RP6. "Atinge a meta" [ABERTO]
**Decisão:** o plano atinge a meta quando o valor projetado, já arredondado, é igual ou maior que a meta arredondada. Assim, o sim ou não nunca contradiz os números da tela.

### RP7. Campos novos na RetirementProjection [ABERTO]
**Decisão:** além de `targetAmount`, `monthlyWithdrawal` e `calculatedAt`, que estão no modelo, a projeção guarda:
- `projectedAmount`, o valor projetado na idade da aposentadoria;
- `reachesTarget`, se ele atinge a meta;
- `wealthUsed`, o patrimônio usado no começo da projeção.

A RetirementProjection continua sendo substituída por inteiro quando o questionário muda. Ao ler do banco, a projeção é recalculada a partir das respostas e do `wealthUsed` e precisa ser igual à gravada (a invariante "o plano é calculado a partir das respostas"); senão a linha é recusada.

### RP8. O patrimônio usado [ABERTO]
**Decisão:** quem responde o questionário lê o total do Wealth na hora (ler outro Aggregate para decidir é permitido) e o passa ao RetirementPlan. O plano guarda o valor, não uma referência ao Wealth.
- **Precisão:** o `wealthUsed` é o total exato do Wealth, sem arredondar, e a tela o mostra com 2 casas, do mesmo jeito que a aba Patrimônio. As duas telas mostram o mesmo número.
- **Wealth ausente:** se ele não existir depois da entrega, a resposta dá "armazenamento indisponível", como no WL7. Um patrimônio que existe e vale zero é aceito.
- **Validação:** o RetirementPlan recusa um patrimônio que não seja em reais ou que seja negativo.

### RP9. Sem recálculo automático [ABERTO]
**Decisão:** o plano não é recalculado quando o patrimônio muda; nenhum consumidor novo lê o WealthConsolidated. A tela mostra a data do cálculo e o patrimônio usado, e o "Recalcular" responde de novo com as respostas guardadas e o patrimônio de agora.
- **Respostas guardadas:** o recálculo as relê a cada tentativa, para não sobrescrever um questionário mais novo com as respostas antigas.
- **Sem plano:** o recálculo dá "plano não existe".

### RP10. O RetirementPlanGenerated [MODELO]
**Decisão:** cada resposta e cada recálculo levantam um RetirementPlanGenerated, com a projeção inteira, mesmo com as mesmas respostas: o usuário pediu um cálculo novo, com data nova. O evento vai para a outbox com a origem `retirement`. Ninguém reage a ele ainda, então ele sai da fila depois de 30 dias (P5).

### RP11. Serviços do app [ABERTO]
**Decisão:**
- `answer_retirement_questionnaire(input)` entrega antes o que estiver pendente, lê o total do Wealth e responde.
- `recalculate_retirement_plan()` faz o mesmo com as respostas guardadas.
- Num conflito de versão ou numa criação simultânea, os dois serviços releem e refazem, com um número limitado de tentativas.
- `retirement_plan()` só lê, sem entregar nada, e devolve o plano ou nada. Os valores vão em texto com 2 casas, junto com as respostas, para o formulário vir preenchido.
- **A data do cálculo:** o `calculatedAt` é gravado como o instante (em UTC), e a tela recebe a data dele em São Paulo, como o "hoje" do app (D3). Sem isso, um cálculo depois das 21h mostraria o dia seguinte.
- **Erros novos:** questionário inválido (`InvalidRetirementQuestionnaire`) e plano que não existe (`UnknownRetirementPlan`).

### RP12. Formato 10 do banco [ABERTO, P3]
**Decisão:** a tabela `retirement_plans` (id, versão, estado em JSON), como as outras. A linha volta pelo `restore` do domínio, que confere tudo de novo (RP2, RP7).

## 39. As abas Patrimônio e Aposentadoria (passo 11, PR W3)

As telas do Wealth (§37) e do RetirementPlan (§38). Plano aprovado em 2026-12-22.

### WU1. A aba Patrimônio [ABERTO, WL7, PL6]
**Decisão:** a aba mostra o total e as posições do maior valor para o menor, cada uma com o nome, o ticker (quando houver) e o valor. Não separa ações de outros ativos, porque o evento não traz o tipo do ativo. A nota do PL6 fica sempre à vista: a aba mostra só o que o banco informa.
- **Ticker vazio:** na renda fixa, a linha mostra só o nome.
- **Sem posições:** "Nenhum investimento informado pelo banco ainda.", com a nota do PL6.

**Mudado pelo WD1 (seção 49), pelo AC4 (seção 50) e pelo WT1 (seção 51):** o patrimônio fica na aba das caixinhas, o evento traz a classe do investimento, e a tela separa os tipos.

### WU2. Quando a aba Patrimônio é lida [ABERTO, DV7]
**Decisão:** ao abrir a aba e sempre que o valor do dia é recalculado (o que inclui depois de cada atualização), numa thread de trabalho, porque `wealth()` entrega antes os eventos pendentes e grava no banco. Com erro, a aba mostra a mensagem, como as outras.

### WU3. O formulário da aposentadoria [ABERTO, RP3]
**Decisão:** as 6 perguntas, preenchidas com as respostas guardadas quando há plano. Cada campo é conferido antes do envio, com os limites do domínio, e cada erro tem a sua mensagem:
- idades inteiras de 0 a 120, a da aposentadoria maior que a atual;
- renda maior que zero e aporte zero ou mais, no formato de valor das outras abas (até 2 casas);
- rentabilidade acima de −100 e até 100, e taxa acima de 0 e até 100, com vírgula ou ponto e até 4 casas.
- **Sinal:** só a rentabilidade aceita sinal negativo, com hífen ("-") ou o sinal de menos ("−").
- **Depois de salvar:** o formulário continua preenchido com o que foi salvo.

### WU4. As escritas [ABERTO, RP11]
**Decisão:** salvar e recalcular rodam numa thread de trabalho, porque entregam antes os eventos pendentes. Os botões ficam desligados enquanto a operação roda, para um clique duplo não mandar duas vezes.

### WU5. O resultado [ABERTO, RP6, RP8]
**Decisão:** a meta, a retirada mensal, o valor projetado e "Atinge a meta" ou "Não atinge a meta", escrito em texto e não só pela cor. Abaixo vem "Calculado em DD/MM/AAAA com patrimônio de R$ X. Clique em Recalcular para usar o patrimônio atual." A tela não compara com o patrimônio de hoje e não mostra quanto falta, porque esse número não vem do domínio.

### WU6. Recalcular e quando a aba é lida [ABERTO, RP9]
**Decisão:** o "Recalcular" só aparece quando há plano, sem pedir confirmação, porque refaz a conta com as mesmas respostas. A aba lê o plano ao abrir e depois de salvar ou recalcular. Ela não relê depois de cada atualização, porque o plano não muda sozinho.

### WU7. A explicação das contas [ABERTO]
**Decisão:** uma linha curta acima do formulário diz como as contas são feitas: a meta é a renda de 12 meses dividida pela taxa de retirada, e a projeção soma ao patrimônio os rendimentos e os aportes, ano a ano.

## 40. O domínio do On-Demand AI (passo 12, PR A1)

O crate `ai-advisor`, com o Aggregate AnalysisRequest, construído como o IA1 diz: o app monta o texto, o usuário confere, copia e cola no claude.ai. Plano aprovado em 2026-12-22.

### AI1. Os dados entram já agregados [ABERTO, invariante "só dados agregados e anonimizados"]
**Decisão:** o domínio não recebe texto livre vindo do banco. Cada tipo de pedido recebe só números e datas: valores de caixinhas, contas fixas, posições e plano de aposentadoria. Os nomes nem chegam ao domínio. O único texto aceito é o ticker, que precisa ter o formato da B3 (4 letras e 1 ou 2 dígitos, como PETR4, BOVA11 ou AAPL34). Uma posição com ticker fora desse formato conta como "outros ativos".
- **Segunda barreira:** o texto montado passa por uma conferência que recusa um formato de CPF ou CNPJ, um UUID (como os ids de conta e de conexão do Pluggy) ou uma sequência de 9 dígitos ou mais. A mesma conferência vale ao ler um pedido do banco.

### AI2. Rótulos no lugar dos nomes [ABERTO, aprovado no plano]
**Decisão:** as caixinhas viram "Caixinha 1", "Caixinha 2"… e as contas fixas viram "Conta fixa 1"…, na ordem em que chegam. Os nomes das contas vêm de descrições de transação, e os das caixinhas podem ter algo pessoal.

### AI3. Valores arredondados [ABERTO, aprovado no plano]
**Decisão:** os valores em reais vão arredondados para reais inteiros, com metade para cima ("R$ 1.235"). No pedido sobre ações, cada ação vai como ticker e porcentagem do patrimônio, com 1 casa, sem valor em reais. A renda fixa e os ativos sem ticker vão juntos como "renda fixa e outros ativos: X%".

### AI4. O conteúdo de cada tipo [ABERTO]
**Decisão:**
- **Planos de longo prazo:** o mês de referência, o patrimônio investido, o plano de aposentadoria (respostas e resultado) e as caixinhas (meta, já guardado, prazo e aporte mensal).
- **Orçamento de caixinhas:** o mês de referência, as caixinhas e as contas fixas (valor e dia). Só usa o Goals, como o Context Map liga.
- **Pesquisa sobre ações:** as ações com a porcentagem e o total da renda fixa e dos outros ativos.

Cada texto termina com o que se pede ao Claude e com "Responda em português".
- **Nada a analisar:** o pedido é recusado, sem nada gravado, quando não há caixinha nem plano de aposentadoria (planos de longo prazo), quando não há caixinha (orçamento) ou quando não há ação com ticker válido (pesquisa).

### AI5. A resposta colada [ABERTO, IA1]
**Decisão:** colar a resposta levanta o AnalysisAnswered. Colar de novo troca a resposta e levanta outro evento, porque o usuário pode trazer uma resposta melhor.
- **Formato:** a resposta não pode ser vazia, tem no máximo 100.000 caracteres e não pode ter caracteres de controle, fora quebra de linha e tabulação.
- **Lugar:** ela só fica no computador. A conferência do AI1 não vale para a resposta, que não sai do app.

### AI6. Só por clique [MODELO]
**Decisão:** o pedido só nasce do comando `RequestAnalysis`, e nenhum consumidor de eventos o chama. No A2, um teste confere que entregar todos os eventos não cria nenhum pedido.

### AI7. Os últimos 20 [ABERTO, aprovado no plano]
**Decisão:** o Repository guarda os 20 pedidos mais recentes. Quando um pedido novo é gravado, o mais antigo sai na mesma transação. Dois pedidos gravados ao mesmo tempo continuam deixando 20.

### AI8. Identidade e versão [MODELO]
**Decisão:** cada pedido tem um id novo, que o app gera (UUID v4), e carrega uma versão. Colar a resposta grava com concorrência otimista.

## 41. Os pedidos à IA no banco e no app (passo 12, PR A2)

Liga o AnalysisRequest (§40) ao Wealth, ao RetirementPlan e ao Goals, como o Context Map prevê (conformista), e o guarda no banco. Plano aprovado em 2026-12-22.

### AI9. A legenda local [ABERTO, aprovado no plano; extensão do modelo]
**Decisão:** o pedido guarda também uma legenda, que diz a que nome corresponde cada rótulo ("Caixinha 1 = Viagem"). Sem ela, o usuário não saberia de qual caixinha a resposta do Claude fala. A legenda é um campo a mais, que o modelo não tem:
- **Separada do texto:** ela fica fora do `aggregatedData` e nunca entra no texto copiado. Um teste confere que nenhum nome da legenda aparece no texto.
- **Quem monta:** o domínio junta os rótulos que ele mesmo gera com os nomes que o app passa, na mesma ordem dos números. Isso corrige o AI1: os nomes chegam ao domínio, mas só para a legenda.
- **Quantidade:** a lista de nomes é vazia (sem legenda) ou do mesmo tamanho da lista de caixinhas ou de contas. Senão, o pedido é recusado. O pedido sobre ações não tem legenda.
- **Formato:** cada nome tem até 200 caracteres, sem caractere de controle, e o restore confere tudo de novo.

### AI10. Quais caixinhas e contas, e em que ordem [ABERTO, aprovado no plano]
**Decisão:**
- **Quais:** entram todas as caixinhas que não foram encerradas (inclusive as concluídas) e todas as contas fixas que não foram removidas.
- **Ordem:** a mesma das abas. As caixinhas vão por nome e depois por id. As contas vão por dia de vencimento, depois descrição e depois id. Assim "Caixinha 1" é a primeira da aba Caixinhas.
- **Posições:** vêm do Wealth (valor e ticker). Uma posição sem ticker vai sem ticker.

### AI11. Os serviços do app [ABERTO, AI6]
**Decisão:**
- `request_analysis(id, tipo)` entrega antes os eventos pendentes e lê Wealth, RetirementPlan, caixinhas e contas fixas (ler outros Aggregates para decidir é permitido). Depois cria o pedido, e só o AnalysisRequest é gravado.
- **O mês de referência** é o mês de hoje em São Paulo.
- **Clique duplo:** se o id já existe, o serviço devolve o pedido gravado, sem erro e sem duplicar.
- `record_analysis_answer(id, resposta)` relê e refaz num conflito de versão, com um número limitado de tentativas.
- `analysis_requests()` só lê, sem entregar nada, e devolve do mais recente para o mais antigo.
- **A data** aparece como dia e hora em São Paulo ("22/12/2026 15:40").
- **Erros novos:** nada para analisar (`NothingToAnalyze`), resposta inválida (`InvalidAnalysisAnswer`) e pedido que não existe mais (`UnknownAnalysisRequest`, também quando ele saiu dos últimos 20). Um texto recusado pela conferência do AI1 também dá "nada para analisar", porque nenhuma entrada tipada consegue causar isso.
- **Só por clique:** nenhum consumidor do despachante cria pedidos. Um teste entrega todos os eventos de uma sincronização e confere que o histórico continua vazio.

### AI12. Formato 11 do banco [ABERTO, P3]
**Decisão:** a tabela `analysis_requests` tem id, versão, `requested_at` (instante em nanossegundos, para ordenar) e o estado em JSON, como as outras.
- **Os últimos 20:** ao gravar um pedido novo, a mesma transação apaga os que passam dos 20 mais recentes.
- **Eventos:** vão para a outbox com a origem `analysis`. Sem consumidor, saem depois de 30 dias (P5).
- **A resposta:** o AnalysisAnswered leva a resposta, que fica no banco cifrado, só neste computador.

## 42. A aba IA (passo 12, PR A3)

A tela dos pedidos à IA (§40, §41), como o IA1 descreve: o app monta, o usuário confere, copia e cola no claude.ai. O plano do passo 12 foi aprovado em 2026-12-22, com a cópia pela área de transferência e o texto também selecionável.

### AU1. A aba [ABERTO, IA1]
**Decisão:** uma aba "IA", depois de Aposentadoria, com três botões: "Analisar planos de longo prazo", "Sugerir orçamento das caixinhas" e "Pesquisar minhas ações".
- **Aviso no topo:** o app não chama a IA. O texto leva só números arredondados e rótulos, e os nomes ficam neste computador.
- **Escrita:** cada clique gera um id novo e roda numa thread de trabalho, porque o pedido entrega antes os eventos pendentes. Os botões ficam desligados enquanto a escrita roda.

**Mudado pelo CC1 e pelo CC5 (seção 64):** a aba abre na conversa com o Claude, e este caminho fica recolhido.

### AU2. Conferir e copiar [ABERTO, aprovado no plano]
**Decisão:** o texto aparece inteiro numa caixa só de leitura, que dá para selecionar.
- **Copiar:** o botão "Copiar" seleciona a caixa e pede à janela a cópia. O código da janela lê a caixa pelo id e não recebe o texto, então o texto nunca vira código.
- **Resultado:** se a cópia der certo, a tela diz "Copiado. Cole no claude.ai." Se falhar, diz para selecionar o texto e usar Ctrl+C.
- **Legenda:** aparece abaixo da caixa ("Caixinha 1 = Viagem"), com o aviso de que ela não vai no texto copiado.

### AU3. A resposta [ABERTO, AI5]
**Decisão:** abaixo do pedido fica um campo "Resposta do Claude" e o botão "Guardar resposta". O campo vem preenchido com a resposta guardada, se houver, e aceita no máximo 100.000 caracteres, como o domínio. Depois de guardar, a resposta fica no histórico.

### AU4. O histórico [ABERTO, AI7]
**Decisão:** a lista dos últimos 20 pedidos, do mais recente para o mais antigo, em linhas como "22/12/2026 15:40 · Pesquisa sobre ações · com resposta". O botão "Abrir" de cada linha mostra o pedido com o texto, a legenda e a resposta.
- **Quando é lido:** ao abrir a aba e depois de cada pedido ou resposta. A leitura não entrega eventos, mas roda numa thread de trabalho, como as outras.
- **Ao abrir a aba:** nenhum pedido aparece aberto até o usuário pedir ou abrir um.

## 43. Sai o provedor ClaudeApi do Credentials (proposta do IA1, aprovada em 2026-12-22)

O IA1 deixou o provedor `ClaudeApi` no código, sem uso, e combinou que tirá-lo seria proposto à parte, porque cruza a fronteira do contexto Credentials. O usuário aprovou a proposta em 2026-12-22.

### CR1. O que sai [MODELO, IA1]
**Decisão:** sai o segredo da API do Claude do contexto Credentials: o provedor `ClaudeApi` e a construção do segredo da chave. O Credentials passa a guardar só a credencial do Open Finance.
- **No app:** sai `configure_claude_api`.
- **Na tela:** sai a seção "Chave antiga do Claude" da aba Credenciais.
- **Fluxo da IA:** a IA continua funcionando como o IA1 descreve, sem chave nenhuma.

### CR2. O que já estava guardado [ABERTO]
**Decisão:** o formato 12 do banco apaga a linha de credencial do provedor `claude-api` e o evento `CredentialConfigured` dela que ainda está na outbox. Nada lê essas linhas: a credencial é buscada pelo provedor e ninguém consome os eventos de `credentials`. A limpeza só tira um dado que perdeu o sentido.
- **A grafia muda:** a coluna `provider` guarda `claude-api`, mas o JSON do evento guarda `"ClaudeApi"`. A migração filtra cada tabela pela grafia dela.
- **No cofre:** em toda abertura, junto com a limpeza dos segredos que sobraram (C5), o app apaga a entrada `credential/claude-api` do cofre do sistema, sem consultar o banco. Apagar uma entrada que não existe não é erro.
- **Se algo falhar:** a falha em uma das limpezas não pula a outra e não impede o app de abrir, como no C5. A próxima abertura tenta de novo.

### CR3. O modelo ainda fala da API do Claude [DESCRIÇÃO e MODELO]
**Decisão:** o código conhece só o Open Finance. O kit, que ainda dizia que uma credencial pode ser do Open Finance ou da API do Claude, foi atualizado na §44.

## 44. O kit atualizado com o modelo implementado (pedido do usuário em 2026-12-22)

O usuário pediu para atualizar o kit. Até aqui, o `model.json` e o markdown derivado dele ainda eram os da modelagem de 2026-11-24. Nenhuma mudança aprovada depois disso tinha entrado no kit.

### KT1. Como foi atualizado [ABERTO]
**Decisão:** o `model.json` continua sendo a fonte. O markdown e os `.mmd` são regenerados dele por `tools/gen_kit.py`, e os `.svg` pelo `mmdc` local.
- **Conferência do gerador:** antes de qualquer mudança, o gerador reproduziu os 49 arquivos do kit byte a byte.
- **Formato do `model.json`:** continua o mesmo. Um comando que não levanta evento (`RemoveCredential`, `RegisterExpectedIncome`, `RemoveExpectedIncome`, `AdjustWallet`) vai na descrição do Aggregate, porque o formato não tem lista de comandos.
- **Reexportar do DIA:** apagaria esta atualização, a não ser que o modelo também seja atualizado lá.
- **Mudado pelo OR1 (seção 75):** o kit fica em `docs/kit`.

### KT2. O que entrou [MODELO, aprovado nas seções citadas]
**Decisão:** entram no kit as mudanças já aprovadas e implementadas:
- os eventos novos e seus consumidores (§9, §23, §27, §34);
- os comandos de edição e exclusão (G7);
- a fatura em aberto do cartão (D11, CB2);
- as receitas esperadas e a carteira no DailyLimit (D6, §20);
- a reclassificação de transferência interna (I3, D17);
- o saque em dinheiro (D16);
- o mês nos eventos do Goals (G16);
- o Aggregate SavingsGroup, que liga as caixinhas a uma aplicação do banco (§34);
- a legenda local dos pedidos à IA (AI9).

### KT3. A IA e as credenciais no kit [DESCRIÇÃO, IA1 e §43]
**Decisão:** a descrição do domínio, o modelo e o Context Map deixam de dizer que o app chama a API do Claude ou guarda a chave dela.
- **Context Map:** sai a relação Credentials → On-Demand AI.
- **Descrição do domínio:** a frase sobre as credenciais e a da IA sob demanda passam a dizer que o app monta o pedido e o usuário o leva ao Claude.
- **Por que a descrição também muda:** o AGENTS.md manda seguir a descrição quando ela contradiz o modelo. Deixá-la como estava pediria de volta a chamada à API que o usuário recusou no IA1.

### KT4. O que o kit não muda [ABERTO]
**Decisão:** `modeling-decisions.md` guarda as respostas do usuário na modelagem e não foi reescrito. Nenhuma delas fala da API do Claude.

## 45. Receita reconhecida pelo nome de quem pagou (proposta aprovada em 2026-12-22)

Uma TED de salário não foi reconhecida pela palavra-chave. Os diagnósticos `transfer_diagnosis` (**TD1**: de onde vem o nome de quem mandou uma TED ou um DOC) e `inflows_around` (**TD2**: o formato das entradas perto de um dia), rodados com os dados reais, mostraram o motivo:
- o banco manda a TED como `paymentMethod: OTHER` e `operationType: OUTROS`;
- o nome da empresa vem em `paymentData.payer.name`, e não aparece na descrição.

Até aqui o app comparava a palavra-chave só com a descrição. A proposta cruza Ingestion e Daily Limit, e o usuário a aprovou em 2026-12-22.

### CP1. O nome da contraparte no Ingestion [ABERTO, aprovado]
**Decisão:** a transação importada guarda `counterparty_name`. Numa entrada, é o nome de quem pagou (`paymentData.payer.name`); numa saída, o de quem recebeu (`paymentData.receiver.name`). O lado é escolhido pelo sinal, como no `counterparty_is_self` (PL4).
- **Conferência:** o nome passa pela mesma regra dos textos de fora, com até 200 caracteres e sem caracteres de controle. Um nome inválido ou vazio vira "sem nome", e a transação é importada mesmo assim.
- **Fora do hash:** o hash continua sendo data, valor e descrição (I4). Uma transação já importada não vira duplicata quando o nome passa a vir.
- **Privacidade:** o nome é dado pessoal. O tipo `CounterpartyName` não mostra o nome no `Debug`, e ele fica no banco cifrado.
- **Fora do texto para a IA:** o `AnalysisData` não tem campo para transações nem para receitas (só caixinhas, contas fixas, patrimônio e aposentadoria). O nome não tem por onde chegar ao texto, e a barreira é a dos tipos. Um teste confere o texto pronto, com o nome importado, uma caixinha e uma conta fixa.

### CP2. O nome nas transações já importadas [ABERTO, aprovado]
**Decisão:** a sincronização completa o nome de uma transação já gravada que ainda não o tem. Assim uma TED importada antes desta mudança passa a ser reconhecida sem cadastro novo.
- **Como acha a transação:** pelo id da fonte, e só se o hash também for o mesmo. Duas transações diferentes podem ter o mesmo hash, e o nome não pode ir para a errada.
- **Quando grava:** só quando o nome passa de vazio para preenchido. Um nome que muda depois não é trocado.
- **O evento novo:** `CounterpartyIdentified` leva a versão mais nova da transação (data, valor, descrição, categoria, nome e as marcas de transferência interna e de saque), como o `TransactionReclassified` (D17).
- **Ordem:** os nomes são gravados depois das reclassificações da mesma sincronização. Assim o evento sai com a marca interna final.

### CP3. A palavra-chave casa com a descrição ou com o nome [ABERTO, aprovado]
**Decisão:** no Daily Limit, a palavra-chave da receita esperada (G4) casa se aparecer na descrição **ou** no nome da contraparte, comparados separadamente. Isso vale:
- no reconhecimento do depósito importado;
- na procura dos depósitos já importados, ao cadastrar (IR2);
- na busca do salário pelo nome da empresa (SL1).

A comparação continua sem diferenciar maiúsculas e minúsculas e diferenciando acentos, como antes.

### CP4. A reação do Daily Limit ao CounterpartyIdentified [ABERTO, aprovado]
**Decisão:** o Daily Limit reage ao evento tentando reconhecer uma receita esperada pendente, com as mesmas regras de um depósito importado: moeda do mês, entrada, não interna e não saque. A reação não lança gasto nem mexe na carteira, porque a importação já fez isso.
- **Repetição:** o mesmo evento duas vezes marca a receita uma vez só (IR3).
- **Outros consumidores:** a SpendingCategory, o Goals e o Wealth ignoram o evento.

### CP5. Formato gravado [ABERTO]
**Decisão:** o nome é opcional na linha da transação e nos eventos, e só é gravado quando existe, como o `applied` (CX6). As linhas e os eventos antigos continuam iguais, e o formato do banco não sobe.

### CP6. O que fica para depois [ABERTO, aprovado]
**Decisão:** o Goals não usa o nome nesta mudança. Reconhecer uma conta fixa paga por TED pelo nome de quem recebeu, como um aluguel, fica para uma proposta à parte.

## 46. Nomes longos nas caixinhas do banco (pedido do usuário em 2026-12-22)

Um investimento com nome de mais de 100 caracteres aparecia no Patrimônio, mas não na lista "Do banco": o id do grupo era o próprio nome e precisava caber no id do movimento (`grupo:<id>:<número>`, até 128). Uma aplicação ligada a uma caixinha pode cair nesse caso. Plano aprovado em 2026-12-22 (PR 1 de 2; o PR 2 é o "Desligar do banco").

### LN1. O id de um nome longo [ABERTO, aprovado no plano]
**Decisão:** o nome normalizado com até 100 caracteres continua sendo o id, como no CX7. Os grupos que já existem não mudam e o formato do banco não sobe.
- **Nome mais longo:** o id é o começo do nome, com 83 caracteres, mais `~` e os 16 primeiros dígitos hexadecimais (maiúsculos) do SHA-256 do nome normalizado inteiro, num total de 100. Dois nomes com o mesmo começo ficam em grupos diferentes.
- **Qual aplicação é do grupo:** a que tem o mesmo id pelo nome, e não mais a que tem o nome igual ao id.
- **Colisão:** 64 bits de SHA-256 entre os poucos nomes de uma conexão; o risco é desprezível. Um nome curto que fosse exatamente "começo~hex" de outro também seria uma colisão, e não é um nome que um banco use.

### LN2. O nome na tela [ABERTO]
**Decisão:** a lista "Do banco" e o resumo do grupo mostram o nome normalizado inteiro, não o id. O resumo acha o nome numa aplicação de hoje com o mesmo id; sem nenhuma, mostra o id.

## 47. Desligar do banco (pedido do usuário em 2026-12-22)

Uma caixinha ligada ao investimento errado ficava presa: não havia como desfazer a ligação, e o nome sumia da lista. Plano aprovado em 2026-12-22 (PR 2 de 2, depois do §46).

### UG1. O grupo desligado [ABERTO, aprovado no plano]
**Decisão:** o comando novo `RemoveSavingsGroup` desliga o grupo. Ele fica gravado, marcado como desligado, como a conta fixa removida (`removed`); não é apagado.
- **O que some:** as aplicações, as partes, o "fora", os movimentos sem caixinha e os já atribuídos. O total passa a ser zero.
- **O que fica:** o número do próximo movimento e a versão das partes. Assim, se o mesmo nome for ligado de novo, um movimento novo nunca repete o id `grupo:<id>:<número>` de um aporte já contado numa caixinha.
- **Evento novo:** `SavingsGroupRemoved`, com as caixinhas que tinham parte. Ele vai para a outbox do Goals.
- **Desligar de novo** não faz nada nem levanta evento.
- **Depois de desligado:** o grupo ignora as aplicações do banco e as devoluções; atribuir e dividir são recusados (`GroupRemoved`). Ele sai da seção "Do banco" e das perguntas do Início, e o nome volta para a lista.

### UG2. As caixinhas soltas [ABERTO, aprovado no plano]
**Decisão:** o Goals reage ao próprio `SavingsGroupRemoved` no consumidor `GoalsCatchUp`, como às outras reações do grupo (CX10). Cada caixinha do evento que ainda segue aquele grupo é solta (`unlink_group`):
- volta a ser manual, com o valor guardado que tem na hora;
- os aportes e resgates do mês já contados ficam, e o aporte do mês não muda (G10);
- o rendimento volta a ser informado à mão e o reconhecimento pelo extrato volta a valer (o contrário do CX8).
- **Repetição:** soltar de novo, ou soltar uma caixinha que segue outro grupo, não muda nada. A caixinha encerrada é ignorada.
- **Só as do evento:** a reação não procura outras caixinhas pelo id do grupo. Assim, uma caixinha ligada depois ao mesmo nome não é solta por um evento atrasado.

### UG3. Ligar de novo o mesmo nome [ABERTO]
**Decisão:** criar o grupo de um nome desligado reaproveita a linha gravada: o grupo volta com as aplicações de hoje e a divisão informada, como uma criação (CX7), e levanta `SavingsGroupCreated` e `SavingsGroupShared`. A gravação usa a versão lida, então duas ligações simultâneas deixam só uma gravar, como duas criações. Um grupo que não está desligado continua recusando uma criação com o mesmo nome.

### UG4. Formato gravado [ABERTO]
**Decisão:** a marca `removed` é opcional na linha do grupo e só é gravada quando é verdadeira, como o `applied` (CX6). As linhas antigas continuam iguais, e o formato do banco não sobe.

### UG5. A tela [ABERTO]
**Decisão:** o resumo de cada grupo, na seção "Do banco", ganha o botão "Desligar do banco". Ele pede confirmação ("As caixinhas voltam a ser manuais, com o valor de hoje"), porque os movimentos sem caixinha do grupo se perdem.

## 48. Mover dinheiro entre o "fora" e uma caixinha (pedido do usuário em 2026-12-22)

Uma aplicação do banco pode ser de duas caixinhas. Ligada a uma só, o resto ficava "fora das caixinhas", e não havia como passá-lo à outra sem desligar e ligar de novo (§47). Plano aprovado em 2026-12-22.

### MV1. O comando [ABERTO, aprovado no plano]
**Decisão:** o comando novo `MoveGroupShare` do `SavingsGroup` move um valor entre o "fora" e uma caixinha, nos dois sentidos.
- **Total:** não muda; só muda quanto é de quem. A soma continua igual ao total do banco (CX7).
- **Valor:** maior que zero, em reais, e no máximo o que a origem tem (o "fora" ou a parte da caixinha). Acima disso: `ShareTooSmall`.
- **De caixinha para caixinha, ou do fora para o fora:** recusado (`InvalidMove`). De caixinha para caixinha são dois passos.
- **Grupo desligado:** recusado (`GroupRemoved`).
- **Evento novo:** `GroupShareMoved`, com a origem, o destino, o valor e a parte nova da caixinha com a versão das partes (`AssignedShare`), como a atribuição de um movimento (CX7). Ele não publica um `SavingsGroupShared`.

### MV2. A caixinha que recebe ou entrega [ABERTO, aprovado no plano]
**Decisão:** a caixinha reage ao `GroupShareMoved` no `GoalsCatchUp` (`apply_group_move`):
- **Não é aporte nem rendimento:** o dinheiro já estava aplicado. A parte nova vira o valor guardado como numa edição, e o aporte do mês é recalculado sobre ele, como na ligação ao banco (CX8). Por isso o evento não segue o caminho do `SavingsGroupShared`, em que a diferença conta como rendimento (G14).
- **Caixinha sem grupo:** passa a seguir este, com a parte como valor guardado.
- **Versão já vista:** não muda nada; o mesmo evento duas vezes não conta em dobro.
- **Recusa** (encerrada, de outro grupo ou sumida): a parte dela sai do grupo e vai para o "fora", como nas devoluções (CX10).

### MV3. A conferência no app [ABERTO]
**Decisão:** antes de mover, o app só confere que a caixinha existe (`UnknownSavingsBox`) e que o grupo existe e não está desligado (`UnknownSavingsGroup`). A caixinha encerrada ou de outro grupo recusa na reação, e a parte volta ao "fora" (MV2), como na atribuição (CX10). Depois de entregar os eventos, o app confere a caixinha no grupo:
- **para a caixinha:** se ela não ficou com a parte, avisa com o erro novo `ShareMoveRefused`;
- **recusa do grupo** (valor acima da origem, zero ou negativo): também `ShareMoveRefused`, e nada muda.

Num conflito de versão, relê e refaz, com um número limitado de tentativas.

### MV4. A tela [ABERTO]
**Decisão:** o resumo de cada grupo, na seção "Do banco", ganha o formulário "Mover": a caixinha (as do grupo e as abertas sem grupo), o valor e os botões "Do fora para a caixinha" e "Da caixinha para o fora". O valor passa pela mesma conferência dos outros valores da tela.

### MV5. Formato gravado [ABERTO]
**Decisão:** só um evento novo na outbox do Goals. O formato das linhas não muda e o esquema não sobe. O formato do evento fica congelado em teste.

## 49. Patrimônio e caixinhas na mesma aba (pedido do usuário em 2026-12-22)

O dinheiro das caixinhas do banco é o mesmo das posições do patrimônio, mas aparecia em duas abas sem ligação. O usuário pediu as duas na mesma tela, com o resto da distribuição do patrimônio. Plano aprovado em 2026-12-22.

### WD1. A aba [ABERTO, aprovado no plano]
**Decisão:** a aba "Caixinhas" vira "Patrimônio e caixinhas", na mesma posição do menu, e a aba "Patrimônio" sai.
- **Em cima:** o total do patrimônio, a nota PL6 e a distribuição (WD2).
- **Embaixo:** tudo o que a aba Caixinhas já tinha, sem mudança.
- **A Aposentadoria** continua numa aba separada.

### WD2. A distribuição [ABERTO, aprovado no plano]
**Decisão:** um serviço de leitura no `app`, `wealth_distribution()`, junta o Wealth (as posições) e os `SavingsGroup` (as partes). Ele não muda nenhum Aggregate: é composição no `app`, que já liga os contextos. Não é uma mudança em um Bounded Context.
- **Cada grupo do banco ligado** vira uma parte com o nome, o total, as caixinhas com o valor de cada uma e o "fora". Os valores são os do grupo. O serviço entrega os eventos antes de ler, então eles batem com as posições.
- **As posições fora de qualquer grupo ligado** vão para "outros investimentos". As de mesmo nome (sem diferenciar maiúsculas e espaços nas pontas) e mesmo ticker ficam juntas numa linha.
- **Um grupo desligado** não conta: as posições dele voltam para "outros".
- **A relação entre posição e grupo** é a mesma dos grupos: `SavingsGroup::id_for(asset_name)`.

### WD3. Ordem e porcentagem [ABERTO]
**Decisão:**
- **Ordem:** as partes vão do maior valor para o menor, com empate pelo nome, como as posições (WL7). Dentro de um grupo, as caixinhas ficam na ordem do grupo.
- **Porcentagem:** cada parte, caixinha e "fora" mostra a sua porcentagem do total do patrimônio, com uma casa, arredondada ao mais próximo. Com o total zero, a porcentagem é zero.
- **Partes de valor zero:** não aparecem. Um grupo com total zero (as aplicações sumiram do banco) fica de fora; uma posição zerada o Wealth já tira.

### WD4. Caixinhas manuais [ABERTO]
**Decisão:** as caixinhas abertas sem banco não entram no total, porque o banco não as informa (PL6). A distribuição traz a soma do que está guardado nelas, e a tela mostra essa soma numa linha à parte, "Caixinhas manuais (fora do patrimônio do banco)", só quando ela é maior que zero.

### WD5. Movimentos esperando a caixinha [ABERTO]
**Decisão:** quando uma aplicação do grupo some ou chega, o total do grupo muda antes de o usuário dizer, no Início, de qual caixinha foi o movimento (CX10). Até lá, as caixinhas e o "fora" podem não somar o total. A parte do grupo traz quantos movimentos esperam, e a tela avisa: "N movimento(s) do banco espera(m) a caixinha, no Início: as partes podem não somar o total." O valor da parte continua o total do grupo, que bate com as posições.

## 50. A classe do investimento (pedido do usuário em 2026-12-23, PR 1 de 3)

O usuário pediu a renda fixa separada das ações na aba Patrimônio e caixinhas. O banco informa o tipo de cada investimento, mas o app não o guardava. Plano aprovado em 2026-12-23, com a mudança nos contextos Ingestion e Wealth and Retirement e no evento `InvestmentPositionUpdated`. A tela muda nos PRs 2 (visão geral) e 3 (cadastro das caixinhas).

### AC1. `AssetClass`, termo novo [ABERTO, aprovado no plano]
**Decisão:** a posição guarda a sua classe: `FixedIncome` (renda fixa), `Stock` (ações), `RealEstateFund` (fundos imobiliários) ou `Other` (outros). Ingestion e Wealth têm cada um o seu `AssetClass`; o `app` traduz de um para o outro.

### AC2. De onde vem a classe [ABERTO, aprovado no plano]
**Decisão:** do `type` e do `subtype` da Pluggy, no conector:
- `FIXED_INCOME`, com qualquer subtipo: renda fixa;
- `EQUITY / STOCK`: ação;
- `EQUITY / REAL_ESTATE_FUND`: fundo imobiliário;
- qualquer outro tipo, ou `EQUITY` com outro subtipo ou sem ele: outros;
- sem `type`, ou com um `type` que não é texto: sem classe. A posição entra do mesmo jeito.

A classe nunca é deduzida do nome ou do ticker, porque isso pode errar.

### AC3. Sem classe não é "outros" [ABERTO, aprovado no plano]
**Decisão:** uma posição gravada antes desta mudança fica sem classe até a próxima sincronização, e a tela vai dizer isso. Se a fonte deixar de mandar a classe, fica a última conhecida, como o valor aplicado (CX6).

### AC4. O evento [ABERTO, aprovado no plano]
**Decisão:** o `InvestmentPositionUpdated` leva a classe, e sai também quando só ela muda. Assim, a primeira sincronização classifica as posições que já existem, mesmo com o valor parado.
- **Wealth:** guarda a classe na `ConsolidatedPosition`. O total não muda, mas a posição sim, então sai um `WealthConsolidated` (WL4).
- **SavingsGroup:** ignora a classe. Com o mesmo saldo e o mesmo valor aplicado, o grupo não muda e nenhum movimento aparece (CX7).

### AC5. Formato gravado [ABERTO]
**Decisão:** a classe é opcional nas linhas de Ingestion e de Wealth e no evento, e só é gravada quando existe. As linhas e os eventos antigos continuam legíveis, e o esquema do banco não sobe, como no CX6.

## 51. O patrimônio por tipo de investimento (pedido do usuário em 2026-12-23, PR 2 de 3)

A distribuição (§49) era uma lista corrida, com renda fixa e ações misturadas. Com a classe guardada (§50), ela passa a ter um subtotal por tipo. O estilo visual novo do app é uma etapa futura, a pedido do usuário: aqui a tela segue o estilo atual. Muda só o `app` (leitura) e a tela; nenhum Aggregate muda.

### WT1. As classes da distribuição [ABERTO, aprovado no plano]
**Decisão:** `wealth_distribution()` devolve as partes dentro de classes, cada uma com o total e a porcentagem do patrimônio.
- **Ordem fixa:** renda fixa, ações, fundos imobiliários, outros e, por último, "Ainda sem classificação". Assim, cada tipo fica sempre no mesmo lugar e com a mesma cor.
- **Classe sem investimento:** não aparece.
- **Dentro da classe:** a ordem das partes continua a do WD3.
- **Soma:** as classes somam o total do patrimônio, sem contar nada duas vezes.

### WT2. A classe de um grupo do banco [ABERTO, aprovado no plano]
**Decisão:** o grupo entra inteiro numa classe só, a das posições dele, porque as caixinhas dividem o total do grupo, e não cada posição. As caixinhas ligadas a CDBs ficam, então, dentro de renda fixa.
- **Posições sem classe:** são ignoradas se outra posição do grupo tiver classe. Se nenhuma tiver, o grupo fica sem classificação.
- **Classes diferentes no mesmo grupo:** o grupo vai para outros, em vez de o app escolher uma. É um caso improvável, porque o grupo reúne investimentos de mesmo nome.

### WT3. Investimentos de mesmo nome [ABERTO]
**Decisão:** a regra do WD2, que junta numa linha as posições de mesmo nome e ticker, passa a exigir também a mesma classe.

### WT4. A tela [ABERTO, aprovado no plano]
**Decisão:** depois do total vem uma barra única, dividida pelos tipos, e uma linha por tipo com a cor, o nome, o valor e a porcentagem. Clicar na linha abre os investimentos do tipo; o primeiro tipo já vem aberto.
- **Acessibilidade:** a cor nunca é a única pista, porque cada linha traz nome e valores em texto. "Ainda sem classificação" é cinza.
- **Sem classificação:** uma nota explica que o banco ainda não informou o tipo e que uma nova sincronização pode classificar.

## 52. O cadastro das caixinhas (pedido do usuário em 2026-12-23, PR 3 de 3)

O cadastro era confuso: criar uma caixinha do banco pedia dois formulários em lugares diferentes, "Editar" abria longe da caixinha e a mesma caixinha aparecia em três lugares. Plano aprovado em 2026-12-23. O estilo visual novo continua para uma etapa futura. Nenhum Aggregate, evento ou formato gravado muda: o `app` só combina os comandos que já existem.

### NB1. "Onde está o dinheiro?" [ABERTO, aprovado no plano]
**Decisão:** o formulário pede nome, meta e prazo, e depois onde está o dinheiro:
- **No banco:** o investimento e quanto dele é da caixinha hoje;
- **Guardado por fora:** quanto já tem (opcional), como antes.

O dia do aporte e a palavra-chave ficam em "Mais opções". A palavra-chave não aparece para a caixinha ligada ao banco, porque nela não vale (CX8); se já havia uma, ela é mantida na edição.

### NB2. Os investimentos oferecidos [ABERTO]
**Decisão:** `bank_places()` lista onde a caixinha pode ficar: primeiro os investimentos já ligados que têm dinheiro "fora das caixinhas", com esse valor; depois os que ainda não estão ligados, com o total deles. Os livres são lidos antes dos grupos, para um grupo criado entre as duas leituras não sumir das duas listas.

### NB3. Ligar uma caixinha [ABERTO]
**Decisão:** `link_savings_box()` liga uma caixinha manual a um investimento, com um valor maior que zero e no máximo o disponível:
- **investimento ainda sem grupo:** cria o grupo só com ela (`CreateSavingsGroup`), e o resto fica "fora";
- **investimento já ligado:** move o valor do "fora" para ela (`MoveGroupShare`).

Se outra chamada criar o grupo no meio do caminho, relê e tenta de novo, com um número limitado de tentativas. Uma caixinha que já segue um investimento é recusada. O valor guardado passa a ser o informado (CX8, MV2).

### NB4. Criar já ligada são duas gravações [ABERTO, aprovado no plano]
**Decisão:** `create_bank_savings_box()` confere o investimento e o valor, cria a caixinha com o valor informado e depois a liga.
- **Conferência recusada:** nada é criado.
- **A ligação falha depois da criação:** a caixinha fica manual, com o valor informado, e a tela avisa. Ela pode ser ligada depois, pelo botão "Ligar ao banco" dela, sem criar outra.
- **O mesmo envio duas vezes:** o segundo é recusado (`DuplicateId`), como nos outros cadastros.

### NB5. A tela [ABERTO, aprovado no plano]
**Decisão:**
- **Uma caixinha, um bloco:** o guardado, a meta, o progresso, o aporte do mês, onde está o dinheiro e as ações dela: editar, mover dinheiro ou ligar ao banco, informar rendimento e encerrar. Cada ação abre ali mesmo, uma de cada vez, com a mensagem ao lado.
- **"Nova caixinha"** é um botão no começo da lista.
- **"Investimentos ligados":** uma seção recolhida mostra cada investimento, o que está fora das caixinhas e o "Desligar do banco".
- **Sai o formulário "Do banco"**, que dividia um investimento entre várias caixinhas de uma vez: agora cada caixinha é ligada pelo seu bloco. O serviço `create_savings_group` continua.
- **Dia padrão do aporte:** continua no fim da aba, recolhido.
- **Progresso:** a porcentagem da meta é arredondada para baixo e vai de 0 a 100, para não dizer 100% antes da hora.

## 53. O estilo visual novo (pedido do usuário em 2026-12-23)

O usuário pediu para aplicar no app o desenho dos esboços, com as funcionalidades marcadas neles como proposta: ver meses anteriores, o mês a mês, a lista de gastos de uma categoria e a curva ano a ano da aposentadoria. O pedido vale como aprovação do plano. Nenhum Aggregate muda de estado, e nenhum evento ou formato gravado muda: as funcionalidades novas são só leituras.

Substitui o que estas decisões diziam da tela: UI7 e UI8 (abas separadas), DV1 e DV4 (só o mês atual), WT4 (o primeiro tipo já aberto), NB1 e NB5 ("Mais opções" e as seções recolhidas) e AV14 (o avatar ao lado do valor). As regras delas continuam.

### VS1. Os gastos de uma categoria [ABERTO]
**Decisão:** a lista sai dos gastos que estão no total da categoria agora (`CountedExpense`, D17), e não de uma busca no Ingestion pelo nome da categoria. Assim a lista sempre soma o total do mês: gasto em dinheiro entra, e transferência interna fica fora, mesmo reclassificada depois.
- **A descrição e o dia:** o `app` lê no Ingestion, pelo id de cada gasto. Ler outro contexto para mostrar é permitido; nada é gravado.
- **Gasto que o Ingestion não tem:** continua na lista, com "Sem descrição" e sem o dia, para a soma não mudar.
- **Ordem:** do dia mais novo para o mais antigo, depois do maior valor para o menor.

### VS2. Os meses [ABERTO]
**Decisão:** o mês atual e os 3 anteriores, os mesmos da média do D12. A comparação com a média continua só do mês atual, com a ordem e as regras do DV2 ao DV6.

**Mudado pelo PI2 (seção 55):** entram também os 2 meses seguintes.

### VS3. A curva da aposentadoria [ABERTO, RP4, RP12]
**Decisão:** os saldos ano a ano são recalculados das respostas e do patrimônio usado, pelo mesmo laço da projeção. Não são gravados. O primeiro ponto é o patrimônio usado, e o último é o valor projetado.

### VS4. O mapa de categorias [ABERTO]
**Decisão:** a área de cada bloco é proporcional ao gasto (treemap quadrado). A posição é calculada em Rust, em porcentagens, sem JavaScript.
- **Cor e ícone:** vêm de palavras do nome da categoria, em português ou em inglês, porque a Pluggy pode mandar os dois. Sem palavra conhecida, a cor sai do próprio nome, sempre a mesma, e o ícone é o genérico.
- **Bloco pequeno demais para o texto:** o nome, o valor e a porcentagem ficam na dica e no rótulo para leitores de tela.

### VS5. "Até o fim do mês" [ABERTO]
**Decisão:** o Início lista o que ainda mexe no limite: contas não pagas, receitas não recebidas e aportes não feitos, pelo dia. As atrasadas continuam na lista.
- **Aporte:** o que falta dele, e não o valor cheio, como na conta do limite. Só entram as caixinhas em andamento. Sem dia próprio, vale o dia padrão.
- **Dia que o mês não tem:** vale o último dia do mês.

**Depois do PD2 (seção 66):** uma receita atrasada continua na lista, mas não mexe mais no limite até cair. A tela diz isso (PD7, seção 71).

### VS6. O mês em dias [ABERTO]
**Decisão:** a faixa das contas fixas tem um quadro por dia do mês. Com mais de uma conta no dia, a cor é a da pior: atrasada, depois a pagar, depois paga.

### VS7. O Início [ABERTO]
**Decisão:** o avatar fica no centro, com a barra do gasto e o "Pode gastar hoje" embaixo. A barra enche de vermelho quando o gasto passa do limite. Os empates e os movimentos do banco ficam juntos em "Para você escolher".

### VS8. Configurações [ABERTO]
**Decisão:** as credenciais e as conexões ficam na mesma tela. Remover a credencial apaga as conexões, então a caixa das conexões é relida na hora, para não mostrar nem salvar de novo ids já apagados.

### VS9. A categoria do gasto em dinheiro [ABERTO]
**Decisão:** as categorias comuns viram botões, com um campo "Outra…". O que for digitado no campo vale sobre o botão. Escolher um botão limpa o campo. "Mercado" já vem marcado, como no esboço.

### VS10. O menu "Mais ações" [ABERTO]
**Decisão:** editar, remover e encerrar ficam no menu "…". Ele fecha com Escape, com um clique fora ou depois de uma ação. Remover e encerrar continuam pedindo um segundo clique, e o menu fica aberto entre os dois.

### VS11. A IA [ABERTO, AU1]
**Decisão:** os três botões continuam montando um pedido novo a cada clique, e o do pedido aberto fica marcado. Abrir a tela não monta nada, porque cada pedido novo tira o mais antigo do histórico.

### VS12. As cores e a fonte [ABERTO]
**Decisão:** só o tema claro, como nos esboços; o tema escuro sai. A fonte é a Inter, se estiver instalada, ou a do sistema: o app não baixa nada da rede. A janela abre com 1280 × 900.
- **"Ainda sem classificação"** não estava nos esboços e continua (WT4), em cinza escuro. A ordem fixa dos tipos (WT1) também continua.

**Mudado pelo ZM1 (seção 63):** o conteúdo ocupa a largura da janela, até 2200 px.

## 54. O extrato (pedido do usuário em 2026-12-23)

O usuário procurou no app uma compra do cartão que não aparecia nas categorias e não tinha onde ver o que o banco mandou. A compra ainda não tinha chegado ao Meu Pluggy, que lê o banco a cada 24 horas (PL2). Plano aprovado em 2026-12-23. Nenhum Aggregate, evento ou formato gravado muda.

### EX1. O que o extrato mostra [DECIDIDO PELO USUÁRIO]
**Decisão:** a aba Extrato lista tudo o que foi importado das contas e dos cartões, num mês por vez, do dia mais novo para o mais antigo. Entradas, pagamento de fatura, saques e transferências entre as contas também aparecem, com um rótulo que diz que não contam como gasto. Esconder isso repetiria o problema de procurar e não achar.
- **Só leitura:** o `app` lê as transações do Ingestion pela data. Nada é gravado.
- **Gasto em dinheiro:** fica fora, porque não passa pelo banco. Ele continua em Categorias.

**Mudado pelo TC3 (seção 57) e pelo NG1 (seção 61):** a categoria e a nota de um gasto podem ser mudadas no Extrato. O resto continua só leitura.

### EX2. Meses e filtro [ABERTO]
**Decisão:** o mês atual e os 3 anteriores, como em Categorias (VS2). O filtro tem as contas e os cartões com alguma transação nesses meses, para as opções não mudarem ao trocar de mês. O total é só dos gastos do que está filtrado.

### EX3. A data dos dados do banco [ABERTO]
**Decisão:** o app guarda quando o Meu Pluggy leu o banco pela última vez (`lastUpdatedAt` da conexão) e a mostra no extrato. O "Atualizado em" do Início é a hora em que o app leu o Meu Pluggy, e as duas podem ter um dia de diferença.
- **Mais de uma conexão:** vale a mais antiga. Se uma delas não informa a data, o app não mostra uma data nova.
- **Data ausente ou fora do formato:** não recusa a sincronização. A última data guardada continua.
- **Onde fica:** na tabela `settings`, sem mudar o formato do banco. Uma falha ao gravá-la não desfaz a sincronização, que já terminou.

## 55. Os próximos dois meses em Categorias (pedido do usuário em 2026-12-23)

O usuário pediu para ver também os dois meses seguintes em Categorias. Plano aprovado em 2026-12-23, com a mudança no `Card`.

### PI1. O cartão guarda as parcelas futuras [DECIDIDO PELO USUÁRIO, MODELO]
**Decisão:** o `Card` ganha `futureInstallments`, com data, valor, descrição e categoria de cada transação pendente do cartão com data depois de hoje. São as mesmas que o CB2 soma e tira da fatura; até aqui o app descartava o resto delas.
- **Trocadas inteiras a cada sincronização.** Uma parcela cancelada ou antecipada some sozinha.
- **Não viram `Transaction`:** uma transação importada nunca é apagada (PP2) e contaria no limite, nas categorias e no reconhecimento das contas fixas. A parcela é importada como transação quando chega a data dela (PP1).
- **Sem evento:** nenhum outro contexto reage a elas. `CardFetched` continua igual, e o limite do dia não muda.
- **Parcela inválida:** é descartada e conta como recusada, como uma transação. A fatura não muda, porque a soma é feita antes, no adaptador.
- **Banco:** o campo tem valor padrão, e as linhas antigas continuam legíveis. O formato do banco não muda, como no IR3.

**Mudado pelo BC8 e BC9 (seção 65):** com as datas do cartão, o que vence das parcelas vai para o Daily Limit no `CardBillsUpdated`, e o limite conta com ele. A média e o desvio por categoria continuam sem elas.

### PI2. O que os meses seguintes mostram [ABERTO, muda VS2]
**Decisão:** Categorias mostra os 3 meses anteriores, o atual e os 2 seguintes, e abre no atual. Os seguintes têm só as parcelas que o banco já informa, e a tela diz isso. Não é uma previsão: compras novas e contas fixas não entram.
- **Junção só na leitura:** o `app` lê as parcelas do Ingestion e as soma por categoria, sem diferenciar maiúsculas. O `SpendingCategory` não muda, então a média e o desvio (D12) também não.
- **Mês atual:** uma parcela com data ainda por vir neste mês não aparece. Ela entra quando a data chega, como hoje.
- **Estorno futuro:** uma entrada pendente não é gasto e fica fora.

## 56. Compra de renda variável não é gasto (pedido do usuário em 2026-12-23)

Uma "Compra de Renda Variável" aparecia em Shopping e contava como gasto. O Pluggy manda a categoria pronta, e a regra de aplicação do I3 só conhecia "APLICACAO", "RESGATE" e a categoria geral "Investments". Correção aprovada em 2026-12-23.

### RV1. A regra de aplicação do I3 cresce [DECIDIDO PELO USUÁRIO, muda I3]
**Decisão:** também é aplicação ou resgate, e portanto transferência interna:
- **Pela descrição:** "RENDA VARIAVEL" junto de "COMPRA" ou "VENDA". Sozinha não basta: uma taxa ou um imposto sobre renda variável é gasto.
- **Pela categoria:** as subcategorias de "Investments" na lista do Pluggy: Automatic investment, Fixed income, Mutual funds, Variable income, Margin e Pension.
- **Fica de fora [ABERTO]:** "Proceeds interests and dividends". Juro e dividendo são dinheiro novo, e não uma transferência.
- **A categoria não é corrigida:** o extrato continua mostrando a que o Pluggy mandou, com o rótulo "Não conta como gasto".

### RV2. As transações já importadas [DECIDIDO PELO USUÁRIO]
**Decisão:** quando a fonte manda de novo uma transação já gravada (mesmo id e mesmo hash), as regras do I3 são conferidas outra vez. Se agora ela é interna, o Ingestion a marca e levanta `TransactionReclassified`, e o limite e a categoria a tiram do gasto (D17).
- **Alcance:** a janela da busca, de 90 dias (SL2). Uma transação mais antiga fica como está.
- **Só marca, nunca desmarca.** E não marca saque, porque isso mudaria o valor da carteira de dias passados.
- **Correção à mão:** hoje nenhuma tela desmarca uma transferência interna. Se um dia houver, a escolha do usuário precisa ser guardada, para esta regra não a desfazer.

## 57. Trocar a categoria de um gasto (pedido do usuário em 2026-12-23)

O Pluggy manda a categoria pronta e às vezes erra. O usuário quer corrigi-la escolhendo entre as que já existem. Plano aprovado em 2026-12-23, com a opção de trocar só o gasto escolhido.

### TC1. O comando e o evento no Ingestion [DECIDIDO PELO USUÁRIO, MODELO]
**Decisão:** `Transaction` e `CashExpense` ganham o comando `ChangeCategory`, que levanta `CategoryChanged`, com a data, o valor gasto (positivo), a categoria antiga e a nova.
- **Só gasto:** uma entrada, um saque ou uma transferência interna não conta em nenhuma categoria, e a troca é recusada.
- **Mesma categoria**, sem diferenciar maiúsculas: nada muda, e nenhum evento sai.
- **As sincronizações não desfazem a troca:** a categoria não entra no hash (I4), e uma transação já gravada não é regravada pela fonte.
- **Só o gasto escolhido:** a próxima compra na mesma loja continua vindo com a categoria do Pluggy. Uma regra por loja foi oferecida e fica para outro pedido.

**Mudado pelo RN1 (seção 58) e pelo NG2 (seção 61):** a troca cria a regra do nome, a não ser em "Só esta compra".

### TC2. A reação do Daily Limit [DECIDIDO PELO USUÁRIO, cruza contextos]
**Decisão:** o consumidor SpendingCategory altera um Aggregate por gravação: primeiro tira o gasto da categoria antiga, depois o põe na nova, no mês dele. Se a segunda gravação falhar, o evento é entregue de novo. Tirar o que já saiu e pôr o que já entrou não muda nada.
- **Média e desvio (D12):** são recalculados com os totais novos. Um gasto deste mês pode gerar o alerta na categoria nova. Um alerta já emitido na antiga não é desfeito, como no D17.
- **DailyLimit:** não reage, porque o valor gasto é o mesmo.

### TC3. A tela [ABERTO]
**Decisão:** "Trocar categoria" aparece em cada gasto, em Categorias e no Extrato, e abre uma lista ali mesmo, com um botão para salvar.
- **As opções** são as categorias que já tiveram algum gasto no app, inclusive as que ficaram sem nenhum depois de uma troca. Assim dá para voltar atrás. O `app` recusa um nome que não esteja entre elas.
- **Parcelas futuras (PI1):** não têm a opção, porque a lista é trocada a cada sincronização.

**Mudado pelo NC1 (seção 60):** a lista ganha "Nova categoria…". Um nome novo é aceito.

## 58. Regras de categoria por nome (pedido do usuário em 2026-12-24)

Trocar a categoria de um gasto de cada vez dá trabalho. O usuário pediu que a troca valha para as outras compras com o mesmo nome, com uma tela para criar, mudar e apagar. Plano aprovado em 2026-12-24. Substitui o "só o gasto escolhido" do TC1.

### RN1. O Aggregate CategoryRule [DECIDIDO PELO USUÁRIO]
**Decisão:** o Ingestion ganha `CategoryRule`: "compras com este nome vão para esta categoria". Só pode haver uma regra por nome.
- **Mesmo nome (`CategoryRuleId`):** a descrição sem diferenciar maiúsculas, acentos e espaços repetidos, sem o número da parcela no fim ("LOJA 02/03", "LOJA PARC 2/3") e sem a forma de pagamento que o banco põe antes de "|" ("Compra no débito|LOJA"). "24/7" não é parcela. O nome precisa ser igual inteiro, não um trecho.
- **Sem regra:** descrição com as palavras PIX, TED ou DOC, ou começo TRANSF, porque muitos gastos diferentes têm a mesma descrição. Também um nome vazio ou com mais de 128 caracteres. Nesses casos a troca vale só para o gasto escolhido.
- **Sem eventos:** ninguém reage a uma regra. O que muda são os gastos, e cada um levanta `CategoryChanged`.

**Mudado pelo NG2 (seção 61):** com "Só esta compra", a troca não cria regra.

### RN2. Onde a regra vale [DECIDIDO PELO USUÁRIO]
- **Compras novas:** a regra entra antes do `TransactionImported`, para a categoria do Pluggy não receber o gasto nem gerar um alerta. Entra **depois** da marca de transferência interna (I3), que usa a categoria do Pluggy, e só num gasto.
- **Compras já importadas:** ao salvar a regra e no fim de cada sincronização, `apply_category_rules` troca a categoria dos gastos com o mesmo nome, uma transação por gravação. Repetir não muda nada, e o que uma falha deixou para trás é completado na próxima vez.
- **Parcelas futuras (PI1):** a regra vale na leitura, sem mudar o que o cartão guarda.
- **Apagar** a regra não mexe nos gastos já categorizados.

### RN3. Gasto em dinheiro [ABERTO]
**Decisão:** trocar a categoria de um gasto em dinheiro muda só ele, e as regras não o alcançam. A categoria dele já foi escolhida à mão no registro.

### RN4. A tela [ABERTO]
**Decisão:** "Regras" fica no fim da aba Categorias: a lista com nome e categoria, trocar, apagar (com confirmação) e uma regra nova. A categoria é sempre uma das que já existem (TC3). "Trocar categoria" diz antes de salvar se vale para todas as compras com o nome ou só para aquele gasto.

**Mudado pelo NC1 (seção 60):** a categoria também pode ser nova.

### RN5. Formato 13 do banco [ABERTO]
**Decisão:** a tabela `category_rules`, com a identidade como chave. Uma versão antiga do app não abre mais o banco (P3).

## 59. Caixinha concluída não desconta aporte (pedido do usuário em 2026-12-25)

O aporte do mês é calculado sobre o valor guardado no começo do mês (G10). Quando o rendimento do próprio mês completava a meta, a caixinha aparecia como concluída, mas o aporte continuava saindo do limite. O mesmo acontecia ao baixar a meta para o valor guardado.

### CO1. O aporte vai a zero quando a caixinha conclui [DECIDIDO PELO USUÁRIO]
**Decisão:** se o valor guardado chega à meta e os aportes do mês ainda não somam o aporte mensal, o aporte do mês passa a ser zero. Vale o G1 (guardado ≥ meta → aporte 0) também no meio do mês. Fora desse caso, o G10 continua igual.
- **Quando:** num aporte, num rendimento, numa parte nova do grupo do banco, numa edição e ao ligar ou mover dinheiro.
- **O aviso:** quando a mudança vem de um aporte ou de um rendimento, a caixinha levanta `MonthlyContributionRecalculated` com o valor zero. O Daily Limit já reage a ele. O Avatar não muda.
- **Caixinhas já gravadas:** acertam-se na primeira mudança do valor guardado, na próxima edição ou na virada do mês. O formato do banco não muda.

### CO2. Os casos de borda [ABERTO]
**Decisão:**
- **Aporte já cumprido:** não muda. A tela continua mostrando "R$ 100 de R$ 100", e o limite já não descontava nada.
- **Se o guardado cair de novo no mesmo mês** (perda ou resgate): o aporte continua zero até a virada do mês ou uma edição, como no G2.

## 60. Categorias novas (pedido do usuário em 2026-12-25)

A lista só oferecia as categorias que já tiveram algum gasto, e faltavam "Eletrônicos" e "Transporte". Plano aprovado em 2026-12-25. Substitui no TC3 e no RN4 a parte que recusava um nome fora da lista.

### NC1. Criar uma categoria [DECIDIDO PELO USUÁRIO]
**Decisão:** "Trocar categoria" e "Regras" ganham "Nova categoria…", com um campo para o nome. Não há Aggregate nem comando novo: a categoria nasce quando o Daily Limit conta o primeiro gasto nela, como já acontecia com as do Pluggy e com o "Outra…" do gasto em dinheiro.
- **Nome que já existe**, sem diferenciar maiúsculas nem espaços repetidos: vale a categoria que existe, escrita como ela é.
- **Vazia:** uma categoria sem gasto e sem regra não aparece na lista.

### NC2. Os casos de borda [ABERTO]
**Decisão:**
- **Tamanho:** um nome novo tem de 1 a 40 caracteres, para caber nas telas. Uma categoria que já existe com nome maior continua valendo.
- **Categoria só de uma regra:** aparece na lista mesmo antes do primeiro gasto. Assim, outra regra pode usar a mesma categoria.
- **Acentos:** "Eletronicos" e "Eletrônicos" são duas categorias, como o Daily Limit já as trata.

## 61. Nota no gasto e troca de uma compra só (pedido do usuário em 2026-12-25)

Uma compra na Amazon pode ser um livro ou um fone, e o extrato só diz "Amazon". Plano aprovado em 2026-12-25. Abre uma exceção no RN1, em que toda troca manual cria a regra do nome: ela continua sendo o padrão.

### NG1. A nota [DECIDIDO PELO USUÁRIO]
**Decisão:** `Transaction` e `CashExpense` ganham uma nota opcional e o comando `AnnotateExpense`. A tela mostra "Amazon · fone", no Extrato e em Categorias, com adicionar, editar e apagar.
- **Só daquele gasto:** cada parcela de uma compra tem a sua.
- **O que vem do banco não muda:** a nota fica fora da descrição e do hash (I4), e a sincronização não a apaga.
- **Sem evento:** nenhum contexto reage a uma nota.
- **IA:** a nota nunca entra no texto, que só leva números e rótulos.

### NG2. "Só esta compra" [DECIDIDO PELO USUÁRIO]
**Decisão:** ao trocar a categoria, o usuário escolhe entre "Todas as compras deste nome" (o padrão, RN1) e "Só esta compra". A segunda não cria nem muda regra e marca a transação como tendo categoria própria. Nenhuma regra muda uma transação marcada, nem uma criada depois.
- **Voltar atrás:** trocar a mesma compra com "Todas as compras deste nome" tira a marca.
- **Trocar outra compra do mesmo nome**, ou mexer nas Regras, não alcança a marcada.

### NG3. Os casos de borda [ABERTO]
**Decisão:**
- **Tamanho:** até 100 caracteres, sem quebra de linha. Uma nota vazia apaga a que havia.
- **Só em gasto:** uma entrada, um saque ou uma transferência interna não recebe nota. A de um gasto que depois vira transferência interna continua guardada, sem aparecer.
- **Pix e dinheiro:** não têm a escolha, porque a troca já vale só para eles (RN1, RN3).
- **A mesma categoria com "Só esta compra":** marca a transação, sem evento. Serve para proteger uma compra antes de trocar as outras.

### NG4. Formato 14 do banco [ABERTO]
**Decisão:** a nota e a marca entram no `state` das linhas, só quando existem. As linhas antigas não mudam, e a migração não tem SQL. O número sobe para uma versão antiga do app recusar o banco (P3), em vez de falhar ao ler uma linha com nota.

## 62. O calendário (pedido do usuário em 2026-12-26)

O usuário pediu um calendário com o gasto e o limite de cada dia. O app só guardava o limite de hoje e dos dias seguintes: na virada do dia, o de ontem se perdia. Plano aprovado em 2026-12-28.

### CL1. O DailyLimit guarda o limite do dia que fecha [DECIDIDO PELO USUÁRIO, MODELO]
**Decisão:** o DailyLimit ganha `closedDays`, com a data e o último limite calculado de cada dia do mês que já passou. Na virada do dia, ele guarda o limite do dia que fecha antes de calcular o novo. Depois disso, o valor não muda.
- **Só o limite, não o gasto:** o banco manda compras com atraso, e o gasto de um dia passado ainda pode mudar.
- **Último dia do mês:** o DailyLimit do mês seguinte não altera o anterior. O limite do último dia usado é o que ficou como "hoje" no DailyLimit daquele mês.
- **Dias anteriores a esta mudança:** ficam sem limite, menos o último dia usado de cada mês, que já estava gravado. O app não os estima, porque não sabe o que estava pendente em cada dia.
- **Sem evento:** nenhum contexto reage a um dia fechado.

### CL2. O gasto do dia [DECIDIDO PELO USUÁRIO]
**Decisão:** é a soma dos gastos que o SpendingCategory conta (conta, cartão e dinheiro), na data da compra, menos os pagamentos de conta fixa e os aportes reconhecidos. O limite já os desconta à parte (D4), e o dia do aluguel pareceria estourado.
- **Diferença para Categorias:** lá eles contam, então a soma do calendário pode ser menor.
- **Reconhecidos depois:** um pagamento reconhecido no mês seguinte fica marcado no DailyLimit daquele mês. O calendário junta as marcas do mês mostrado até o atual.
- **Pagamentos de meses anteriores ao cadastro:** o cadastro procura só o pagamento do mês atual (SG10). Os dos meses de antes não são reconhecidos e aparecem como gasto do dia. A tela avisa.
- **Compra que chega atrasada:** entra no dia em que aconteceu. O dia pode aparecer acima do limite sem que o app tenha avisado na hora.

### CL3. O que a tela mostra [DECIDIDO PELO USUÁRIO]
**Decisão:** a aba Calendário mostra o mês atual e os 3 anteriores, com semanas a partir de domingo.
- **Hoje:** os mesmos valores do Início. **Próximos dias:** o limite previsto, marcado como previsão.
- **Dia em que o app não foi aberto:** "—" no limite, porque nenhum foi calculado.
- **Limite negativo:** R$ 0,00 e o tamanho do déficit (D8). O dia passou do limite quando o gasto é maior que o limite, ou que zero se ele for negativo (AV11).

### CL4. Formato 15 do banco [ABERTO]
**Decisão:** `closedDays` entra no `state` do DailyLimit, só quando existe. As linhas antigas não mudam, e a migração não tem SQL. O número sobe para uma versão antiga do app recusar o banco, como no NG4.

### CL5. O mês que vem no calendário [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** o calendário ganha o mês seguinte, e só ele, com o limite previsto de cada dia. Ao lado, uma caixa mostra a conta: sobra deste mês, receita esperada, fatura do cartão, contas fixas e aportes.
- **A conta é a do limite** (BC9), feita como se hoje fosse o dia 1 do mês que vem. Por isso o valor não salta na virada se tudo sair como previsto.
- **Até lá,** ela supõe que o usuário gasta o limite de cada dia que falta, recebe as receitas, paga as contas e as faturas deste mês e faz os aportes. Um limite negativo conta como gasto zero.
- **Compras futuras no cartão** não entram: só o que já foi comprado e as parcelas conhecidas.
- **Nos dias** aparecem as receitas, as contas fixas e as faturas, na data de cada uma. Os aportes não têm data própria e ficam só na caixa.
- **Só leitura:** a previsão não é gravada nem levanta evento.

**Mudado pelo PD1 e PD6 (seção 66):** a previsão segue os prazos de cada receita, e a caixa mostra um limite por período.

### CL6. O resumo do mês no calendário [DECIDIDO PELO USUÁRIO em 2026-12-28, detalhes ABERTO]
**Decisão:** o mês atual e os que passaram ganham, no lugar da caixa da previsão, um resumo do que aconteceu: o gasto médio por dia, o que entrou, o que saiu e quanto sobrou ou faltou. No mês atual, também quanto ainda dá para gastar.
- **Entrou:** as entradas nas contas, sem as transferências internas. Os resgates e os estornos no cartão, que o Ingestion marca como internos (I3), ficam de fora.
- **Gastos do dia a dia:** a soma dos dias do calendário (CL2).
- **Contas fixas, parcelas e aportes:** os gastos do SpendingCategory que o DailyLimit deixou fora do dia (D4, BC10), mais os aportes que as caixinhas guardam no mês. O aporte vem do Goals porque o de uma caixinha do banco não tem transação própria (CX8) e o de uma aplicação é transferência interna. Um aporte que é também gasto de uma categoria conta uma vez.
- **Sem a fatura do cartão:** cada compra já conta no dia dela.
- **Sem a sobra do mês anterior:** o app não guarda o saldo do começo de cada mês. O resultado é o que entrou menos o que saiu, e não o saldo.
- **Até hoje:** no mês atual, o que tem data futura não entra no resumo.
- **Mês importado pela metade:** se a transação mais antiga do app é do meio do mês, a média conta os dias a partir dela, e a tela avisa.
- **Ainda dá para gastar:** o que resta do limite de hoje mais o limite previsto dos outros dias do mês. Um dia negativo conta como zero.
- **Só leitura:** calculado ao abrir a tela, sem gravar nem levantar evento.

**Mudado pelo MD1 a MD4 (seção 68):** a conta e o cartão ficam separados, o "Sobrou" sai, o saldo do começo do mês passa a aparecer, e "ainda dá para gastar" são dois valores, um no débito e um no crédito.

## 63. Tela mais larga e zoom (pedido do usuário em 2026-12-28)

O conteúdo parava em 1240 px, e numa tela de 1920 px sobravam margens grandes dos dois lados.

### ZM1. A largura [DECIDIDO PELO USUÁRIO, muda §53]
**Decisão:** o conteúdo e a barra do topo ocupam a janela toda, com uma margem de 72 px de cada lado, até 2200 px. Acima disso as linhas ficariam compridas demais para ler.
- **A margem [DECIDIDO PELO USUÁRIO]:** era de 24 px, e o usuário pediu o triplo.
- **Janelas menores [ABERTO]:** até 960 px a margem continua em 24 px, e até 620 px em 16 px. Entre 1241 e 1340 px, só a barra do topo fica com 24 px, para os nomes das telas caberem.

### ZM2. O zoom [DECIDIDO PELO USUÁRIO]
**Decisão:** Ctrl + aumenta, Ctrl − diminui e Ctrl 0 volta a 100%, em passos de 50% a 200%.
- **Fica guardado [ABERTO]:** o último zoom volta quando o app abre. Ele fica no armazenamento da própria janela, e não no banco, porque é só uma preferência de tela.
- **JavaScript:** a janela não tem esse atalho no Linux. Um script fixo ouve só essas teclas; os passos são decididos em Rust.

## 64. A conversa com o Claude (pedido do usuário em 2026-12-28)

O usuário pediu que a aba IA converse com o Claude Code instalado no computador, com a conta logada e sem chave de API. A proposta foi aprovada em 2026-12-28, com o limite do dia e os totais por categoria no resumo. Muda o IA1 ("o app não chama a IA") e a regra de o app só falar com o Open Finance.

### CC1. O app chama o Claude Code [DECIDIDO PELO USUÁRIO, muda IA1]
**Decisão:** cada pergunta roda o programa `claude` do computador, com a conta que já está logada nele. O app não lê, não pede e não guarda o login.
- **Só por ação do usuário:** nada é enviado ao abrir a aba nem por evento. Uma sugestão clicada só preenche o campo; o usuário envia.
- **O caminho de antes continua:** montar o pedido, copiar e colar no claude.ai (§40–§42) fica como reserva, recolhido na mesma aba.
- **Modelo [ABERTO]:** o Sonnet, que gasta menos da cota do plano que o Opus.

### CC2. O Aggregate Conversation [MODELO]
**Decisão:** o On-Demand AI ganha o Aggregate `Conversation`, com o resumo, a legenda e as perguntas respondidas. O `AnalysisRequest` não muda.
- **Resumo fixo:** o resumo e a legenda são montados ao começar a conversa e não mudam nela, para "Caixinha 1" ser sempre a mesma. Dados novos pedem uma conversa nova.
- **Só o que foi respondido é gravado:** uma pergunta parada ou que falhou não entra na conversa, e o texto dela volta ao campo.
- **Evento:** `QuestionAnswered`, sem o texto da conversa e sem consumidor.
- **Limites [ABERTO]:** 2.000 caracteres por pergunta, 20 perguntas por conversa e as 20 conversas mais recentes. Vão junto com a pergunta só as respostas anteriores mais novas que cabem em 60.000 caracteres, para não gastar a cota à toa.

### CC3. O que sai do computador [DECIDIDO PELO USUÁRIO, estende AI1–AI4]
**Decisão:** o resumo leva o limite e o gasto de hoje, os totais por categoria no mês atual e nos 3 anteriores com a média, as caixinhas, as contas fixas, o patrimônio, as ações em porcentagem e a aposentadoria. Tudo arredondado para reais inteiros e sem nenhuma compra.
- **Ligação nova no Context Map:** o On-Demand AI passa a ler o Daily Limit, como conformista.
- **Categorias:** só saem os nomes da lista pública do Pluggy e os que o app oferece. Qualquer outra vai como "Categoria 1", porque o usuário pode ter escrito algo pessoal.
- **A pergunta:** os nomes de caixinhas, contas fixas e categorias próprias viram rótulos, sem diferenciar maiúsculas nem acentos. Nomes com menos de 3 letras ficam como estão. Uma pergunta com CPF, CNPJ, UUID ou 9 dígitos seguidos é recusada. Outros nomes de pessoas não são reconhecidos, e a tela avisa.
- **A resposta:** não passa por essa conferência, porque vem do Claude e pode citar o CNPJ de uma empresa.
- **Conferir:** um botão mostra o texto inteiro que a pergunta vai enviar, montado pela mesma função do envio.

**Mudado pelo CC7 (seção 71):** a pergunta também é recusada com CPF, CNPJ ou cartão escrito com espaços, telefone ou e-mail.

### CC4. O Claude isolado [ABERTO, segurança]
**Decisão:** o programa roda sem ferramentas, a não ser a pesquisa na web, sem servidores MCP, sem as configurações do usuário e sem gravar a sessão em disco. Roda numa pasta vazia, só com as variáveis de ambiente de que precisa.
- **O texto vai pela entrada padrão**, nunca pelos argumentos, que outros programas podem ver.
- **O `@` é trocado por `＠`** em tudo o que é enviado. Um teste mostrou que o Claude Code abre o arquivo citado em `@/caminho` mesmo sem nenhuma ferramenta ligada, e uma página da web poderia plantar isso numa resposta.
- **Conferência na partida:** se o Claude Code disser que tem outra ferramenta, um servidor MCP ou uma chave de API, o app o encerra e recusa a resposta.
- **Limite de tempo:** 3 minutos por pergunta. "Parar" encerra o programa.
- **Fechar o app no meio de uma resposta:** o programa termina sozinho, em segundo plano, e a resposta se perde.
- **Pesquisa na web:** o que o Claude pesquisa também sai do computador. Ele recebe a instrução de não pôr valores do usuário na busca.

### CC5. A tela [DECIDIDO PELO USUÁRIO]
**Decisão:** a aba IA vira a conversa, com sugestões de perguntas, a resposta aparecendo enquanto é escrita, "Parar", "Nova conversa" e as conversas anteriores. Os rótulos voltam a ser nomes só na tela.
- **Texto, não HTML:** a resposta aparece como texto. Links não são clicáveis e nenhuma imagem é carregada.
- **Trocar de aba** não interrompe a resposta.
- **Sem o Claude Code** ou sem login, a aba avisa e abre o caminho de copiar e colar.

### CC6. Formato 16 do banco [ABERTO]
**Decisão:** a tabela `conversations` tem id, versão, `started_at` e o estado em JSON, como a `analysis_requests`.

## 65. O ciclo da fatura do cartão (pedido do usuário em 2026-12-28)

Hoje a fatura inteira sai do limite no dia da compra, mas o salário que vai pagá-la só entra no mês dele. O usuário aprovou em 2026-12-28:
- contar com o próximo salário para pagar a fatura;
- um teto da fatura, que ele pode baixar mas não aumentar;
- a previsão do mês seguinte no calendário;
- uma aba Cartão, com o fechamento e o vencimento;
- a mudança no que o Ingestion envia ao Daily Limit.

Veio em partes: a medição (BC2 a BC4), as datas e a aba (BC5 a BC7), o limite (BC8 a BC11), o teto (BC15 a BC17) e o calendário (CL5).

### BC1. `BillingCycle`, termo novo [DECIDIDO PELO USUÁRIO + ABERTO]
**Decisão:** o Ingestion ganha o Value Object `BillingCycle`, com o dia do fechamento e o do vencimento. Ele diz em que fatura cai uma compra.
- **No dia do fechamento:** a compra já é da fatura seguinte (mudado pelo BC3).
- **Vencimento menor que o fechamento:** é do mês seguinte.
- **Dia que o mês não tem:** vale o último.
- **Fim de semana e feriado [ABERTO]:** as datas não mudam, porque o ajuste raramente troca o mês em que a fatura pesa.
- **Fechamento e vencimento iguais:** são recusados.

### BC2. Medir antes de separar a fatura [ABERTO]
**Decisão:** um teste manual, como o do CB1, compara a regra com os dados reais. Mostra só contagens e proporções:
- compras lançadas cuja fatura no banco (`billId`) vence no mês previsto, antes ou depois: à vista, parceladas e as do dia do fechamento;
- faturas que vencem no dia informado;
- pendentes antes do último fechamento, da fatura aberta e das próximas;
- quanto da fatura em aberto (CB2) as compras depois do último fechamento explicam, com e sem as entradas. Perto de 1, a separação está certa.

**Segurança:** a mesma do CB1. Não grava nada e não é usado pelo app.

### BC3. O dia do fechamento é da fatura seguinte [ABERTO, muda BC1]
**Resultado do BC2 (2026-12-28):**
- quase todas as compras lançadas fora do dia do fechamento estão na fatura prevista; as poucas exceções estão na seguinte;
- as compras do dia do fechamento estão na fatura seguinte;
- as faturas não vencem exatamente no dia informado, mas o mês bate;
- as compras depois do último fechamento valem mais que a fatura em aberto do CB2. Com as entradas, a conta fica negativa.

**Decisão:** a compra do dia do fechamento entra na fatura seguinte. A última compra de uma fatura é a da véspera.
**Vencimento:** só o mês dele muda o limite, então a diferença de dia não atrapalha a conta. O BC4 mostra em que dia as faturas vencem no banco.

### BC4. Conferir a fatura em aberto [RISCO]
As compras valem mais que a fatura em aberto. Pode ser um pagamento antecipado. Também pode ser que o CB2 desconte parcelas que o `balance` não inclui; nesse caso, a fatura fica menor do que é e o limite de hoje, maior.
**Decisão:** antes de mudar o limite, o diagnóstico confere se última fatura + compras − entradas dá a fatura em aberto. Mostra também o dia de vencimento de cada fatura, quantas pendentes futuras são parcelas e quantas entradas têm o valor exato de uma fatura.
**Resultado (2026-12-28):** a conta fecha com o CB2, que está certo. Um pagamento antecipado explica por que as compras podem valer mais que a fatura em aberto. As pendentes futuras são todas parcelas, com data a partir do próximo fechamento. No banco, a fatura pode vencer alguns dias depois do dia informado.

### BC5. As faturas separadas [DECIDIDO PELO USUÁRIO + ABERTO]
**Decisão:** o `Card` guarda o `BillingCycle`, pelo comando `SetBillingCycle`. As faturas são calculadas na leitura e não são gravadas:
- **Aberta:** as compras do cartão desde o último fechamento. O que falta pagar é a fatura em aberto (CB2) menos a fechada.
- **Fechada:** o que passa dessas compras, até 5 dias depois do vencimento informado, porque o banco o empurra em fins de semana e feriados. Depois disso, o que sobrou aparece na aberta, como "de antes do último fechamento".
- **Próximas:** as parcelas futuras, pela data de cada uma.
- **Pago antes:** as compras menos o que falta pagar. Inclui estornos, que não dá para distinguir de um pagamento com segurança.
- **A soma da aberta com a fechada** é sempre a fatura em aberto do CB2.
- **Sem as datas:** nada é separado, e o limite segue como hoje.

**Risco:** um estorno recebido entre o fechamento e o pagamento diminui a fatura fechada, mesmo que seja de uma compra nova. A soma continua certa.
**Muda o plano:** o Daily Limit só passa a receber as faturas no PR do limite, que é quem as usa. Assim nenhum contexto guarda um dado sem uso.

### BC6. A aba Cartão [DECIDIDO PELO USUÁRIO]
**Decisão:** uma aba nova ao lado de Receitas, com as datas e as faturas de cada cartão. O teto e o resumo no Início vêm no PR do teto.

### BC7. Formato 17 do banco [ABERTO]
**Decisão:** as datas entram no `state` do cartão, só quando existem. As linhas antigas não mudam, e a migração não tem SQL, como no CL4.

### BC8. As faturas com vencimento chegam ao Daily Limit [MODELO, aprovado pelo usuário em 2026-12-28]
**Decisão:** o Ingestion ganha o evento `CardBillsUpdated`, com um `DatedBill` por vencimento: o que é devido, as parcelas futuras e qual fatura recebe as compras de hoje. Ele sai depois de cada sincronização e ao mudar as datas, só se algo mudou.
- **Um evento novo, e não o `CardFetched` maior:** as faturas dependem das transações do cartão e da data local, que a gravação do cartão não tem.
- **O `TransactionImported`** passa a levar o cartão da compra.
- **Se a publicação falhar,** o limite usa as faturas anteriores até a próxima sincronização.

### BC9. O menor dos dois prazos [DECIDIDO PELO USUÁRIO, muda D1, D6 e a resposta sobre "só o que ainda vai acontecer no mês"]
**Decisão:** com as datas de algum cartão, o limite de hoje é o menor entre:
- **Até o fim deste mês:** dinheiro + receitas a receber − faturas que vencem no mês − contas a pagar − aportes a fazer, pelos dias que faltam. Evita gastar o que ainda não caiu.
- **Até o fim do mês que vem:** a mesma conta com as receitas, as contas e os aportes dos dois meses, **tudo o que já é devido** no cartão e as parcelas que vencem até lá, pelos dias dos dois meses.

Casos de borda [ABERTO]:
- **O mês que vem** repete as receitas (SL3), as contas e os aportes de hoje, como na virada do mês (D9).
- **Fatura que só vence depois do mês que vem:** entra inteira no segundo prazo. Sem isso, uma compra não pesaria em nenhum.
- **Compra no cartão hoje:** abate o limite de hoje. Se ela só vence no mês que vem, não tira dinheiro do primeiro prazo nos dias seguintes.
  - **Não é raro:** depois do salário e do fechamento, o primeiro prazo costuma ser o menor. Nesse caso, uma compra no crédito não muda o limite do dia seguinte, e a mesma compra no débito o baixa. Uma compra grande no crédito também o baixa, quando o segundo prazo passa a valer.
  - O teto da fatura (PR 3) é o que mostra esse gasto na hora.
- **Os dias seguintes** também usam o menor dos dois prazos, com o excesso de hoje diluído em cada um.
- **Cartão sem datas:** continua devido por inteiro nos dois prazos. Sem nenhuma data, nada muda.
- **Se o salário atrasar,** o limite terá sido otimista. O usuário aceitou esse risco.
- **Uma parcela cadastrada também como conta fixa** é descontada duas vezes no segundo prazo. O erro fica do lado seguro.

**Mudado pelo PD1 e PD2 (seção 66):** há também um prazo até a véspera de cada receita, o segundo prazo vai até a véspera da primeira receita do mês seguinte, e um salário atrasado sai da conta.

### BC10. A parcela que já estava reservada [ABERTO]
**Decisão:** quando uma parcela futura já publicada chega como compra, com a mesma data, valor e descrição, ela não é gasto do dia. O limite já a descontava, e contá-la estouraria o dia. Ela continua em Categorias e, como as contas fixas, não aparece no gasto do Calendário.
**Se o banco mudar a descrição ou o valor,** ela conta como uma compra comum naquele dia, e a conta se acerta no dia seguinte.

### BC11. Formato 18 do banco e a tela [ABERTO]
**Decisão:** as faturas publicadas entram no `state` do cartão e do DailyLimit, só quando existem. Sem SQL, como no CL4.
"Como esse valor é calculado" mostra a conta do prazo que vale, com uma linha para as faturas, quanto daria o outro prazo e quanto das receitas do mês que vem já é do cartão.

### BC12. As parcelas na aba Cartão [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** cada fatura lista as suas parcelas, com data, nome e valor. A soma da lista de uma fatura futura é o total que ela já mostrava.
- **Na fatura aberta** entram também as já lançadas, reconhecidas pelo número no fim da descrição ("LOJA 02/10"). Sem o número, não dá para saber que é uma parcela, e ela fica só em "Compras desde o último fechamento".
- **Só leitura:** nada muda no limite, nos eventos nem no banco.
- **Nome como o banco manda,** como no Extrato.

**Mudado pelo CD1 (seção 72):** nas próximas faturas, a lista tem também as parcelas previstas pelo app, sem a data.

### BC13. O gráfico das parcelas até a última [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** a aba Cartão ganha uma linha do tempo por fatura: até 3 fechadas, a aberta e as próximas, até a da última parcela.
- **No topo,** uma coluna por fatura, dividida em parcelas e outras compras. Conta as compras, e não o que falta pagar, para um pagamento antecipado não esconder gasto.
- **Embaixo,** uma linha por compra parcelada, todas na mesma escala, primeiro a que acaba antes. Uma cor para cada uma ficaria ilegível com muitas parcelas.
- **A mesma compra:** mesmo nome, mesmo total de parcelas e valor com até R$ 1,00 de diferença. Um número repetido é outra compra.
- **Parcela que o banco ainda não informou:** é prevista pelo número da última informada ("4/10") e aparece tracejada. Só vale para uma compra que ainda tem parcela futura no banco, porque uma compra antecipada some da lista dele. A previsão fica no gráfico: não entra no limite nem na lista de cada fatura.
- **Fatura fechada incompleta:** só entra se há compras de antes dela.
- **Próximas faturas:** não mostram outras compras, porque ainda não existem. A tela avisa.

**Mudado pelo BC14:** ficam só as colunas, e a lista embaixo é a legenda.

### BC14. Um gráfico só [DECIDIDO PELO USUÁRIO, muda BC13]
**Decisão:** o usuário achou confuso ter as colunas e, embaixo, uma linha do tempo por compra. Fica uma coluna por fatura, com um pedaço para cada compra parcelada e outro para as outras compras. A lista embaixo é a legenda: cor, nome, valor por mês, até quando vai e quanto falta.
- **Seis cores,** para as compras com mais a pagar. As demais, e as que já acabaram, somam em "Outras parcelas".
- **Prevista:** sem o tracejado. Um aviso diz que as parcelas que o banco ainda não informou são previstas pelo número.

**Mudado pelo CD3 (seção 72):** o gráfico fica recolhido no fim da aba.

### BC15. O teto da fatura [DECIDIDO PELO USUÁRIO, MODELO]
**Decisão:** o Daily Limit ganha o Aggregate `BillCeiling`, um por cartão e fechamento. Ele diz até quanto comprar na fatura aberta. Só avisa: não muda o limite do dia nem recusa uma compra.
- **O valor automático:** o que já está na fatura, as parcelas que ainda entram nela e o que o limite do dia deixa gastar até a véspera do fechamento. Os dias do mês que vem usam a previsão do CL5. No primeiro uso, no meio da fatura, parte do que já foi comprado.
- **Fixo até fechar:** compras e mudanças no limite não o alteram.
- **O usuário pode baixá-lo,** e voltar até o automático, para um engano ao digitar ter conserto [ABERTO]. Nunca passar dele.
- **Compara compras, não o que falta pagar:** um pagamento antecipado não abre espaço.
- **O ritmo:** o espaço livre do teto dividido por igual entre os dias. Acima dele, ou do teto, a tela avisa. A parcela que chega só passa de "ainda entra" para "comprada", e não conta contra o ritmo.
- **Estornos** não abrem espaço, porque o cartão não os separa dos pagamentos. O erro fica do lado seguro.

**Mudado pelo OC4 (seção 67):** o teto automático também não passa do que cabe no orçamento do cartão.

### BC16. Quando o teto é aberto e onde aparece [ABERTO]
**Decisão:** o app abre e atualiza o teto ao ler `bill_ceilings`, no Início e na aba Cartão. Ele lê a fatura do Ingestion e o DailyLimit, e grava só o BillCeiling.
- **Sem evento novo entre os contextos:** a leitura se repete a cada tela e a cada sincronização, então uma falha se conserta na seguinte, e repetir não muda nada.
- **Início:** um resumo por cartão com datas. **Cartão:** o mesmo, com o formulário para baixar.
- **Mudar as datas** do cartão abre um teto para o fechamento novo.
- **Eventos:** `BillCeilingSet` e `BillCeilingExceeded`, sem consumidor. O Avatar não reage a eles.

### BC17. Formato 19 do banco [ABERTO]
**Decisão:** a tabela `bill_ceilings`, com uma linha por cartão e fechamento.

## 66. O limite pelo dia da receita (pedido do usuário em 2026-12-28)

O limite somava a receita do mês inteiro e a dividia por todos os dias, mesmo antes de ela cair. Plano aprovado em 2026-12-28.

### PD1. Uma receita só conta a partir do dia dela [DECIDIDO PELO USUÁRIO, muda D1, D6 e BC9]
**Decisão:** além dos prazos do BC9, o dinheiro também precisa durar até a véspera de cada receita esperada, neste mês e no que vem. O limite de um dia é o menor entre todos os prazos que ainda não acabaram.
- **Até a véspera:** o dinheiro de hoje e as receitas que caem até lá, menos as contas fixas e as faturas que vencem até lá.
- **Depois da receita** o limite sobe, se ela der para mais. Cada dia seguinte tem o seu limite, e não um só até o fim do mês.
- **O fim do mês** guarda dinheiro para os dias antes da primeira receita do mês seguinte. Por isso o limite pode cair, mesmo sem as datas do cartão.
- **O segundo prazo do BC9** deixa de acabar no fim do mês que vem e vai até a véspera da primeira receita do mês seguinte a ele. Sem isso, o limite cairia na virada do mês, quando esses dias entrassem na conta.
- **O arredondamento:** o excesso de um dia é diluído sobre o valor exato, e não sobre o limite já arredondado. A diferença é de 1 centavo.
- **Vale para o limite de hoje e para a previsão do CL5.** Se fossem regras diferentes, o limite saltaria na virada do mês.
- **Os aportes** só pesam nos prazos que passam do fim do mês: o Daily Limit não sabe o dia deles, e exigi-los antes do salário zeraria o limite.
- **Dia que o mês não tem:** vale o último.
- **Limite negativo antes da receita:** não vira gasto, e não é descontado outra vez depois dela.

### PD2. Receita atrasada [DECIDIDO PELO USUÁRIO]
**Decisão:** a receita conta no dia dela. Passado o dia sem o depósito, ela sai da conta e volta quando cair, ou quando o usuário a marcar como recebida. A receita cadastrada depois do dia dela, sem depósito, também não conta neste mês.
**Custo:** um salário que atrasa por causa do fim de semana baixa o limite até cair.

### PD3. O vencimento das contas fixas no Daily Limit [DECIDIDO PELO USUÁRIO, MODELO]
**Decisão:** a Fixed Bill do Daily Limit ganha `dueDay`, que `FixedBillRegistered` e `FixedBillUpdated` já levam. Os eventos não mudam.
- **Conta atrasada:** continua a pagar, e pesa em todos os prazos.
- **Sem o dia:** pesa desde já, o lado seguro.

### PD4. O saldo-base de cada prazo [ABERTO]
**Decisão:** como o do mês (BC9), o saldo-base até cada véspera é guardado quando o limite é recalculado, para uma compra de hoje não mudar o limite de hoje (D2). Uma linha antiga não o tem, e o prazo entra no próximo recálculo.

### PD5. Formato 20 do banco [ABERTO]
**Decisão:** a migração copia o vencimento de cada conta fixa do Goals para os DailyLimit gravados. Os eventos que o levavam já foram entregues e não voltam.

### PD6. O que a tela mostra [ABERTO]
- **Início:** "Como esse valor é calculado" diz quando a conta vai só até a véspera de uma receita, e de qual.
- **Calendário:** a caixa do mês que vem mostra um limite para cada período, em vez de um só.

## 67. Quanto gastar no cartão por mês (pedido do usuário em 2026-12-28)

O teto da fatura (BC15) só olha a fatura aberta e supõe que todo o limite do dia vai para o cartão. O usuário quer saber quanto comprar sem pesar no limite dos próximos meses. Plano aprovado em 2026-12-28.

### OC1. O orçamento do cartão [DECIDIDO PELO USUÁRIO, MODELO]
**Decisão:** o Daily Limit ganha o Value Object `CardBudget`: receitas − contas fixas − aportes − gasto médio fora do cartão. É o que cabe em cada fatura, com as parcelas dentro.
- **Os valores do mês que vem:** as receitas, as contas e os aportes que se repetem (D9). Um bônus não entra (SL3).
- **Um só para todos os cartões:** as faturas que vencem no mesmo mês dividem o orçamento. Um cartão sem datas fica de fora, e a tela avisa.
- **Sem nenhuma receita esperada** não há orçamento, e o teto continua como era.
- **Calculado na leitura:** não é gravado nem levanta evento.

### OC2. O gasto médio fora do cartão [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** os gastos na conta e em dinheiro dos 3 meses anteriores, por dia conhecido, vezes 30. Se a importação começou no meio desses meses, contam só os dias a partir dela.
- **Ficam de fora** as contas fixas e os aportes, que já são descontados à parte. O app usa o reconhecimento do Goals também nos meses anteriores ao cadastro, em que o pagamento não foi ligado à conta.
- **Sem histórico,** a média é zero, e a tela avisa que o orçamento está alto.

**Mudado pelo OF1 (seção 69):** os gastos marcados como "não se repete" saem da média.

### OC3. O que já está em cada fatura [ABERTO]
**Decisão:** na aberta, as compras e as parcelas que ainda entram, como no teto. Nas próximas, as parcelas, com as que o app prevê pelo número (BC13).
- **Uma conta fixa paga no cartão** sai da soma da fatura aberta, porque o orçamento já a desconta.
- **A fatura fechada** não entra: nada mais cabe nela.

### OC4. O teto automático [DECIDIDO PELO USUÁRIO, muda BC15]
**Decisão:** o espaço livre do teto passa a ser o menor entre o que o limite do dia deixa gastar e o que cabe no orçamento da fatura. Se nada cabe, o teto é o que já está nela. Uma fatura que já tem teto continua com o dela até fechar (BC15).
- **Com mais de um cartão com datas,** cada teto usa o espaço inteiro do mês, e os dois somados podem passar do orçamento. Dividir o espaço entre eles seria uma regra nova, a decidir pelo usuário.
- **Uma conta fixa paga no cartão depois que o teto abre** gasta o teto, mas não o que cabe no orçamento (OC3). O teto fica então mais baixo que o necessário.

### OC5. O simulador [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** a aba Cartão mostra o orçamento, o que cabe em cada fatura e um simulador de compra em até 48 vezes, sem juros. A primeira parcela cai na fatura aberta do cartão escolhido, com os centavos da divisão. Só mostra: nada é gravado.

**Mudado pelo CD1 a CD3 (seção 72):** o que cabe em cada fatura está na lista das próximas, e a conta e o simulador ficam recolhidos.

## 68. O resumo do mês separa a conta e o cartão (pedido do usuário em 2026-12-28)

O resumo (CL6) dizia que "Sobrou" bem mais do que havia na conta. Ele somava débito e crédito pela data da compra e deixava de fora a fatura paga e o dinheiro investido. Plano aprovado em 2026-12-28.

### MD1. O que passou pela conta [DECIDIDO PELO USUÁRIO, muda CL6]
**Decisão:** o "Sobrou" sai. A parte "Na conta" vai do saldo do começo do mês ao de hoje, ou ao do fim de um mês passado, com uma linha por tipo de movimento: o que entrou, débito e Pix, contas fixas e aportes, fatura paga, investido, resgatado, sacado e transferências entre contas.
- **O tipo** vem do Ingestion (`AccountMovement`), com as mesmas regras que marcam uma transferência interna (I3).
- **O saldo do começo** é calculado: o saldo atual das contas correntes menos o que passou por elas desde então. Se faltar uma transação importada, a diferença aparece nele.
- **Uma aplicação reconhecida como aporte** aparece em "investido", porque foi assim que o dinheiro saiu da conta.
- **Só contas correntes,** como no limite (D1). Uma transação com data futura fica de fora.
- **Uma linha sem valor** não aparece.

### MD2. O que foi para o cartão [DECIDIDO PELO USUÁRIO]
**Decisão:** a parte "No cartão" soma as compras do mês, com as parcelas lançadas, por fatura, com o vencimento de cada uma. Um cartão sem datas aparece sem vencimento.
- **Um estorno** não é descontado: o app não o separa do pagamento da fatura (I3).
- **O que saiu da carteira** aparece à parte.
- **Mudado pelo MD5 (seção 74):** cada linha diz também o período das compras.

### MD3. Quanto ainda dá para gastar [DECIDIDO PELO USUÁRIO, muda CL6]
**Decisão:** são dois valores, no débito e no crédito, em vez de um só.
- **No débito:** o dinheiro das contas correntes e da carteira, mais as receitas que ainda caem neste mês, menos as contas fixas, os aportes e as faturas que vencem nele.
- **No crédito:** o que resta do teto da fatura aberta de cada cartão (BC16).
- **Não se somam:** a fatura também sai da conta. A tela diz isso, e que o limite do dia conta com os dois.
- **O valor da conta** não é o que se pode gastar sem aperto: ele precisa durar até a próxima receita. A tela diz isso e aponta para o limite do dia.

### MD4. A média por dia [DECIDIDO PELO USUÁRIO, muda CL6]
**Decisão:** a média dos gastos do dia a dia aparece separada: no débito e no Pix, no cartão e em dinheiro.

## 69. Gastos que não se repetem (pedido do usuário em 2026-12-28)

O gasto médio fora do cartão (OC2) fica alto quando conta gastos grandes que não se repetem. Plano aprovado em 2026-12-28.

### OF1. A marca "não se repete" [DECIDIDO PELO USUÁRIO, muda OC2]
**Decisão:** o usuário marca os gastos que não vão se repetir (`Transaction.isOneOff`, comando `MarkOneOff`), e eles saem da média. O app não adivinha: um gasto normal poderia sair por engano.
- **Só a média muda.** O gasto continua no Extrato, nas Categorias, no Calendário e no limite do dia, porque o dinheiro saiu de verdade.
- **Os dias não mudam:** a média continua dividida por todos os dias conhecidos.
- **Sem evento:** nenhum outro contexto reage à marca, como na nota (NG1).
- **O teto da fatura aberta** não muda ao marcar, porque é fixo até ela fechar (BC15).
- **Só transações da conta [ABERTO]:** um gasto em dinheiro não pode ser marcado.

### OF2. A lista na aba Cartão [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** abaixo da média, a tela lista os 10 maiores gastos dela, com quanto cada um pesa por mês e um botão para marcar ou desmarcar. Os já marcados no período aparecem sempre.

### OF3. O banco [MODELO]
**Decisão:** formato 21, sem SQL. A marca só é gravada quando existe, e as linhas antigas ficam iguais, como na NG4. O número sobe para uma versão antiga do app não abrir um banco com a marca.

## 70. Revisão das decisões e do código (pedido do usuário em 2026-12-28)

O usuário pediu para passar as revisões de clean code e de segurança e conferir se o histórico deste arquivo é coerente. Nenhum comportamento muda.

### RD1. Ids repetidos [ABERTO]
**Decisão:** três grupos de ids nomeavam duas decisões diferentes. O grupo menos citado de cada par ganhou um id novo, aqui e nos comentários do código:

| Seção | Antes | Agora |
|---|---|---|
| 6 (chamada à API do Claude) | AI1 a AI4 | CA1 a CA4 |
| 51 (patrimônio por tipo) | OV1 a OV4 | WT1 a WT4 |
| 59 (caixinha concluída) | CC1 e CC2 | CO1 e CO2 |

AI1 a AI4 são agora só os da seção 40, OV1 a OV5 os da 27, e CC1 a CC6 os da 64. Os commits e PRs antigos ainda usam os ids de antes.

### RD2. Decisões mudadas por outras [ABERTO]
**Decisão:** a decisão antiga continua escrita como foi tomada e ganha uma nota "Mudado pelo X". Só os textos de situação que ficaram velhos foram reescritos, como "ainda não existe" no D17. Também foram corrigidas citações de ids errados: CX5 no CX2, e K4 no RN5 e no NG4.

### RD3. O UI25 voltou [ABERTO]
**Decisão:** o UI25 (seção 35) tinha sumido deste arquivo na resolução de um conflito, no merge do PR #45. O código dele sempre esteve no app. O texto voltou como era. Uma busca em todos os merges achou só mais uma: o UI18, o aviso de uma chave antiga do Claude. Ele não voltou, porque o IA1 já dizia o mesmo e o CR1 tirou esse aviso da tela.

### RD4. As funções longas [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** o arquivo do DailyLimit virou uma pasta de módulos, a entrega de eventos e a conta das parcelas foram divididas em etapas, a aba IA em componentes, e a gravação no SQLite recebe a linha num valor só.
- **`translate` e `error_message` continuam com um `match` só,** sem caso genérico: um evento ou erro novo não compila enquanto não for tratado. `error_message` ficou como estava, porque é só uma tabela de textos.

## 71. Receita atrasada e dados pessoais na pergunta (pedido do usuário em 2026-12-28)

As duas saíram da revisão da seção 70. O usuário aprovou as duas e adiou a divisão do teto entre cartões (seção 10).

### PD7. A receita atrasada na tela [DECIDIDO PELO USUÁRIO, muda VS5]
**Decisão:** em "Até o fim do mês", a receita que passou do dia sem cair aparece em vermelho, como "Receita atrasada, fora do limite até cair". A aba Receitas diz o mesmo.
- **Quem decide é o DailyLimit,** com a mesma regra que a tira da conta (PD2): no próprio dia ela ainda conta, e o dia 31 não atrasa num mês mais curto.
- **O total "A receber este mês"** continua a incluí-la, porque o dinheiro ainda é esperado.

### CC7. Dados pessoais na pergunta [DECIDIDO PELO USUÁRIO, detalhes ABERTO, estende CC3]
**Decisão:** uma pergunta à IA também é recusada se tiver CPF, CNPJ ou cartão com espaços, pontos ou hífens, telefone brasileiro ou e-mail.
- **Pelo formato, sem conferir dígitos verificadores:** um número digitado errado ainda é um dado pessoal.
- **O que continua passando:** valores, datas, anos e intervalos. Por isso um telefone fixo sem DDD, como "3234-5678", e um telefone só com espaços e sem 9 na frente passam: eles se confundem com dois valores.
- **Só a pergunta nova é conferida assim.** O que já está guardado segue a regra antiga, para nenhuma conversa deixar de abrir. Ao continuar uma conversa antiga, as perguntas dela vão junto como foram escritas.

## 72. A aba Cartão mais simples (pedido do usuário em 2026-12-28)

O usuário achou a aba confusa, com dados demais, e não entendeu o "passa" nas próximas faturas. As mesmas faturas apareciam em três lugares: no orçamento, no gráfico e na lista de parcelas. Proposta aprovada em 2026-12-28. Só a tela muda: nenhuma conta, evento ou formato do banco.

### CD1. Uma lista de faturas [DECIDIDO PELO USUÁRIO, muda BC12 e OC5]
**Decisão:** no topo fica a fatura aberta, com o que falta pagar e o teto. Abaixo, uma linha por próxima fatura, "R$ 490,00 de R$ 1.000,00", que abre as parcelas dela.
- **As parcelas somam o valor da linha.** Por isso entram também as que o app prevê pelo número (BC13), marcadas "Prevista".
- **Sem receitas cadastradas,** a linha mostra só o que a fatura já tem.

### CD2. Um aviso só quando nada cabe [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** se o valor por fatura é zero ou negativo, a lista não diz "passa" em cada linha. Um aviso em cima dela diz quanto falta por mês e o que mais pesa: as contas fixas, os aportes ou o gasto médio fora do cartão. Nesse caso, a conta detalhada já vem aberta.
- **Teto esgotado:** quando não sobra nada, o texto diz isso, em vez de "ainda cabem R$ 0,00".

### CD3. O resto fica recolhido [DECIDIDO PELO USUÁRIO]
**Decisão:** a conta com os maiores gastos fora do cartão, o simulador e o gráfico ficam recolhidos no fim da aba. As datas e o teto ficam recolhidos na fatura aberta. Um cartão sem datas mostra o formulário delas logo no topo.

### CD4. Datas com o nome do mês [DECIDIDO PELO USUÁRIO]
**Decisão:** nas telas do cartão, no teto do Início e no Calendário, "05/03" vira "5 de março", porque podia ser lido como mês e dia. No resumo do Calendário, "vence em 12/03" vira "fatura de março", pelo mês do vencimento. Datas com o ano, como "22/12/2026", continuam iguais.
- **Mudado pelo MD5 (seção 74):** a linha do resumo diz o período das compras e o dia do vencimento, com o nome do mês.

## 73. O débito e o crédito em Categorias e as cores do resumo (pedido do usuário em 2026-12-28)

### DC1. De onde saiu o gasto [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** a aba Categorias diz quanto foi "No débito e no Pix" e quanto foi "No crédito", no total do mês e na categoria aberta. "Em dinheiro" aparece só se houve gasto da carteira.
- **As partes somam o total** que a tela já mostrava, com as mesmas regras do que é gasto. O pagamento da fatura continua fora: cada compra conta no dia dela, como crédito.
- **De onde vem:** o SpendingCategory não sabe se a compra foi no cartão. O app lê isso do Ingestion pelo id, só para mostrar. Uma transação que falte lá conta como débito.
- **Não é o mesmo número do Calendário:** aqui o débito inclui as contas fixas e os aportes que têm categoria, porque o total da aba já os contava. No resumo do Calendário eles têm a linha deles, então o débito de lá pode ser menor.
- **Nos meses seguintes** não aparece: ali só há parcelas do cartão, e a tela já diz isso.

### DC2. Entrada e saída em cores [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** no resumo do mês, no Calendário, o que entra na conta fica em verde e o que sai, em vermelho. Vale também para a conta do mês que vem.
- **Só as linhas com sinal:** os saldos, a média por dia e as compras do cartão ficam em preto, porque não são movimentos da conta.
- **O sinal continua no rótulo** ("+ Entrou", "− Sacado"), para não depender só da cor.

## 74. O período das compras no resumo do mês (pedido do usuário em 2026-12-29)

O resumo de um mês dizia só "Cartão, fatura de março" com um valor, e dava para ler isso como o total da fatura. Eram só as compras feitas nela dentro do mês mostrado: as outras são do mês anterior. Só o texto muda: os valores são os mesmos.

### MD5. A linha diz de quando são as compras [DECIDIDO PELO USUÁRIO, detalhes ABERTO, muda MD2 e CD4]
**Decisão:** cada linha de "No cartão" diz o período das compras e quando a fatura vence: "Cartão, compras de 1º a 14 de março (fatura que vence em 22 de março)".
- **O período** é a parte da fatura que cai no mês mostrado, pelas datas do cartão, e não a primeira e a última compra.
- **"Compras desde 15 de março"** aparece quando ainda podem entrar compras nele. Num mês passado, o período sempre tem fim, mesmo com a fatura aberta.
- **As datas** têm o nome do mês, como no CD4.
- **Um cartão sem datas** continua só com o nome.

## 75. O repositório organizado para quem chega (pedido do usuário em 2026-12-29)

O usuário pediu para organizar o repositório, os documentos e o README, para uma pessoa de fora entender o app, e para conferir se havia dados pessoais. Nenhum comportamento muda.

### OR1. O kit em `docs/kit` [ABERTO]
**Decisão:** o modelo e os documentos gerados dele saem da raiz e vão para `docs/kit`. O README da raiz passa a apresentar o app, e o do kit continua com a descrição do domínio.
- **Contra o que o kit dizia:** ele pedia os arquivos na raiz, para as ferramentas de IA os acharem. Elas procuram só o `AGENTS.md`, o `CLAUDE.md` e o `GEMINI.md`, que continuam lá. No `AGENTS.md` só mudaram os caminhos.
- **Por que separar os READMEs:** o gerador reescreve o README do kit. Um README do app no mesmo arquivo seria apagado.
- **Ficam na raiz:** o `DECISIONS.md`, como o `AGENTS.md` manda, e o `PROGRAM.md`.

### OR2. Índice por assunto neste arquivo [ABERTO]
**Decisão:** as seções continuam na ordem em que foram decididas, porque o código e os PRs citam os números delas. Um índice no começo as agrupa por assunto. Uma seção nova entra nele.

### OR3. Nada da vida real no repositório [ABERTO, segurança]
**Decisão:** um diagnóstico com os dados reais entra aqui só pela conclusão, sem contagens, proporções, saldos, datas ou nomes. Nos testes, nomes de caixinhas, lojas e cartões são inventados.
- **O nome do modelo:** `project.name`, no `model.json`, era a descrição cortada no meio, e virou "Finanças: o modelo do domínio".
- **O que mudou:** os resultados dos diagnósticos e alguns exemplos deste arquivo ficaram genéricos, e parte dos nomes dos testes foi trocada. As decisões e os motivos são os mesmos.
- **Um repositório novo:** este começa num único commit, com os arquivos já revisados. O anterior, com o histórico, continua privado.

## 76. O dia de uma compra feita à noite (pedido do usuário em 2026-12-30)

Uma compra feita depois das 21h apareceu no dia seguinte. O PL3 lê a data em UTC, supondo que o banco manda só o dia, à meia-noite. Se ele manda a hora real, a noite em Brasília já é o dia seguinte em UTC.

### HR1. Diagnóstico das horas [DECIDIDO PELO USUÁRIO, detalhes ABERTO]
**Decisão:** antes de mudar a conta, um teste manual mostra que horas o banco informa: de cada transação perto de um dia, só se é conta ou cartão, o estado, a data e a hora em UTC. Da janela inteira, só contagens: à meia-noite em UTC, à meia-noite em Brasília (03:00) e com outra hora.
- **O que não sai:** nomes, descrições, ids e valores.
- **Não grava nada**, e a sincronização não o usa.
- **Resultado:** o banco manda a hora real, em UTC. A suposição do PL3 estava errada.

### HR2. O dia da transação é o de São Paulo [DECIDIDO PELO USUÁRIO, detalhes ABERTO, muda PL3]
**Decisão:** o adaptador do Pluggy converte a data e a hora de cada transação para America/Sao_Paulo, pela mesma base de fusos do "hoje" (D3).
- **À meia-noite exata em UTC**, vale a data como veio: é um banco que manda só o dia, e converter o jogaria para a véspera. Uma compra feita às 21h00min00s em ponto continua no dia seguinte.
- **O vencimento da fatura** é só um dia e não muda.
- **A compra pendente à noite:** a data em UTC já era amanhã, e a compra virava parcela futura (PI1). No dia seguinte ela entrava como parcela já reservada (BC10) e podia ficar fora do gasto do dia. Agora ela entra no próprio dia.

### HR3. A mudança de data não duplica o que já foi importado [ABERTO]
**Decisão:** a data faz parte do hash (I4). Quando a data em São Paulo difere da data em UTC, a fonte informa também a antiga (`former_dates`), e a importação trata como duplicata a transação já gravada com o hash antigo.
- **Por que não basta o id:** o Ingestion já recusa um id repetido, mas o Pluggy pode recriar uma pendente com outro id (PP2).

### HR4. As compras já gravadas são corrigidas [DECIDIDO PELO USUÁRIO, MODELO, detalhes ABERTO]
**Decisão:** no começo da sincronização, uma transação gravada com o dia antigo, de mesmo id, passa para o dia certo e levanta o evento novo `TransactionDateCorrected`. Categoria, nota e marcas ficam como estão.
- **Até onde vai:** só o que o Pluggy ainda devolve, cerca de 90 dias. A hora nunca foi gravada.
- **Da mais antiga para a mais nova:** duas compras iguais em dias seguidos trocam de hash em cadeia, e a primeira libera o da segunda. Se o hash novo já é de outra transação, a data não muda e a sincronização segue.
- **`DailyLimit`:** tira do gasto de hoje a compra que era de ontem. Uma compra gravada como de amanhã passa a contar hoje. Os limites dos dias já fechados não mudam.
- **`SpendingCategory`:** passa o gasto para o mês certo, se ele mudou. Um desvio já avisado não é desfeito (D17).
- **O que não muda:** o pagamento de conta fixa, o aporte e a receita já reconhecidos continuam no mês e no dia em que foram.

### HR5. Compra já guardada como parcela [RISCO]
Uma compra feita à noite num cartão com datas e importada só no dia seguinte já ficou como parcela reservada (BC10). A data dela é corrigida no Extrato e em Categorias, mas ela continua fora do gasto do Calendário: o DailyLimit guarda na mesma lista as contas fixas pagas, sem o motivo, e não dá para soltar só ela. As compras novas não passam por isso (HR2).
