# Ubiquitous Language

## Avatar

### Avatar

Personagem estilo Ditto na tela inicial que mostra a saúde financeira de relance.

`gt-avatar`

### Avatar State

Cor e estado do avatar, que mudam conforme o cumprimento do limite diário e das metas e contas do mês.

`gt-avatar-state`

### Financial Health

Leitura de relance do cumprimento do limite diário e das metas e contas do mês, interpretada a partir de outros contextos.

`gt-financial-health`

## Credentials

### Credential

Chave de acesso ao Open Finance, configurada pela interface pelo usuário.

`gt-credential`

### CredentialConfigured

Fato de o usuário ter configurado pela interface a credencial do Open Finance.

`gt-credentialconfigured`

### CredentialProvider

Provedor ao qual a credencial dá acesso: Open Finance.

`gt-credentialprovider`

### Keychain

Cofre nativo do sistema operacional (Keychain ou Credential Manager), único lugar onde as credenciais são guardadas.

`gt-keychain`

## Daily Limit

### BillCeiling

Até quanto comprar na fatura aberta de um cartão. Só avisa.

`gt-billceiling`

### CardBudget

Quanto gastar no cartão por mês, já com as parcelas, sem pesar no limite dos meses seguintes.

`gt-cardbudget`

### Daily Limit

Quanto o usuário pode gastar hoje, calculado a partir do saldo e do que ainda falta receber, pagar em contas fixas e aportar nas caixinhas até o fim do mês, dividido pelos dias restantes.

`gt-daily-limit`

### DatedBill

O que o limite desconta de um cartão numa data de vencimento.

`gt-dated-bill-daily-limit`

### DayLimit

Limite de um dia específico junto com o quanto já foi gasto nele.

`gt-daylimit`

### ExcessDiluted

Fato de o gasto acima do limite do dia ter sido diluído nos dias restantes, reduzindo o limite de cada um.

`gt-excessdiluted`

### Expected Income

Receita que o usuário espera receber no mês, como o salário, cadastrada no app e reconhecida no depósito, pela palavra-chave na descrição ou no nome de quem pagou.

`gt-expected-income`

### Expense

Gasto já limpo, vindo da ingestão, que reduz o limite do dia.

`gt-expense`

### ExpenseDeducted

Fato de um gasto ter reduzido o limite do dia no seu valor.

`gt-expensededucted`

### Fixed Bill

Aqui, apenas o valor das contas fixas do mês a deduzir no cálculo do limite diário.

`gt-fixed-bill-daily-limit`

### Goal Contribution

Aqui, apenas o valor do aporte mensal das caixinhas a deduzir no cálculo do limite diário.

`gt-goal-contribution-daily-limit`

### MonthlySpending

Total gasto numa categoria em um mês, base da média móvel da categoria.

`gt-monthlyspending`

### Overspending

Excesso de gasto além do limite do dia, diluído nos dias restantes.

`gt-overspending`

### Spending Deviation

Desvio de gasto em uma categoria detectado por médias móveis, por exemplo acima de 20% da média histórica.

`gt-spending-deviation`

### SpendingCategory

Categoria de gasto com seu histórico e sua média móvel, contra a qual se compara o gasto para detectar desvios.

`gt-spendingcategory`

### Wallet

Dinheiro físico que o usuário tem na carteira; entra no saldo do limite diário.

`gt-wallet`

## Goals

### Contribution

Aporte efetivamente registrado numa caixinha ao reconhecer a transferência correspondente nas transações do Open Finance.

`gt-contribution`

### ContributionMissed

Fato de uma caixinha ter passado do dia do aporte sem aporte reconhecido no mês.

`gt-contributionmissed`

### Fixed Bill

Conta fixa do mês, como aluguel ou assinatura, cadastrada pelo usuário no app.

`gt-fixed-bill-goals`

### FixedBillOverdue

Fato de uma conta fixa ter passado do vencimento sem pagamento reconhecido no mês.

`gt-fixedbilloverdue`

### FixedBillPaid

