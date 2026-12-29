# Goals — Domain Events

## SavingsBox

#### SavingsBoxCreated

**Comando**: `CreateSavingsBox`

O usuário criou uma caixinha com meta e prazo, e o aporte mensal foi determinado. DailyLimit reage descontando o aporte a fazer no mês e recalculando o limite.

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`
- `goal: Money`
- `deadline: Date`
- `monthlyContribution: Money`

**Consumidores**:
- DailyLimit

#### ContributionRecorded

Em reação a TransactionImported, a caixinha reconheceu a transferência de aporte do mês. DailyLimit deixa de descontar esse aporte a fazer e Avatar atualiza o cumprimento das metas do mês.

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`
- `amount: Money`
- `transactionId: TransactionId`
- `month: YearMonth`

**Consumidores**:
- DailyLimit
- Avatar

#### MonthlyContributionRecalculated

Na virada do mês, o aporte mensal foi recalculado como (meta − valor guardado) / meses restantes até o prazo (quem causa é o tempo), ou passou a zero porque a caixinha concluiu no meio do mês (§59). DailyLimit reage descontando o novo aporte a fazer e recalculando o limite (DailyLimitCalculated).

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`
- `monthlyContribution: Money`

**Consumidores**:
- DailyLimit

#### SavingsBoxUpdated

**Comando**: `UpdateSavingsBox`

O usuário editou a caixinha, e o aporte do mês foi recalculado sobre o valor guardado no começo do mês. DailyLimit reage descontando o novo aporte a fazer.

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`
- `monthlyContribution: Money`

**Consumidores**:
- DailyLimit

#### SavingsBoxClosed

**Comando**: `CloseSavingsBox`

O usuário encerrou a caixinha; ela não é apagada e não reage mais a transações. DailyLimit deixa de descontar o aporte, Avatar tira a pendência dela, e o SavingsGroup que ela seguia passa a parte dela para fora das caixinhas.

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`

**Consumidores**:
- DailyLimit
- Avatar
- SavingsGroup

#### SavingsBoxBalanceUpdated

**Comando**: `RecordSavingsBoxYield`

O valor guardado mudou por rendimento, resgate ou movimento do grupo do banco. Não muda o aporte do mês nem o limite; o processo termina aqui.

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`
- `movement: SavingsBoxMovement`
- `savedAmount: Money`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### ContributionMissed

Passou o dia do aporte do mês sem que o aporte fosse reconhecido; quem causa é o tempo. Avatar reage marcando a meta do mês como não cumprida.

**Payload**:
- `savingsBoxId: SavingsBoxId`
- `occurredOn: DateTime`
- `month: YearMonth`

**Consumidores**:
- Avatar

## FixedBill

#### FixedBillRegistered

**Comando**: `RegisterFixedBill`

O usuário cadastrou uma conta fixa, por conta própria ou a partir de uma sugestão do app baseada em padrões das transações. DailyLimit reage descontando a conta a pagar no mês e recalculando o limite (DailyLimitCalculated). A própria FixedBill segue procurando o pagamento do mês já importado, e pode levantar FixedBillPaid.

**Payload**:
- `fixedBillId: FixedBillId`
- `occurredOn: DateTime`
- `amount: Money`
- `dueDay: int`

**Consumidores**:
- DailyLimit

#### FixedBillPaid

Em reação a TransactionImported, a conta fixa ficou paga no mês ao reconhecer a transação do pagamento. DailyLimit deixa de descontá-la como a pagar e recalcula o limite (DailyLimitCalculated), e Avatar atualiza o cumprimento das contas do mês.

**Payload**:
- `fixedBillId: FixedBillId`
- `occurredOn: DateTime`
- `amount: Money`
- `monthStatus: FixedBillStatus`
- `transactionId: TransactionId`

**Consumidores**:
- DailyLimit
- Avatar

#### FixedBillUpdated

**Comando**: `UpdateFixedBill`

