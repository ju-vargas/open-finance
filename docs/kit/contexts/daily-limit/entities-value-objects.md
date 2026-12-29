# Daily Limit — Entidades e Value Objects

## DailyLimit

#### DailyLimit (raiz) — Entidade

Raiz do Aggregate; guarda os valores-base do mês ainda por ocorrer e o limite de cada dia restante, calculado como (Saldo + Receitas a receber − Contas Fixas a pagar − Aportes a fazer) / Dias Restantes, diluindo o excesso de um dia nos seguintes. Guarda também o último limite de cada dia do mês que já passou. Faz a mesma conta até a véspera de cada receita e, com as datas de algum cartão, por todo o mês que vem, e usa o menor resultado.

- **Identidade**: DailyLimitId

**Atributos**:
- `id: DailyLimitId`
- `month: YearMonth`
- `balance: Money`
- `openBills: Money`
- `wallet: Money`
- `expectedIncomes: List<ExpectedIncome>`
- `pendingIncome: Money`
- `pendingFixedBills: Money`
- `pendingGoalContributions: Money`
- `remainingDays: int`
- `days: List<DayLimit>`
- `closedDays: Map<Date, Money>`
- `cardBills: Map<CardId, DatedBill[]>`

#### DayLimit — Value Object

Limite de um dia e o gasto nele; cada gasto reduz o limite do dia no seu valor, e é substituído por inteiro quando muda.

**Atributos**:
- `date: Date`
- `limit: Money`
- `spent: Money`

#### ExpectedIncome — Value Object

Receita esperada no mês, como o salário. Entra no cálculo até ser recebida, reconhecida pela palavra-chave no depósito do mês.

**Atributos**:
- `description: string`
- `amount: Money`
- `day: int`
- `matchKeyword: string`
- `received: boolean`

#### Money — Value Object

Quantia monetária imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

#### DatedBill — Value Object

O que o limite desconta de um cartão numa data de vencimento.

**Atributos**:
- `due: Date`
- `owed: Money`
- `installments: Money`
- `isOpen: boolean`

#### CardBudget — Value Object

Quanto cabe em cada fatura do cartão sem pesar nos meses seguintes: as receitas que se repetem menos as contas fixas, os aportes e o gasto médio fora do cartão. Calculado na leitura.

**Atributos**:
- `income: Money`
- `fixedBills: Money`
- `goalContributions: Money`
- `offCard: Money`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate DailyLimit, no Bounded Context Daily Limit (Core)
  accDescr {
    DailyLimit é o Aggregate Root.
    DailyLimit contém DayLimit (Value Object), ExpectedIncome (Value Object), Money (Value Object), DatedBill (Value Object) e CardBudget (Value Object).
  }
  class ent_daily_limit_dailylimit_dailylimit["DailyLimit"] {
    <<Aggregate Root>>
    id: DailyLimitId
    month: YearMonth
    balance: Money
    openBills: Money
    wallet: Money
    expectedIncomes: List~ExpectedIncome~
    pendingIncome: Money
    pendingFixedBills: Money
    pendingGoalContributions: Money
    remainingDays: int
    days: List~DayLimit~
    closedDays: Map~Date, Money~
    cardBills: Map~CardId, DatedBill[]~
  }
  class vo_daily_limit_dailylimit_daylimit["DayLimit"] {
    <<Value Object>>
    date: Date
    limit: Money
    spent: Money
  }
  class vo_daily_limit_dailylimit_expectedincome["ExpectedIncome"] {
    <<Value Object>>
    description: string
    amount: Money
    day: int
    matchKeyword: string
    received: boolean
  }
  class vo_daily_limit_dailylimit_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  class vo_daily_limit_dailylimit_dated_bill["DatedBill"] {
    <<Value Object>>
    due: Date
    owed: Money
    installments: Money
    isOpen: boolean
  }
  class vo_daily_limit_dailylimit_card_budget["CardBudget"] {
    <<Value Object>>
    income: Money
    fixedBills: Money
    goalContributions: Money
    offCard: Money
  }
  ent_daily_limit_dailylimit_dailylimit *-- vo_daily_limit_dailylimit_daylimit
  ent_daily_limit_dailylimit_dailylimit *-- vo_daily_limit_dailylimit_expectedincome
  ent_daily_limit_dailylimit_dailylimit *-- vo_daily_limit_dailylimit_money
  ent_daily_limit_dailylimit_dailylimit *-- vo_daily_limit_dailylimit_dated_bill
  ent_daily_limit_dailylimit_dailylimit *-- vo_daily_limit_dailylimit_card_budget
