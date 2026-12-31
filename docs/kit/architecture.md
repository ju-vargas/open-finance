# Arquitetura — derivada do seu modelo

Este documento é uma projeção determinística do modelo aprovado, não uma decisão de arquitetura. Ele descreve o que o DDD prescreve (postura) e o que o seu modelo implica (estrutura). Ele não escolhe estilo arquitetural nem stack — essas decisões dependem de requisitos não-funcionais que a modelagem não capturou, e o DDD é arquitetura-neutro (Vernon, IDDD, Cap. 4): use as arquiteturas e os padrões necessários, e nada além.

## Postura que o DDD exige

Independente da stack que você escolher, mantenha:

- Domínio isolado (dependency rule). O modelo (Aggregates, Entidades, VOs, Eventos) não depende de framework, banco ou transporte. Dependências apontam para dentro, em direção ao domínio.
- Ports & Adapters (Hexagonal). O que é externo (persistência, HTTP, mensageria) entra por portas (interfaces definidas pelo domínio) implementadas por adaptadores na borda.
- Linguagem Ubíqua no código. Nomes de classes, métodos e módulos usam exatamente os termos do glossário (`ubiquitous-language.md`). Não traduza, não sinonimize.

> Esta é a única recomendação de arquitetura "firme": vale para qualquer estilo que você escolher. As regras MUST do kit valem do mesmo jeito.

## Mapa estrutural do seu modelo

### Módulos por Bounded Context

- Ingestion `[bc-ingestion]`
- Daily Limit `[bc-daily-limit]`
- Goals `[bc-goals]`
- Wealth and Retirement `[bc-wealth-retirement]`
- Avatar `[bc-avatar]`
- On-Demand AI `[bc-ai-advisor]`
- Credentials `[bc-credentials]`

### Aggregates → Repositories (1 por raiz)