O usuário editou a conta fixa. DailyLimit reage descontando o novo valor a pagar; a própria FixedBill procura de novo o pagamento do mês já importado.

**Payload**:
- `fixedBillId: FixedBillId`
- `occurredOn: DateTime`
- `amount: Money`
- `dueDay: int`

**Consumidores**:
- DailyLimit

#### FixedBillRemoved

**Comando**: `RemoveFixedBill`

O usuário removeu a conta fixa; ela não é apagada e não reage mais. DailyLimit deixa de descontá-la e Avatar tira a pendência dela.

**Payload**:
- `fixedBillId: FixedBillId`
- `occurredOn: DateTime`

**Consumidores**:
- DailyLimit
- Avatar

#### FixedBillOverdue

Passou o dia do vencimento sem que o pagamento do mês fosse reconhecido; quem causa é o tempo. Avatar reage marcando as contas do mês como não cumpridas.

**Payload**:
- `fixedBillId: FixedBillId`
- `occurredOn: DateTime`
- `month: YearMonth`

**Consumidores**:
- Avatar

## SavingsGroup

#### SavingsGroupCreated

**Comando**: `CreateSavingsGroup`

O usuário configurou as caixinhas do banco, informando quanto cada uma tem; o que sobra do total fica fora das caixinhas.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### GroupMovementDetected

Em reação a InvestmentPositionUpdated, o grupo percebeu uma aplicação ou um resgate e o guardou sem caixinha, para o usuário atribuir.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `movement: GroupMovement`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### GroupMovementAssigned

**Comando**: `AssignGroupMovement`

O usuário atribuiu um movimento a uma caixinha ou ao fora. A caixinha reage contando o movimento e ficando com a parte nova; se recusar, o movimento volta a ficar sem caixinha.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `movement: GroupMovement`
- `holder: string`
- `assigned: BoxShare`

**Consumidores**:
- SavingsBox

#### GroupMovementSplit

**Comando**: `SplitGroupMovement`

O usuário dividiu um movimento sem caixinha em partes, cada uma para ser atribuída à sua parte.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `number: int`
- `parts: List<GroupMovement>`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### GroupMovementReturned

Em reação a uma caixinha que recusou o movimento atribuído, ele voltou a ficar sem caixinha; o que o grupo segurou volta.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `number: int`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### SavingsGroupShared

As partes das caixinhas mudaram, por rendimento, criação ou atribuição. Cada caixinha do grupo reage ficando com o valor da sua parte, sem contar como aporte.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `version: int`
- `shares: List<BoxShare>`

**Consumidores**:
- SavingsBox

#### GroupShareMoved

**Comando**: `MoveGroupShare`

O usuário moveu um valor entre o fora e uma caixinha. A caixinha reage ficando com a parte nova como numa edição, sem aporte nem rendimento; se recusar, a parte dela volta ao fora.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `from: string`
- `to: string`
- `amount: Money`
- `assigned: BoxShare`

**Consumidores**:
- SavingsBox

#### SavingsGroupRemoved

**Comando**: `RemoveSavingsGroup`

O usuário desligou o grupo do banco. Cada caixinha do evento que ainda segue o grupo reage voltando a ser manual, com o valor guardado de hoje.

**Payload**:
- `savingsGroupId: SavingsGroupId`
- `occurredOn: DateTime`
- `savingsBoxIds: List<SavingsBoxId>`

**Consumidores**:
- SavingsBox

## Reage a

### SavingsBox

- TransactionImported, levantado por Transaction (Ingestion)
- GroupMovementAssigned, levantado por SavingsGroup (Goals)
- SavingsGroupShared, levantado por SavingsGroup (Goals)
- GroupShareMoved, levantado por SavingsGroup (Goals)
- SavingsGroupRemoved, levantado por SavingsGroup (Goals)

### FixedBill

- TransactionImported, levantado por Transaction (Ingestion)

### SavingsGroup

- InvestmentPositionUpdated, levantado por InvestmentPosition (Ingestion)
- SavingsBoxClosed, levantado por SavingsBox (Goals)
