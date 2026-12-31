# Domain Events

Este diagrama mostra o fluxo de Domain Events do modelo: cada Aggregate levanta eventos e os consumidores reagem por consistência eventual. A seta do Aggregate para o evento quer dizer que o Aggregate levanta o evento, e leva o comando que o causa, quando há; a seta do evento para o Aggregate quer dizer que o Aggregate reage a ele. É um fato do modelo — o estilo de propagação (mensageria vs. in-process) fica com você.

## Diagrama

```mermaid
flowchart TB
  accTitle: Event Flow
  accDescr {
    Credential levanta CredentialConfigured pelo comando ConfigureCredential.
    Account levanta AccountBalanceUpdated pelo comando SyncOpenFinance.
    DailyLimit reage a AccountBalanceUpdated.
    Card levanta CardFetched pelo comando SyncOpenFinance.
    DailyLimit reage a CardFetched.
    Card levanta CardBillsUpdated pelo comando SyncOpenFinance.
    DailyLimit reage a CardBillsUpdated.
    Transaction levanta TransactionImported pelo comando SyncOpenFinance.
    DailyLimit, SpendingCategory, FixedBill e SavingsBox reagem a TransactionImported.
    Transaction levanta TransactionReclassified pelo comando CorrectInternalTransfer.
    DailyLimit e SpendingCategory reagem a TransactionReclassified.
    Transaction levanta CounterpartyIdentified pelo comando SyncOpenFinance.
    DailyLimit reage a CounterpartyIdentified.
    Transaction levanta TransactionDateCorrected pelo comando SyncOpenFinance.
    DailyLimit e SpendingCategory reagem a TransactionDateCorrected.
    Transaction levanta CategoryChanged pelo comando ChangeCategory.
    SpendingCategory reage a CategoryChanged.
    CashExpense levanta CashExpenseRecorded pelo comando RecordCashExpense.
    DailyLimit e SpendingCategory reagem a CashExpenseRecorded.
    CashExpense levanta CategoryChanged pelo comando ChangeCategory.
    SpendingCategory reage a CategoryChanged.
    InvestmentPosition levanta InvestmentPositionUpdated pelo comando SyncOpenFinance.
    Wealth e SavingsGroup reagem a InvestmentPositionUpdated.
    DailyLimit levanta DailyLimitCalculated.
    Avatar reage a DailyLimitCalculated.
    DailyLimit levanta ExpenseDeducted.
    Avatar reage a ExpenseDeducted.
    DailyLimit levanta ExcessDiluted.
    SpendingCategory levanta SpendingDeviationDetected.
    BillCeiling levanta BillCeilingSet pelo comando SetBillCeiling.
    BillCeiling levanta BillCeilingExceeded.
    SavingsBox levanta SavingsBoxCreated pelo comando CreateSavingsBox.
    DailyLimit reage a SavingsBoxCreated.
    SavingsBox levanta ContributionRecorded.
    DailyLimit e Avatar reagem a ContributionRecorded.
    SavingsBox levanta MonthlyContributionRecalculated.
    DailyLimit reage a MonthlyContributionRecalculated.
    SavingsBox levanta SavingsBoxUpdated pelo comando UpdateSavingsBox.
    DailyLimit reage a SavingsBoxUpdated.
    SavingsBox levanta SavingsBoxClosed pelo comando CloseSavingsBox.
    DailyLimit, Avatar e SavingsGroup reagem a SavingsBoxClosed.
    SavingsBox levanta SavingsBoxBalanceUpdated pelo comando RecordSavingsBoxYield.
    SavingsBox levanta ContributionMissed.
    Avatar reage a ContributionMissed.
    FixedBill levanta FixedBillRegistered pelo comando RegisterFixedBill.
    DailyLimit reage a FixedBillRegistered.
    FixedBill levanta FixedBillPaid.
    DailyLimit e Avatar reagem a FixedBillPaid.
    FixedBill levanta FixedBillUpdated pelo comando UpdateFixedBill.
    DailyLimit reage a FixedBillUpdated.
    FixedBill levanta FixedBillRemoved pelo comando RemoveFixedBill.
    DailyLimit e Avatar reagem a FixedBillRemoved.
    FixedBill levanta FixedBillOverdue.
    Avatar reage a FixedBillOverdue.
    SavingsGroup levanta SavingsGroupCreated pelo comando CreateSavingsGroup.
    SavingsGroup levanta GroupMovementDetected.
    SavingsGroup levanta GroupMovementAssigned pelo comando AssignGroupMovement.
    SavingsBox reage a GroupMovementAssigned.
    SavingsGroup levanta GroupMovementSplit pelo comando SplitGroupMovement.
    SavingsGroup levanta GroupMovementReturned.
    SavingsGroup levanta SavingsGroupShared.
    SavingsBox reage a SavingsGroupShared.
    SavingsGroup levanta GroupShareMoved pelo comando MoveGroupShare.
    SavingsBox reage a GroupShareMoved.
    SavingsGroup levanta SavingsGroupRemoved pelo comando RemoveSavingsGroup.
    SavingsBox reage a SavingsGroupRemoved.
    Wealth levanta WealthConsolidated.
    RetirementPlan levanta RetirementPlanGenerated pelo comando AnswerQuestionnaire.
    AnalysisRequest levanta AnalysisRequested pelo comando RequestAnalysis.
    AnalysisRequest levanta AnalysisAnswered pelo comando RecordAnalysisAnswer.
    Conversation levanta QuestionAnswered pelo comando AskQuestion.
    Cápsula: Aggregate. Retângulo: Domain Event.
    A linha do Aggregate ao Domain Event quer dizer que o Aggregate levanta o evento.
    Quando há comando, o nome dele vai nessa linha.
    A linha do Domain Event ao Aggregate quer dizer que o Aggregate reage ao evento.
  }
  agg_credentials_credential(["Credential"])
  agg_ingestion_account(["Account"])
  agg_daily_limit_dailylimit(["DailyLimit"])
  agg_ingestion_card(["Card"])
  agg_ingestion_transaction(["Transaction"])
  agg_daily_limit_spendingcategory(["SpendingCategory"])
  agg_goals_fixedbill(["FixedBill"])
  agg_goals_savingsbox(["SavingsBox"])
  agg_ingestion_cashexpense(["CashExpense"])
  agg_ingestion_investmentposition(["InvestmentPosition"])
  agg_wealth_retirement_wealth(["Wealth"])
  agg_goals_savingsgroup(["SavingsGroup"])
  agg_avatar_avatar(["Avatar"])
  agg_daily_limit_billceiling(["BillCeiling"])
  agg_wealth_retirement_retirementplan(["RetirementPlan"])
  agg_ai_advisor_analysisrequest(["AnalysisRequest"])
  agg_ai_advisor_conversation(["Conversation"])
  evt_credentials_credential_configured["CredentialConfigured"]
  evt_ingestion_account_fetched["AccountBalanceUpdated"]
  evt_ingestion_card_fetched["CardFetched"]
  evt_ingestion_card_bills_updated["CardBillsUpdated"]
  evt_ingestion_transaction_imported["TransactionImported"]
  evt_ingestion_transaction_reclassified["TransactionReclassified"]
  evt_ingestion_transaction_counterparty_identified["CounterpartyIdentified"]
  evt_ingestion_transaction_date_corrected["TransactionDateCorrected"]
  evt_ingestion_transaction_category_changed["CategoryChanged"]
  evt_ingestion_cashexpense_recorded["CashExpenseRecorded"]
  evt_ingestion_cashexpense_category_changed["CategoryChanged"]
  evt_ingestion_investmentposition_updated["InvestmentPositionUpdated"]
  evt_daily_limit_dailylimit_calculated["DailyLimitCalculated"]
  evt_daily_limit_dailylimit_expense_deducted["ExpenseDeducted"]
  evt_daily_limit_dailylimit_excess_diluted["ExcessDiluted"]
  evt_daily_limit_spendingcategory_deviation_detected["SpendingDeviationDetected"]
  evt_daily_limit_billceiling_set["BillCeilingSet"]
  evt_daily_limit_billceiling_exceeded["BillCeilingExceeded"]
  evt_goals_savingsbox_created["SavingsBoxCreated"]
  evt_goals_savingsbox_contribution_recorded["ContributionRecorded"]
  evt_goals_savingsbox_monthly_contribution_recalculated["MonthlyContributionRecalculated"]
  evt_goals_savingsbox_updated["SavingsBoxUpdated"]
  evt_goals_savingsbox_closed["SavingsBoxClosed"]
  evt_goals_savingsbox_balance_updated["SavingsBoxBalanceUpdated"]
  evt_goals_savingsbox_contribution_missed["ContributionMissed"]
  evt_goals_fixedbill_registered["FixedBillRegistered"]
  evt_goals_fixedbill_paid["FixedBillPaid"]
  evt_goals_fixedbill_updated["FixedBillUpdated"]
  evt_goals_fixedbill_removed["FixedBillRemoved"]
  evt_goals_fixedbill_overdue["FixedBillOverdue"]
  evt_goals_savingsgroup_created["SavingsGroupCreated"]
  evt_goals_savingsgroup_movement_detected["GroupMovementDetected"]
  evt_goals_savingsgroup_movement_assigned["GroupMovementAssigned"]
  evt_goals_savingsgroup_movement_split["GroupMovementSplit"]
  evt_goals_savingsgroup_movement_returned["GroupMovementReturned"]
  evt_goals_savingsgroup_shared["SavingsGroupShared"]
  evt_goals_savingsgroup_share_moved["GroupShareMoved"]
  evt_goals_savingsgroup_removed["SavingsGroupRemoved"]
  evt_wealth_retirement_wealth_consolidated["WealthConsolidated"]
  evt_wealth_retirement_retirementplan_generated["RetirementPlanGenerated"]
  evt_ai_advisor_analysisrequest_requested["AnalysisRequested"]
  evt_ai_advisor_analysisrequest_answered["AnalysisAnswered"]
  evt_ai_advisor_conversation_questionanswered["QuestionAnswered"]
  agg_credentials_credential -->|"ConfigureCredential"| evt_credentials_credential_configured
  agg_ingestion_account -->|"SyncOpenFinance"| evt_ingestion_account_fetched
  evt_ingestion_account_fetched --> agg_daily_limit_dailylimit
  agg_ingestion_card -->|"SyncOpenFinance"| evt_ingestion_card_fetched
  evt_ingestion_card_fetched --> agg_daily_limit_dailylimit
  agg_ingestion_card -->|"SyncOpenFinance"| evt_ingestion_card_bills_updated
  evt_ingestion_card_bills_updated --> agg_daily_limit_dailylimit
  agg_ingestion_transaction -->|"SyncOpenFinance"| evt_ingestion_transaction_imported
  evt_ingestion_transaction_imported --> agg_daily_limit_dailylimit
  evt_ingestion_transaction_imported --> agg_daily_limit_spendingcategory
  evt_ingestion_transaction_imported --> agg_goals_fixedbill
  evt_ingestion_transaction_imported --> agg_goals_savingsbox
  agg_ingestion_transaction -->|"CorrectInternalTransfer"| evt_ingestion_transaction_reclassified
  evt_ingestion_transaction_reclassified --> agg_daily_limit_dailylimit
  evt_ingestion_transaction_reclassified --> agg_daily_limit_spendingcategory
  agg_ingestion_transaction -->|"SyncOpenFinance"| evt_ingestion_transaction_counterparty_identified
  evt_ingestion_transaction_counterparty_identified --> agg_daily_limit_dailylimit
  agg_ingestion_transaction -->|"SyncOpenFinance"| evt_ingestion_transaction_date_corrected
  evt_ingestion_transaction_date_corrected --> agg_daily_limit_dailylimit
  evt_ingestion_transaction_date_corrected --> agg_daily_limit_spendingcategory
  agg_ingestion_transaction -->|"ChangeCategory"| evt_ingestion_transaction_category_changed
  evt_ingestion_transaction_category_changed --> agg_daily_limit_spendingcategory
  agg_ingestion_cashexpense -->|"RecordCashExpense"| evt_ingestion_cashexpense_recorded
  evt_ingestion_cashexpense_recorded --> agg_daily_limit_dailylimit
  evt_ingestion_cashexpense_recorded --> agg_daily_limit_spendingcategory
  agg_ingestion_cashexpense -->|"ChangeCategory"| evt_ingestion_cashexpense_category_changed
  evt_ingestion_cashexpense_category_changed --> agg_daily_limit_spendingcategory
  agg_ingestion_investmentposition -->|"SyncOpenFinance"| evt_ingestion_investmentposition_updated
  evt_ingestion_investmentposition_updated --> agg_wealth_retirement_wealth
  evt_ingestion_investmentposition_updated --> agg_goals_savingsgroup
  agg_daily_limit_dailylimit --> evt_daily_limit_dailylimit_calculated
  evt_daily_limit_dailylimit_calculated --> agg_avatar_avatar
  agg_daily_limit_dailylimit --> evt_daily_limit_dailylimit_expense_deducted
  evt_daily_limit_dailylimit_expense_deducted --> agg_avatar_avatar
  agg_daily_limit_dailylimit --> evt_daily_limit_dailylimit_excess_diluted
  agg_daily_limit_spendingcategory --> evt_daily_limit_spendingcategory_deviation_detected
  agg_daily_limit_billceiling -->|"SetBillCeiling"| evt_daily_limit_billceiling_set
  agg_daily_limit_billceiling --> evt_daily_limit_billceiling_exceeded
  agg_goals_savingsbox -->|"CreateSavingsBox"| evt_goals_savingsbox_created
  evt_goals_savingsbox_created --> agg_daily_limit_dailylimit
  agg_goals_savingsbox --> evt_goals_savingsbox_contribution_recorded
  evt_goals_savingsbox_contribution_recorded --> agg_daily_limit_dailylimit
  evt_goals_savingsbox_contribution_recorded --> agg_avatar_avatar
  agg_goals_savingsbox --> evt_goals_savingsbox_monthly_contribution_recalculated
  evt_goals_savingsbox_monthly_contribution_recalculated --> agg_daily_limit_dailylimit
  agg_goals_savingsbox -->|"UpdateSavingsBox"| evt_goals_savingsbox_updated
  evt_goals_savingsbox_updated --> agg_daily_limit_dailylimit
  agg_goals_savingsbox -->|"CloseSavingsBox"| evt_goals_savingsbox_closed
  evt_goals_savingsbox_closed --> agg_daily_limit_dailylimit
  evt_goals_savingsbox_closed --> agg_avatar_avatar
  evt_goals_savingsbox_closed --> agg_goals_savingsgroup
  agg_goals_savingsbox -->|"RecordSavingsBoxYield"| evt_goals_savingsbox_balance_updated
  agg_goals_savingsbox --> evt_goals_savingsbox_contribution_missed
  evt_goals_savingsbox_contribution_missed --> agg_avatar_avatar
  agg_goals_fixedbill -->|"RegisterFixedBill"| evt_goals_fixedbill_registered
  evt_goals_fixedbill_registered --> agg_daily_limit_dailylimit
  agg_goals_fixedbill --> evt_goals_fixedbill_paid
  evt_goals_fixedbill_paid --> agg_daily_limit_dailylimit
  evt_goals_fixedbill_paid --> agg_avatar_avatar
  agg_goals_fixedbill -->|"UpdateFixedBill"| evt_goals_fixedbill_updated
  evt_goals_fixedbill_updated --> agg_daily_limit_dailylimit
  agg_goals_fixedbill -->|"RemoveFixedBill"| evt_goals_fixedbill_removed
  evt_goals_fixedbill_removed --> agg_daily_limit_dailylimit
  evt_goals_fixedbill_removed --> agg_avatar_avatar
  agg_goals_fixedbill --> evt_goals_fixedbill_overdue
  evt_goals_fixedbill_overdue --> agg_avatar_avatar
  agg_goals_savingsgroup -->|"CreateSavingsGroup"| evt_goals_savingsgroup_created
  agg_goals_savingsgroup --> evt_goals_savingsgroup_movement_detected
  agg_goals_savingsgroup -->|"AssignGroupMovement"| evt_goals_savingsgroup_movement_assigned
  evt_goals_savingsgroup_movement_assigned --> agg_goals_savingsbox
  agg_goals_savingsgroup -->|"SplitGroupMovement"| evt_goals_savingsgroup_movement_split
  agg_goals_savingsgroup --> evt_goals_savingsgroup_movement_returned
  agg_goals_savingsgroup --> evt_goals_savingsgroup_shared
  evt_goals_savingsgroup_shared --> agg_goals_savingsbox
  agg_goals_savingsgroup -->|"MoveGroupShare"| evt_goals_savingsgroup_share_moved
  evt_goals_savingsgroup_share_moved --> agg_goals_savingsbox
  agg_goals_savingsgroup -->|"RemoveSavingsGroup"| evt_goals_savingsgroup_removed
  evt_goals_savingsgroup_removed --> agg_goals_savingsbox
  agg_wealth_retirement_wealth --> evt_wealth_retirement_wealth_consolidated
  agg_wealth_retirement_retirementplan -->|"AnswerQuestionnaire"| evt_wealth_retirement_retirementplan_generated
  agg_ai_advisor_analysisrequest -->|"RequestAnalysis"| evt_ai_advisor_analysisrequest_requested
  agg_ai_advisor_analysisrequest -->|"RecordAnalysisAnswer"| evt_ai_advisor_analysisrequest_answered
  agg_ai_advisor_conversation -->|"AskQuestion"| evt_ai_advisor_conversation_questionanswered
```