| Aggregate | Raiz | Repository | Invariantes protegidas |
| --- | --- | --- | --- |
| Account `[agg-ingestion-account]` | `Account` | `AccountRepository` | nenhuma própria |
| Card `[agg-ingestion-card]` | `Card` | `CardRepository` | nenhuma própria |
| Transaction `[agg-ingestion-transaction]` | `Transaction` | `TransactionRepository` | O hash da transação é formado por data + valor + descrição.<br>Uma transação marcada como transferência interna não entra no cálculo de despesa. |
| CashExpense `[agg-ingestion-cashexpense]` | `CashExpense` | `CashExpenseRepository` | nenhuma própria |
| CategoryRule `[agg-ingestion-categoryrule]` | `CategoryRule` | `CategoryRuleRepository` | Só existe uma CategoryRule por nome de loja, sem diferenciar maiúsculas, acentos nem o número da parcela. |
| InvestmentPosition `[agg-ingestion-investmentposition]` | `InvestmentPosition` | `InvestmentPositionRepository` | nenhuma própria |
| DailyLimit `[agg-daily-limit-dailylimit]` | `DailyLimit` | `DailyLimitRepository` | Em cada prazo, o limite diário é (Saldo + Receitas que caem no prazo − Contas Fixas que vencem no prazo − Aportes das metas a fazer) dividido pelos dias do prazo; vale o menor entre os prazos.<br>Receitas, contas fixas e aportes já ocorridos no mês não entram no cálculo, porque já estão refletidos no saldo.<br>Cada gasto reduz o limite do dia no valor do gasto.<br>O gasto que passa do limite do dia é diluído nos dias restantes, reduzindo o limite de cada um deles.<br>Uma receita só conta a partir do dia dela: além do fim do mês, há um prazo até a véspera de cada receita deste mês e do próximo, e a receita atrasada não conta até cair.<br>Com as datas de algum cartão, há também um prazo que passa por todo o mês que vem, até a véspera da primeira receita do mês seguinte a ele, com todas as faturas devidas; nos outros prazos, só pesam as faturas que vencem neles. |
| SpendingCategory `[agg-daily-limit-spendingcategory]` | `SpendingCategory` | `SpendingCategoryRepository` | A média histórica da categoria é a média móvel dos gastos dela nos 3 meses anteriores.<br>O gasto da categoria acima de 20% da sua média histórica é detectado como desvio. |
| BillCeiling `[agg-daily-limit-billceiling]` | `BillCeiling` | `BillCeilingRepository` | Há um só BillCeiling por cartão e fechamento.<br>O teto fica entre zero e o valor automático, que não muda até a fatura fechar.<br>O teto só avisa: não muda o limite do dia nem recusa uma compra. |
| SavingsBox `[agg-goals-savingsbox]` | `SavingsBox` | `SavingsBoxRepository` | Toda caixinha tem uma meta e um prazo.<br>O aporte mensal é (meta − valor já guardado) dividido pelos meses restantes até o prazo, recalculado a cada mês. |
| FixedBill `[agg-goals-fixedbill]` | `FixedBill` | `FixedBillRepository` | Uma conta fixa só passa a existir quando o usuário a cadastra; a sugestão do app não a cria sozinha. |
| SavingsGroup `[agg-goals-savingsgroup]` | `SavingsGroup` | `SavingsGroupRepository` | A soma das partes das caixinhas, da parte fora das caixinhas e dos movimentos ainda sem caixinha é igual ao total que o banco informa sob o nome do grupo.<br>Há no máximo um grupo por nome de investimento.<br>O rendimento é dividido entre as partes na proporção do que cada uma tem.<br>Um grupo desligado não tem posições, partes, parte fora nem movimentos, e ignora as posições do banco. |
| Wealth `[agg-wealth-retirement-wealth]` | `Wealth` | `WealthRepository` | O patrimônio consolidado é a soma do valor das posições de investimento e de ações consolidadas. |
| RetirementPlan `[agg-wealth-retirement-retirementplan]` | `RetirementPlan` | `RetirementPlanRepository` | O plano de aposentadoria é calculado a partir das respostas do questionário, com juros compostos e taxa de retirada.<br>A taxa de retirada usada no cálculo é a informada pelo usuário no questionário. |
| Avatar `[agg-avatar-avatar]` | `Avatar` | `AvatarRepository` | O avatar tem três estados: bem, atenção e mal.<br>O avatar fica bem quando o limite do dia e as metas e contas do mês estão cumpridos, em atenção quando um dos dois falhou e mal quando os dois falharam. |
| AnalysisRequest `[agg-ai-advisor-analysisrequest]` | `AnalysisRequest` | `AnalysisRequestRepository` | Um pedido só é criado por ação explícita do usuário.<br>Um pedido é de um destes tipos: analisar planos de longo prazo, sugerir orçamento de caixinhas ou pesquisar informações sobre ações.<br>O texto do pedido leva apenas dados agregados e anonimizados; nomes e identificadores ficam só na legenda local. |
| Conversation `[agg-ai-advisor-conversation]` | `Conversation` | `ConversationRepository` | O que sai do computador leva apenas dados agregados e anonimizados e a pergunta do usuário; os nomes de caixinhas, contas fixas e categorias próprias saem como rótulos.<br>Uma pergunta com CPF, CNPJ, cartão, telefone, e-mail, UUID ou 9 dígitos seguidos é recusada.<br>Uma conversa guardada tem de 1 a 20 perguntas, todas respondidas.<br>O resumo e a legenda não mudam durante a conversa. |
| Credential `[agg-credentials-credential]` | `Credential` | `CredentialRepository` | Uma credencial é do Open Finance.<br>O segredo da credencial é guardado exclusivamente no Keychain ou Credential Manager do sistema operacional. |

- MUST: referencie outros Aggregates por identidade (por id), nunca por objeto (regra 3, Cap. 10).
- MUST: cada Aggregate carrega uma versão, e o Repository dele só grava o Aggregate se ninguém o gravou depois da leitura (concorrência otimista); cada regra de unicidade ou de limite, seja invariante ou da descrição de um Aggregate, ganha um teste com duas chamadas simultâneas.
- MUST: quando um Aggregate segura uma vaga ou uma contagem (vagas, estoque, capacidade) para uma operação de outro Aggregate que ainda não aconteceu, o que foi segurado volta se essa operação não acontecer, por desistência ou falha.

### Integração entre Contextos

- Credentials → Ingestion via Open Host Service `[rel-credentials-ingestion]`
- Ingestion → Daily Limit via Customer/Supplier `[rel-ingestion-daily-limit]`
- Ingestion → Goals via Conformist `[rel-ingestion-goals]`
- Ingestion → Wealth and Retirement via Customer/Supplier `[rel-ingestion-wealth-retirement]`
- Goals → Daily Limit via Customer/Supplier `[rel-goals-daily-limit]`
- Daily Limit → Avatar via Conformist `[rel-daily-limit-avatar]`
- Goals → Avatar via Conformist `[rel-goals-avatar]`
- Wealth and Retirement → On-Demand AI via Conformist `[rel-wealth-retirement-ai-advisor]`
- Goals → On-Demand AI via Conformist `[rel-goals-ai-advisor]`
- Daily Limit → On-Demand AI via Conformist `[rel-daily-limit-ai-advisor]`

### Consistência eventual (fato do modelo)