Fato de uma conta fixa ter ficado paga no mês ao se reconhecer a transação do pagamento vinda do Open Finance.

`gt-fixedbillpaid`

### FixedBillStatus

Situação de uma conta fixa no mês: a pagar ou paga.

`gt-fixedbillstatus`

### Goal Contribution

Aporte mensal determinado para cada caixinha a partir de sua meta e de seu prazo.

`gt-goal-contribution-goals`

### Group Movement

Aplicação ou resgate percebido no grupo do banco, à espera de o usuário dizer de qual caixinha foi.

`gt-group-movement`

### MonthlyContributionRecalculated

Fato de o aporte mensal de uma caixinha ter sido recalculado: na virada do mês, a partir do que falta para a meta e dos meses até o prazo, ou para zero, quando a caixinha conclui no meio do mês.

`gt-monthlycontributionrecalculated`

### Savings Box

Caixinha com meta e prazo próprios, para a qual se determina um aporte mensal.

`gt-savings-box`

### Savings Group

Dinheiro que o banco informa sob um mesmo nome de investimento, dividido entre caixinhas e uma parte fora delas.

`gt-savings-group`

### Suggested Fixed Bill

Conta fixa que o app sugere ao perceber padrões nas transações, e que o usuário pode cadastrar.

`gt-suggested-fixed-bill`

## Ingestion

### Account

Conta do usuário trazida do Open Finance, com seu saldo, atualizada a cada busca; as transações a referenciam.

`gt-account`

### AccountMovement

Por que o dinheiro entrou numa conta ou saiu dela: receita, gasto, fatura paga, investimento, saque ou transferência entre as contas do usuário.

`gt-accountmovement`

### Asset Class

Classe da posição como o banco a informa: renda fixa (FixedIncome), ações (Stock), fundos imobiliários (RealEstateFund) ou outros (Other). Ausente quando o banco nunca a informou; nunca é deduzida do nome ou do ticker (§50).

`gt-asset-class-ingestion`

### BillingCycle

Dias em que a fatura de um cartão fecha e vence, informados pelo usuário; dizem em que fatura cai cada compra.

`gt-billing-cycle`

### Card

Cartão do usuário trazido do Open Finance, ao qual se referem as transações feitas nele.

`gt-card`

### CardBillsUpdated

Fato de as faturas de um cartão, separadas pelo vencimento, terem mudado.

`gt-cardbillsupdated`

### Cash Expense

Gasto em dinheiro físico registrado à mão pelo usuário, que entra ao lado das transações do Open Finance.

`gt-cash-expense-ingestion`

### Cash Withdrawal

Saque em dinheiro: não é gasto, o dinheiro vai para a carteira.

`gt-cash-withdrawal`

### CashExpenseRecorded

Fato de o usuário ter registrado à mão um gasto em dinheiro físico.

`gt-cashexpenserecorded`

### CategoryChanged

Fato de o usuário ter trocado a categoria de um gasto por outra que já existe.

`gt-categorychanged`

### CategoryRule

Regra do usuário que põe as compras com um nome de loja sempre na mesma categoria.

`gt-categoryrule`

### Counterparty Name

Nome de quem pagou uma entrada ou recebeu uma saída, como a fonte do Open Finance o informa.

`gt-counterparty-name`

### CounterpartyIdentified

Fato de a fonte ter informado o nome da contraparte de uma transação já importada.

`gt-counterpartyidentified`

### DatedBill

O que vence de um cartão numa data: a parte devida e as parcelas que ainda entram.

`gt-dated-bill`

### Future Installment

Parcela de uma compra no cartão que o banco já informa e que ainda não venceu. Não é gasto nem Transaction até a data dela.

`gt-future-installment`

### Internal Transfer

Movimentação entre contas do próprio usuário, marcada na ingestão para ser ignorada no cálculo de despesa.

`gt-internal-transfer`

### Investment Position

Posição de investimento ou ação trazida do Open Finance junto com contas e cartões.

`gt-investment-position-ingestion`