## Eventos

| Evento | Levantado por | Comando | Descrição | Consumidores |
| --- | --- | --- | --- | --- |
| CredentialConfigured | Credential (Credentials) | `ConfigureCredential` | O usuário configurou pela interface a credencial do Open Finance, guardada só no Keychain ou Credential Manager. Ingestion obtém o segredo chamando a operação GetSecret do serviço de Credentials quando precisa, sem consumer. | — |
| AccountBalanceUpdated | Account (Ingestion) | `SyncOpenFinance` | A sincronização com o Open Finance trouxe a conta e atualizou o saldo. DailyLimit reage atualizando o saldo-base do mês, só das contas correntes, e recalculando o limite (DailyLimitCalculated). | DailyLimit |
| CardFetched | Card (Ingestion) | `SyncOpenFinance` | A sincronização com o Open Finance trouxe o cartão e a sua fatura em aberto. DailyLimit reage descontando a fatura do saldo-base e recalculando o limite. As transações feitas no cartão o referenciam por identidade em TransactionImported. | DailyLimit |
| CardBillsUpdated | Card (Ingestion) | `SyncOpenFinance` | As faturas de um cartão com BillingCycle mudaram, depois de uma sincronização ou de o usuário informar as datas. Leva quanto vence em cada data. DailyLimit reage separando o que vence neste mês do que vence depois e recalculando o limite. | DailyLimit |
| TransactionImported | Transaction (Ingestion) | `SyncOpenFinance` | A busca no Open Finance trouxe uma transação cujo hash (data + valor + descrição) ainda não existia; a transferência interna fica marcada e não conta como despesa, e o saque em dinheiro vai para a carteira. DailyLimit reduz o limite do dia, SpendingCategory atualiza o histórico, FixedBill reconhece o pagamento de uma conta fixa e SavingsBox reconhece a transferência de aporte; Goals também percebe padrões para sugerir contas fixas ao usuário. Quando a fonte informa, o evento leva o nome de quem pagou (numa entrada) ou de quem recebeu (numa saída). Numa compra no cartão, leva o cartão e diz se ela já estava nas parcelas futuras publicadas, que o limite já reservava. | DailyLimit, SpendingCategory, FixedBill, SavingsBox |
| TransactionReclassified | Transaction (Ingestion) | `CorrectInternalTransfer` | A marca de transferência interna de uma transação foi corrigida, hoje quando a sincronização encontra o par dela. O evento leva data, valor e categoria, para os consumidores não guardarem cópias. DailyLimit e SpendingCategory passam a contá-la ou deixam de contá-la como gasto. | DailyLimit, SpendingCategory |
| CounterpartyIdentified | Transaction (Ingestion) | `SyncOpenFinance` | A sincronização passou a trazer o nome da contraparte de uma transação já importada que ainda não o tinha. O evento leva a versão mais nova da transação. DailyLimit tenta reconhecer com ele uma receita esperada pendente, sem lançar gasto. | DailyLimit |
| TransactionDateCorrected | Transaction (Ingestion) | `SyncOpenFinance` | A sincronização corrigiu o dia de uma transação já importada, gravada com o dia em UTC em vez do dia em São Paulo. O evento leva a versão mais nova da transação e o dia anterior. DailyLimit tira do gasto de hoje a compra que era de outro dia, ou passa a contá-la hoje, e SpendingCategory passa o gasto para o mês certo. | DailyLimit, SpendingCategory |
| CategoryChanged | Transaction (Ingestion) | `ChangeCategory` | O usuário trocou a categoria de um gasto da conta ou do cartão por outra que já existe. O evento leva a data, o valor gasto e as duas categorias. SpendingCategory tira o gasto da categoria antiga e o põe na nova; DailyLimit não reage, porque o valor gasto é o mesmo. | SpendingCategory |
| CashExpenseRecorded | CashExpense (Ingestion) | `RecordCashExpense` | O usuário registrou à mão um gasto em dinheiro físico, sem deduplicação. DailyLimit reduz o limite do dia e SpendingCategory atualiza o histórico da categoria. | DailyLimit, SpendingCategory |
| CategoryChanged | CashExpense (Ingestion) | `ChangeCategory` | O usuário trocou a categoria de um gasto em dinheiro por outra que já existe. O evento leva a data, o valor gasto e as duas categorias. SpendingCategory tira o gasto da categoria antiga e o põe na nova; DailyLimit não reage, porque o valor gasto é o mesmo. | SpendingCategory |
| InvestmentPositionUpdated | InvestmentPosition (Ingestion) | `SyncOpenFinance` | A sincronização com o Open Finance trouxe uma posição de investimento ou de ação, com o valor aplicado e a classe (AssetClass) quando o banco os informa; sai também quando só um deles muda. Wealth reage consolidando a posição no patrimônio (WealthConsolidated), e o SavingsGroup com o mesmo nome reage dividindo a mudança entre as caixinhas. | Wealth, SavingsGroup |
| DailyLimitCalculated | DailyLimit (Daily Limit) | — | O limite de cada dia restante foi calculado como (Saldo + Receitas a receber − Contas Fixas a pagar − Aportes a fazer) / Dias Restantes, de forma automática, na virada do dia (causado pelo tempo) e sempre que mudam os valores-base. Avatar reage marcando se o limite de hoje está cumprido. O próprio DailyLimit segue com ExpenseDeducted a cada gasto. | Avatar |
| ExpenseDeducted | DailyLimit (Daily Limit) | — | Em reação a TransactionImported, TransactionReclassified, TransactionDateCorrected ou CashExpenseRecorded, o gasto reduziu o limite do dia no seu valor. Avatar reage atualizando o cumprimento do limite do dia e o seu estado; se o gasto passou do limite, o próprio DailyLimit segue com ExcessDiluted. | Avatar |
| ExcessDiluted | DailyLimit (Daily Limit) | — | Depois de ExpenseDeducted com gasto acima do limite, o excesso foi diluído nos dias restantes, reduzindo o limite de cada um. O Avatar não precisa dele: o ExpenseDeducted do mesmo gasto já traz o dia. | — |
| SpendingDeviationDetected | SpendingCategory (Daily Limit) | — | Ao atualizar o histórico com um gasto, a categoria passou 20% da média móvel dos 3 meses anteriores e o desvio foi detectado. O processo termina aqui, com o desvio registrado para o usuário ver. | — |
| BillCeilingSet | BillCeiling (Daily Limit) | `SetBillCeiling` | O teto de uma fatura foi aberto pelo app ou mudado pelo usuário. O processo termina aqui. | — |
| BillCeilingExceeded | BillCeiling (Daily Limit) | — | As compras da fatura passaram do teto. O processo termina aqui, com o aviso na tela. | — |
| SavingsBoxCreated | SavingsBox (Goals) | `CreateSavingsBox` | O usuário criou uma caixinha com meta e prazo, e o aporte mensal foi determinado. DailyLimit reage descontando o aporte a fazer no mês e recalculando o limite. | DailyLimit |
| ContributionRecorded | SavingsBox (Goals) | — | Em reação a TransactionImported, a caixinha reconheceu a transferência de aporte do mês. DailyLimit deixa de descontar esse aporte a fazer e Avatar atualiza o cumprimento das metas do mês. | DailyLimit, Avatar |
| MonthlyContributionRecalculated | SavingsBox (Goals) | — | Na virada do mês, o aporte mensal foi recalculado como (meta − valor guardado) / meses restantes até o prazo (quem causa é o tempo), ou passou a zero porque a caixinha concluiu no meio do mês (§59). DailyLimit reage descontando o novo aporte a fazer e recalculando o limite (DailyLimitCalculated). | DailyLimit |
| SavingsBoxUpdated | SavingsBox (Goals) | `UpdateSavingsBox` | O usuário editou a caixinha, e o aporte do mês foi recalculado sobre o valor guardado no começo do mês. DailyLimit reage descontando o novo aporte a fazer. | DailyLimit |
| SavingsBoxClosed | SavingsBox (Goals) | `CloseSavingsBox` | O usuário encerrou a caixinha; ela não é apagada e não reage mais a transações. DailyLimit deixa de descontar o aporte, Avatar tira a pendência dela, e o SavingsGroup que ela seguia passa a parte dela para fora das caixinhas. | DailyLimit, Avatar, SavingsGroup |
| SavingsBoxBalanceUpdated | SavingsBox (Goals) | `RecordSavingsBoxYield` | O valor guardado mudou por rendimento, resgate ou movimento do grupo do banco. Não muda o aporte do mês nem o limite; o processo termina aqui. | — |
| ContributionMissed | SavingsBox (Goals) | — | Passou o dia do aporte do mês sem que o aporte fosse reconhecido; quem causa é o tempo. Avatar reage marcando a meta do mês como não cumprida. | Avatar |
| FixedBillRegistered | FixedBill (Goals) | `RegisterFixedBill` | O usuário cadastrou uma conta fixa, por conta própria ou a partir de uma sugestão do app baseada em padrões das transações. DailyLimit reage descontando a conta a pagar no mês e recalculando o limite (DailyLimitCalculated). A própria FixedBill segue procurando o pagamento do mês já importado, e pode levantar FixedBillPaid. | DailyLimit |
| FixedBillPaid | FixedBill (Goals) | — | Em reação a TransactionImported, a conta fixa ficou paga no mês ao reconhecer a transação do pagamento. DailyLimit deixa de descontá-la como a pagar e recalcula o limite (DailyLimitCalculated), e Avatar atualiza o cumprimento das contas do mês. | DailyLimit, Avatar |
| FixedBillUpdated | FixedBill (Goals) | `UpdateFixedBill` | O usuário editou a conta fixa. DailyLimit reage descontando o novo valor a pagar; a própria FixedBill procura de novo o pagamento do mês já importado. | DailyLimit |
| FixedBillRemoved | FixedBill (Goals) | `RemoveFixedBill` | O usuário removeu a conta fixa; ela não é apagada e não reage mais. DailyLimit deixa de descontá-la e Avatar tira a pendência dela. | DailyLimit, Avatar |
| FixedBillOverdue | FixedBill (Goals) | — | Passou o dia do vencimento sem que o pagamento do mês fosse reconhecido; quem causa é o tempo. Avatar reage marcando as contas do mês como não cumpridas. | Avatar |
| SavingsGroupCreated | SavingsGroup (Goals) | `CreateSavingsGroup` | O usuário configurou as caixinhas do banco, informando quanto cada uma tem; o que sobra do total fica fora das caixinhas. | — |
| GroupMovementDetected | SavingsGroup (Goals) | — | Em reação a InvestmentPositionUpdated, o grupo percebeu uma aplicação ou um resgate e o guardou sem caixinha, para o usuário atribuir. | — |
| GroupMovementAssigned | SavingsGroup (Goals) | `AssignGroupMovement` | O usuário atribuiu um movimento a uma caixinha ou ao fora. A caixinha reage contando o movimento e ficando com a parte nova; se recusar, o movimento volta a ficar sem caixinha. | SavingsBox |
| GroupMovementSplit | SavingsGroup (Goals) | `SplitGroupMovement` | O usuário dividiu um movimento sem caixinha em partes, cada uma para ser atribuída à sua parte. | — |
| GroupMovementReturned | SavingsGroup (Goals) | — | Em reação a uma caixinha que recusou o movimento atribuído, ele voltou a ficar sem caixinha; o que o grupo segurou volta. | — |
| SavingsGroupShared | SavingsGroup (Goals) | — | As partes das caixinhas mudaram, por rendimento, criação ou atribuição. Cada caixinha do grupo reage ficando com o valor da sua parte, sem contar como aporte. | SavingsBox |
| GroupShareMoved | SavingsGroup (Goals) | `MoveGroupShare` | O usuário moveu um valor entre o fora e uma caixinha. A caixinha reage ficando com a parte nova como numa edição, sem aporte nem rendimento; se recusar, a parte dela volta ao fora. | SavingsBox |
| SavingsGroupRemoved | SavingsGroup (Goals) | `RemoveSavingsGroup` | O usuário desligou o grupo do banco. Cada caixinha do evento que ainda segue o grupo reage voltando a ser manual, com o valor guardado de hoje. | SavingsBox |
| WealthConsolidated | Wealth (Wealth and Retirement) | — | Em reação a InvestmentPositionUpdated, o patrimônio foi consolidado com o total igual à soma das posições. On-Demand AI o lê quando o usuário pede uma análise, sem reagir ao evento. | — |
| RetirementPlanGenerated | RetirementPlan (Wealth and Retirement) | `AnswerQuestionnaire` | O usuário respondeu o questionário, com a taxa de retirada, e o plano de aposentadoria foi gerado por juros compostos e taxa de retirada. On-Demand AI o lê quando o usuário pede uma análise, sem reagir ao evento. | — |
| AnalysisRequested | AnalysisRequest (On-Demand AI) | `RequestAnalysis` | O usuário clicou para pedir uma análise de planos de longo prazo, sugestão de orçamento de caixinhas ou pesquisa sobre ações. O app montou o texto só com dados agregados e anonimizados, para o usuário conferir e levar ao Claude; o próprio AnalysisRequest segue com AnalysisAnswered quando o usuário cola a resposta. | — |
| AnalysisAnswered | AnalysisRequest (On-Demand AI) | `RecordAnalysisAnswer` | Depois de AnalysisRequested, o usuário colou a resposta do Claude e ela foi guardada; ela volta ao usuário sem alterar as caixinhas. | — |
| QuestionAnswered | Conversation (On-Demand AI) | `AskQuestion` | O usuário enviou uma pergunta, o Claude respondeu e as duas foram guardadas. O evento não leva o texto. | — |