- DailyLimit reage a AccountBalanceUpdated, levantado por Account: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-account-fetched]`
- DailyLimit reage a CardFetched, levantado por Card: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-card-fetched]`
- DailyLimit reage a CardBillsUpdated, levantado por Card: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-card-bills-updated]`
- DailyLimit reage a TransactionImported, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-imported]`
- SpendingCategory reage a TransactionImported, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-imported]`
- FixedBill reage a TransactionImported, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-imported]`
- SavingsBox reage a TransactionImported, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-imported]`
- DailyLimit reage a TransactionReclassified, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-reclassified]`
- SpendingCategory reage a TransactionReclassified, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-reclassified]`
- DailyLimit reage a CounterpartyIdentified, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-counterparty-identified]`
- DailyLimit reage a TransactionDateCorrected, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-date-corrected]`
- SpendingCategory reage a TransactionDateCorrected, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-date-corrected]`
- SpendingCategory reage a CategoryChanged, levantado por Transaction: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-transaction-category-changed]`
- DailyLimit reage a CashExpenseRecorded, levantado por CashExpense: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-cashexpense-recorded]`
- SpendingCategory reage a CashExpenseRecorded, levantado por CashExpense: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-cashexpense-recorded]`
- SpendingCategory reage a CategoryChanged, levantado por CashExpense: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-cashexpense-category-changed]`
- Wealth reage a InvestmentPositionUpdated, levantado por InvestmentPosition: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-investmentposition-updated]`
- SavingsGroup reage a InvestmentPositionUpdated, levantado por InvestmentPosition: consistência eventual entre os dois Aggregates (regra 4) `[evt-ingestion-investmentposition-updated]`
- Avatar reage a DailyLimitCalculated, levantado por DailyLimit: consistência eventual entre os dois Aggregates (regra 4) `[evt-daily-limit-dailylimit-calculated]`
- Avatar reage a ExpenseDeducted, levantado por DailyLimit: consistência eventual entre os dois Aggregates (regra 4) `[evt-daily-limit-dailylimit-expense-deducted]`
- DailyLimit reage a SavingsBoxCreated, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-created]`
- DailyLimit reage a ContributionRecorded, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-contribution-recorded]`
- Avatar reage a ContributionRecorded, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-contribution-recorded]`
- DailyLimit reage a MonthlyContributionRecalculated, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-monthly-contribution-recalculated]`
- DailyLimit reage a SavingsBoxUpdated, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-updated]`
- DailyLimit reage a SavingsBoxClosed, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-closed]`
- Avatar reage a SavingsBoxClosed, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-closed]`
- SavingsGroup reage a SavingsBoxClosed, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-closed]`
- Avatar reage a ContributionMissed, levantado por SavingsBox: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsbox-contribution-missed]`
- DailyLimit reage a FixedBillRegistered, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-registered]`
- DailyLimit reage a FixedBillPaid, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-paid]`
- Avatar reage a FixedBillPaid, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-paid]`
- DailyLimit reage a FixedBillUpdated, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-updated]`
- DailyLimit reage a FixedBillRemoved, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-removed]`
- Avatar reage a FixedBillRemoved, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-removed]`
- Avatar reage a FixedBillOverdue, levantado por FixedBill: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-fixedbill-overdue]`
- SavingsBox reage a GroupMovementAssigned, levantado por SavingsGroup: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsgroup-movement-assigned]`
- SavingsBox reage a SavingsGroupShared, levantado por SavingsGroup: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsgroup-shared]`
- SavingsBox reage a GroupShareMoved, levantado por SavingsGroup: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsgroup-share-moved]`
- SavingsBox reage a SavingsGroupRemoved, levantado por SavingsGroup: consistência eventual entre os dois Aggregates (regra 4) `[evt-goals-savingsgroup-removed]`

- MUST: a consistência eventual exige que todo Domain Event chegue a quem reage a ele e que a reação que falha seja refeita, não descartada.
- MUST: a reação aguenta receber o mesmo evento duas vezes, e a recusa por regra não é refeita.

## O que fica com você

Deliberadamente não decidimos isto — depende de requisitos que a modelagem não coletou, e o DDD não prescreve (IDDD, Cap. 4):

- Estilo de propagação da consistência eventual: mensageria event-driven vs. chamada in-process. O fato da consistência eventual está acima; o como é seu.
- CQRS (separar modelo de leitura/escrita), Event Sourcing, monolito vs. serviços.
- Stack: linguagem, framework, banco/ORM, transporte (REST/GraphQL/gRPC), deploy.

_Gerado a partir do modelo aprovado. Fonte de verdade: `model.json`. Regenerável._