### Money

Quantia monetária imutável, com valor e moeda, usada para o saldo da conta e o valor de transações, gastos em dinheiro e posições trazidos na ingestão.

`gt-money-ingestion`

### One-Off Expense

Um gasto que o usuário marcou como um que não vai se repetir. Fica fora só da média do CardBudget.

`gt-oneoff`

### Open Bill

Fatura em aberto do cartão: o limite usado menos as parcelas futuras. Sai do saldo no cálculo do limite diário.

`gt-open-bill`

### Transaction

Movimentação bruta trazida do Open Finance de uma conta ou cartão, ainda sujeita a deduplicação e à marcação de transferência interna.

`gt-transaction`

### Transaction Hash

Identificador formado por data, valor e descrição de uma transação, usado para reconhecer transações duplicadas.

`gt-transaction-hash`

### TransactionDateCorrected

Fato de o dia de uma transação já importada ter sido corrigido para o dia em São Paulo.

`gt-transactiondatecorrected`

### TransactionImported

Fato de uma transação nova, de hash ainda inexistente, ter sido trazida do Open Finance, já com a marca de transferência interna quando for o caso.

`gt-transactionimported`

### TransactionReclassified

Fato de a marca de transferência interna de uma transação ter sido corrigida.

`gt-transactionreclassified`

## On-Demand AI

### Analysis Request

Pedido explícito do usuário, por clique, para que a IA analise planos de longo prazo, sugira orçamento de caixinhas ou pesquise ações.

`gt-analysis-request`

### AnalysisAnswered

Fato de o usuário ter colado e guardado a resposta do Claude a um pedido.

`gt-analysisanswered`

### AnalysisType

Tipo de um pedido à IA: analisar planos de longo prazo, sugerir orçamento de caixinhas ou pesquisar informações sobre ações.

`gt-analysistype`

### Anonymized Data

Dados agregados e anonimizados, os únicos do usuário enviados ao Claude, além da pergunta que ele escrever.

`gt-anonymized-data`

### Conversation

Conversa com o Claude na aba IA: um resumo fixo das finanças e até 20 perguntas respondidas.

`gt-conversation`

### Legend

Lista local que liga cada rótulo do pedido, como "Caixinha 1", ao nome real; nunca entra no texto levado ao Claude.

`gt-legend`

### QuestionAnswered

Fato de o Claude ter respondido uma pergunta e a resposta ter sido guardada.

`gt-questionanswered`

### Savings Box Budget Suggestion

Sugestão de orçamento de caixinhas produzida pela IA a pedido do usuário.

`gt-savings-box-budget-suggestion`

## Wealth and Retirement

### Asset Class

Classe da posição consolidada: renda fixa (FixedIncome), ações (Stock), fundos imobiliários (RealEstateFund) ou outros (Other). Ausente enquanto o banco não a informou (§50).

`gt-asset-class-wealth-retirement`

### Investment Position

Posição de investimento ou ação já consolidada no patrimônio, acompanhada no longo prazo.

`gt-investment-position-wealth-retirement`

### Net Worth

Patrimônio consolidado do usuário, incluindo as ações, a partir das posições vindas pelo Open Finance.

`gt-net-worth`

### Retirement Plan

Plano de aposentadoria gerado a partir de um questionário e do cálculo de juros compostos e taxa de retirada.

`gt-retirement-plan`

### Retirement Questionnaire

Questionário respondido pelo usuário que serve de base para gerar o plano de aposentadoria.

`gt-retirement-questionnaire`

### RetirementProjection

Resultado do cálculo de juros compostos e taxa de retirada do plano de aposentadoria, com o valor-alvo e a retirada mensal.

`gt-retirementprojection`

### WealthConsolidated

Fato de o patrimônio ter sido consolidado a partir de uma posição atualizada vinda da ingestão.

`gt-wealthconsolidated`

### Withdrawal Rate

Taxa de retirada usada no cálculo do plano de aposentadoria.

`gt-withdrawal-rate`