```

## SpendingCategory

#### SpendingCategory (raiz) — Entidade

Raiz do Aggregate; mantém o histórico da categoria e a média móvel dos 3 meses anteriores, e detecta desvio quando o gasto passa 20% da média.

- **Identidade**: SpendingCategoryId

**Atributos**:
- `id: SpendingCategoryId`
- `name: string`
- `monthlySpending: List<MonthlySpending>`
- `historicalAverage: Money`
- `deviations: List<Deviation>`

#### MonthlySpending — Value Object

Total gasto na categoria num mês, base da média móvel.

**Atributos**:
- `month: YearMonth`
- `total: Money`

#### Deviation — Value Object

Desvio detectado: gasto da categoria acima de 20% da sua média histórica.

**Atributos**:
- `detectedAt: Date`
- `spent: Money`
- `average: Money`

#### Money — Value Object

Quantia monetária imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate SpendingCategory, no Bounded Context Daily Limit (Core)
  accDescr {
    SpendingCategory é o Aggregate Root.
    SpendingCategory contém MonthlySpending (Value Object), Deviation (Value Object) e Money (Value Object).
  }
  class ent_daily_limit_spendingcategory_spendingcategory["SpendingCategory"] {
    <<Aggregate Root>>
    id: SpendingCategoryId
    name: string
    monthlySpending: List~MonthlySpending~
    historicalAverage: Money
    deviations: List~Deviation~
  }
  class vo_daily_limit_spendingcategory_monthlyspending["MonthlySpending"] {
    <<Value Object>>
    month: YearMonth
    total: Money
  }
  class vo_daily_limit_spendingcategory_deviation["Deviation"] {
    <<Value Object>>
    detectedAt: Date
    spent: Money
    average: Money
  }
  class vo_daily_limit_spendingcategory_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  ent_daily_limit_spendingcategory_spendingcategory *-- vo_daily_limit_spendingcategory_monthlyspending
  ent_daily_limit_spendingcategory_spendingcategory *-- vo_daily_limit_spendingcategory_deviation
  ent_daily_limit_spendingcategory_spendingcategory *-- vo_daily_limit_spendingcategory_money
```

## BillCeiling

#### BillCeiling (raiz) — Entidade

Raiz do Aggregate; guarda o teto, o valor automático e o que já está comprometido na fatura.

- **Identidade**: CardId + closing

**Atributos**:
- `cardId: CardId`
- `closing: Date`
- `openedOn: Date`
- `automatic: Money`
- `amount: Money`
- `starting: Money`
- `committed: Money`

#### CeilingStatus — Value Object

Se as compras estão no ritmo do teto, acima do ritmo ou acima do próprio teto.

**Atributos**:
- `value: Within | AheadOfPace | Exceeded`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate BillCeiling, no Bounded Context Daily Limit (Core)
  accDescr {
    BillCeiling é o Aggregate Root.
    BillCeiling contém CeilingStatus (Value Object).
  }
  class ent_daily_limit_billceiling_billceiling["BillCeiling"] {
    <<Aggregate Root>>
    cardId: CardId
    closing: Date
    openedOn: Date
    automatic: Money
    amount: Money
    starting: Money
    committed: Money
  }
  class vo_daily_limit_billceiling_ceiling_status["CeilingStatus"] {
    <<Value Object>>
    value: Within | AheadOfPace | Exceeded
  }
  ent_daily_limit_billceiling_billceiling *-- vo_daily_limit_billceiling_ceiling_status
```
