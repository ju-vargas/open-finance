# Daily Limit — Domain Events

## DailyLimit

#### DailyLimitCalculated

O limite de cada dia restante foi calculado como (Saldo + Receitas a receber − Contas Fixas a pagar − Aportes a fazer) / Dias Restantes, de forma automática, na virada do dia (causado pelo tempo) e sempre que mudam os valores-base. Avatar reage marcando se o limite de hoje está cumprido. O próprio DailyLimit segue com ExpenseDeducted a cada gasto.

**Payload**:
- `dailyLimitId: DailyLimitId`
- `occurredOn: DateTime`
- `days: List<DayLimit>`
- `remainingDays: int`

**Consumidores**:
- Avatar

#### ExpenseDeducted

Em reação a TransactionImported, TransactionReclassified, TransactionDateCorrected ou CashExpenseRecorded, o gasto reduziu o limite do dia no seu valor. Avatar reage atualizando o cumprimento do limite do dia e o seu estado; se o gasto passou do limite, o próprio DailyLimit segue com ExcessDiluted.

**Payload**:
- `dailyLimitId: DailyLimitId`
- `occurredOn: DateTime`
- `date: Date`
- `limit: Money`
- `spent: Money`

**Consumidores**:
- Avatar

#### ExcessDiluted

Depois de ExpenseDeducted com gasto acima do limite, o excesso foi diluído nos dias restantes, reduzindo o limite de cada um. O Avatar não precisa dele: o ExpenseDeducted do mesmo gasto já traz o dia.

**Payload**:
- `dailyLimitId: DailyLimitId`
- `occurredOn: DateTime`
- `days: List<DayLimit>`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

## SpendingCategory

#### SpendingDeviationDetected

Ao atualizar o histórico com um gasto, a categoria passou 20% da média móvel dos 3 meses anteriores e o desvio foi detectado. O processo termina aqui, com o desvio registrado para o usuário ver.

**Payload**:
- `spendingCategoryId: SpendingCategoryId`
- `occurredOn: DateTime`
- `name: string`
- `spent: Money`
- `average: Money`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

## BillCeiling

#### BillCeilingSet

**Comando**: `SetBillCeiling`

O teto de uma fatura foi aberto pelo app ou mudado pelo usuário. O processo termina aqui.

**Payload**:
- `cardId: CardId`
- `closing: Date`
- `occurredOn: DateTime`
- `amount: Money`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### BillCeilingExceeded

As compras da fatura passaram do teto. O processo termina aqui, com o aviso na tela.

**Payload**:
- `cardId: CardId`
- `closing: Date`
- `occurredOn: DateTime`
- `amount: Money`
- `committed: Money`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

## Reage a

### DailyLimit

- AccountBalanceUpdated, levantado por Account (Ingestion)
- CardFetched, levantado por Card (Ingestion)
- CardBillsUpdated, levantado por Card (Ingestion)
- TransactionImported, levantado por Transaction (Ingestion)
- TransactionReclassified, levantado por Transaction (Ingestion)
- CounterpartyIdentified, levantado por Transaction (Ingestion)
- TransactionDateCorrected, levantado por Transaction (Ingestion)
- CashExpenseRecorded, levantado por CashExpense (Ingestion)
- SavingsBoxCreated, levantado por SavingsBox (Goals)
- ContributionRecorded, levantado por SavingsBox (Goals)
- MonthlyContributionRecalculated, levantado por SavingsBox (Goals)
- SavingsBoxUpdated, levantado por SavingsBox (Goals)
- SavingsBoxClosed, levantado por SavingsBox (Goals)
- FixedBillRegistered, levantado por FixedBill (Goals)
- FixedBillPaid, levantado por FixedBill (Goals)
- FixedBillUpdated, levantado por FixedBill (Goals)
- FixedBillRemoved, levantado por FixedBill (Goals)

### SpendingCategory

- TransactionImported, levantado por Transaction (Ingestion)
- TransactionReclassified, levantado por Transaction (Ingestion)
- TransactionDateCorrected, levantado por Transaction (Ingestion)
- CategoryChanged, levantado por Transaction (Ingestion)
- CashExpenseRecorded, levantado por CashExpense (Ingestion)
- CategoryChanged, levantado por CashExpense (Ingestion)
