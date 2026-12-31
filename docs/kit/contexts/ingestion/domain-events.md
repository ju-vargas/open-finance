# Ingestion — Domain Events

## Account

#### AccountBalanceUpdated

**Comando**: `SyncOpenFinance`

A sincronização com o Open Finance trouxe a conta e atualizou o saldo. DailyLimit reage atualizando o saldo-base do mês, só das contas correntes, e recalculando o limite (DailyLimitCalculated).

**Payload**:
- `accountId: AccountId`
- `occurredOn: DateTime`
- `balance: Money`
- `type: AccountType`

**Consumidores**:
- DailyLimit

## Card

#### CardFetched

**Comando**: `SyncOpenFinance`

A sincronização com o Open Finance trouxe o cartão e a sua fatura em aberto. DailyLimit reage descontando a fatura do saldo-base e recalculando o limite. As transações feitas no cartão o referenciam por identidade em TransactionImported.

**Payload**:
- `cardId: CardId`
- `occurredOn: DateTime`
- `name: string`
- `openBill: Money`

**Consumidores**:
- DailyLimit

#### CardBillsUpdated

**Comando**: `SyncOpenFinance`

As faturas de um cartão com BillingCycle mudaram, depois de uma sincronização ou de o usuário informar as datas. Leva quanto vence em cada data. DailyLimit reage separando o que vence neste mês do que vence depois e recalculando o limite.

**Payload**:
- `cardId: CardId`
- `occurredOn: DateTime`
- `bills: DatedBill[]`

**Consumidores**:
- DailyLimit

## Transaction

#### TransactionImported

**Comando**: `SyncOpenFinance`

A busca no Open Finance trouxe uma transação cujo hash (data + valor + descrição) ainda não existia; a transferência interna fica marcada e não conta como despesa, e o saque em dinheiro vai para a carteira. DailyLimit reduz o limite do dia, SpendingCategory atualiza o histórico, FixedBill reconhece o pagamento de uma conta fixa e SavingsBox reconhece a transferência de aporte; Goals também percebe padrões para sugerir contas fixas ao usuário. Quando a fonte informa, o evento leva o nome de quem pagou (numa entrada) ou de quem recebeu (numa saída). Numa compra no cartão, leva o cartão e diz se ela já estava nas parcelas futuras publicadas, que o limite já reservava.

**Payload**:
- `transactionId: TransactionId`
- `occurredOn: DateTime`
- `date: Date`
- `amount: Money`
- `description: string`
- `category: string`
- `isInternalTransfer: boolean`
- `isCashWithdrawal: boolean`
- `counterpartyName: string`
- `cardId: CardId`
- `wasFutureInstallment: boolean`

**Consumidores**:
- DailyLimit
- SpendingCategory
- FixedBill
- SavingsBox

#### TransactionReclassified

**Comando**: `CorrectInternalTransfer`

A marca de transferência interna de uma transação foi corrigida, hoje quando a sincronização encontra o par dela. O evento leva data, valor e categoria, para os consumidores não guardarem cópias. DailyLimit e SpendingCategory passam a contá-la ou deixam de contá-la como gasto.

**Payload**:
- `transactionId: TransactionId`
- `occurredOn: DateTime`
- `date: Date`
- `amount: Money`
- `category: string`
- `isInternalTransfer: boolean`
- `isCashWithdrawal: boolean`

**Consumidores**:
- DailyLimit
- SpendingCategory

#### CounterpartyIdentified

**Comando**: `SyncOpenFinance`

A sincronização passou a trazer o nome da contraparte de uma transação já importada que ainda não o tinha. O evento leva a versão mais nova da transação. DailyLimit tenta reconhecer com ele uma receita esperada pendente, sem lançar gasto.

**Payload**:
- `transactionId: TransactionId`
- `occurredOn: DateTime`
- `date: Date`
- `amount: Money`
- `description: string`
- `category: string`
- `counterpartyName: string`
- `isInternalTransfer: boolean`
- `isCashWithdrawal: boolean`

**Consumidores**:
- DailyLimit

#### TransactionDateCorrected

**Comando**: `SyncOpenFinance`

A sincronização corrigiu o dia de uma transação já importada, gravada com o dia em UTC em vez do dia em São Paulo. O evento leva a versão mais nova da transação e o dia anterior. DailyLimit tira do gasto de hoje a compra que era de outro dia, ou passa a contá-la hoje, e SpendingCategory passa o gasto para o mês certo.

**Payload**:
- `transactionId: TransactionId`
- `occurredOn: DateTime`
- `previousDate: Date`
- `date: Date`
- `amount: Money`
- `category: string`
- `isInternalTransfer: boolean`
- `isCashWithdrawal: boolean`
- `cardId: CardId`

**Consumidores**:
- DailyLimit
- SpendingCategory

#### CategoryChanged

**Comando**: `ChangeCategory`

O usuário trocou a categoria de um gasto da conta ou do cartão por outra que já existe. O evento leva a data, o valor gasto e as duas categorias. SpendingCategory tira o gasto da categoria antiga e o põe na nova; DailyLimit não reage, porque o valor gasto é o mesmo.

**Payload**:
- `expenseId: ExpenseId`
- `occurredOn: DateTime`
- `date: Date`
- `amount: Money`
- `previousCategory: string`
- `category: string`

**Consumidores**:
- SpendingCategory

## CashExpense

#### CashExpenseRecorded

**Comando**: `RecordCashExpense`

O usuário registrou à mão um gasto em dinheiro físico, sem deduplicação. DailyLimit reduz o limite do dia e SpendingCategory atualiza o histórico da categoria.

**Payload**:
- `cashExpenseId: CashExpenseId`
- `occurredOn: DateTime`
- `date: Date`
- `amount: Money`
- `category: string`

**Consumidores**:
- DailyLimit
- SpendingCategory

#### CategoryChanged

**Comando**: `ChangeCategory`

O usuário trocou a categoria de um gasto em dinheiro por outra que já existe. O evento leva a data, o valor gasto e as duas categorias. SpendingCategory tira o gasto da categoria antiga e o põe na nova; DailyLimit não reage, porque o valor gasto é o mesmo.

**Payload**:
- `expenseId: ExpenseId`
- `occurredOn: DateTime`
- `date: Date`
- `amount: Money`
- `previousCategory: string`
- `category: string`

**Consumidores**:
- SpendingCategory

## InvestmentPosition

#### InvestmentPositionUpdated

**Comando**: `SyncOpenFinance`

A sincronização com o Open Finance trouxe uma posição de investimento ou de ação, com o valor aplicado e a classe (AssetClass) quando o banco os informa; sai também quando só um deles muda. Wealth reage consolidando a posição no patrimônio (WealthConsolidated), e o SavingsGroup com o mesmo nome reage dividindo a mudança entre as caixinhas.

**Payload**:
- `investmentPositionId: InvestmentPositionId`
- `occurredOn: DateTime`
- `assetName: string`
- `ticker: string`
- `value: Money`
- `applied: Money`
- `assetClass: AssetClass`

**Consumidores**:
- Wealth
- SavingsGroup
