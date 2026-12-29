# Goals — Entidades e Value Objects

## SavingsBox

#### SavingsBox (raiz) — Entidade

Raiz do Aggregate; caixinha com meta e prazo obrigatórios, cujo aporte mensal é (meta − valor guardado) / meses restantes até o prazo, recalculado a cada mês.

- **Identidade**: SavingsBoxId

**Atributos**:
- `id: SavingsBoxId`
- `name: string`
- `goal: Money`
- `deadline: Date`
- `contributionDay: int`
- `matchKeyword: string`
- `savedAmount: Money`
- `monthlyContribution: Money`
- `contributions: List<Contribution>`
- `closed: boolean`
- `savingsGroupId: SavingsGroupId`

#### Contribution — Value Object

Aporte registrado ao reconhecer a transferência correspondente nas transações do Open Finance.

**Atributos**:
- `month: YearMonth`
- `amount: Money`
- `transactionId: TransactionId`

#### SavingsBoxMovement — Value Object

Movimento que muda o valor guardado sem ser aporte: rendimento, resgate ou movimento atribuído pelo grupo do banco.

**Atributos**:
- `kind: string`
- `amount: Money`
- `date: Date`

#### Money — Value Object

Quantia monetária imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate SavingsBox, no Bounded Context Goals (Supporting)
  accDescr {
    SavingsBox é o Aggregate Root.
    SavingsBox contém Contribution (Value Object), SavingsBoxMovement (Value Object) e Money (Value Object).
  }
  class ent_goals_savingsbox_savingsbox["SavingsBox"] {
    <<Aggregate Root>>
    id: SavingsBoxId
    name: string
    goal: Money
    deadline: Date
    contributionDay: int
    matchKeyword: string
    savedAmount: Money
    monthlyContribution: Money
    contributions: List~Contribution~
    closed: boolean
    savingsGroupId: SavingsGroupId
  }
  class vo_goals_savingsbox_contribution["Contribution"] {
    <<Value Object>>
    month: YearMonth
    amount: Money
    transactionId: TransactionId
  }
  class vo_goals_savingsbox_savingsboxmovement["SavingsBoxMovement"] {
    <<Value Object>>
    kind: string
    amount: Money
    date: Date
  }
  class vo_goals_savingsbox_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  ent_goals_savingsbox_savingsbox *-- vo_goals_savingsbox_contribution
  ent_goals_savingsbox_savingsbox *-- vo_goals_savingsbox_savingsboxmovement
  ent_goals_savingsbox_savingsbox *-- vo_goals_savingsbox_money
```

## FixedBill

#### FixedBill (raiz) — Entidade

Raiz do Aggregate; conta fixa que só existe pelo cadastro do usuário (a sugestão do app não a cria), com a situação no mês.

- **Identidade**: FixedBillId

**Atributos**:
- `id: FixedBillId`
- `description: string`
- `amount: Money`
- `dueDay: int`
- `matchKeyword: string`
- `monthStatus: FixedBillStatus`
- `removed: boolean`

#### FixedBillStatus — Value Object

Situação da conta no mês: a pagar ou paga, passando a paga ao reconhecer a transação do pagamento vinda do Open Finance.

**Atributos**:
- `month: YearMonth`
- `value: string`

#### Money — Value Object

Quantia monetária imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate FixedBill, no Bounded Context Goals (Supporting)
  accDescr {
    FixedBill é o Aggregate Root.
    FixedBill contém FixedBillStatus (Value Object) e Money (Value Object).
  }
  class ent_goals_fixedbill_fixedbill["FixedBill"] {
    <<Aggregate Root>>
    id: FixedBillId
    description: string
    amount: Money
    dueDay: int
    matchKeyword: string
    monthStatus: FixedBillStatus
    removed: boolean
  }
  class vo_goals_fixedbill_fixedbillstatus["FixedBillStatus"] {
    <<Value Object>>
    month: YearMonth
    value: string
  }
  class vo_goals_fixedbill_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  ent_goals_fixedbill_fixedbill *-- vo_goals_fixedbill_fixedbillstatus
  ent_goals_fixedbill_fixedbill *-- vo_goals_fixedbill_money
```

## SavingsGroup

#### SavingsGroup (raiz) — Entidade

Raiz do Aggregate; o id é o nome do investimento normalizado (o nome com mais de 100 caracteres vira o começo dele mais uma impressão digital, §46). Guarda as posições do grupo, a parte de cada caixinha, a parte fora e os movimentos sem caixinha.

- **Identidade**: SavingsGroupId

**Atributos**:
- `id: SavingsGroupId`
- `positions: List<InvestmentPositionId>`
- `shares: List<BoxShare>`
- `outside: Money`
- `pending: List<GroupMovement>`

#### BoxShare — Value Object

Quanto do total do grupo é de uma caixinha, referenciada por identidade.

**Atributos**:
- `savingsBoxId: SavingsBoxId`
- `amount: Money`

#### GroupMovement — Value Object

Aplicação ou resgate percebido nas posições, com número crescente no grupo, à espera de ser atribuído.

**Atributos**:
- `number: int`
- `kind: string`
- `amount: Money`
- `date: Date`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate SavingsGroup, no Bounded Context Goals (Supporting)
  accDescr {
    SavingsGroup é o Aggregate Root.
    SavingsGroup contém BoxShare (Value Object) e GroupMovement (Value Object).
  }
  class ent_goals_savingsgroup_savingsgroup["SavingsGroup"] {
    <<Aggregate Root>>
    id: SavingsGroupId
    positions: List~InvestmentPositionId~
    shares: List~BoxShare~
    outside: Money
    pending: List~GroupMovement~
  }
  class vo_goals_savingsgroup_boxshare["BoxShare"] {
    <<Value Object>>
    savingsBoxId: SavingsBoxId
    amount: Money
  }
  class vo_goals_savingsgroup_groupmovement["GroupMovement"] {
    <<Value Object>>
    number: int
    kind: string
    amount: Money
    date: Date
  }
  ent_goals_savingsgroup_savingsgroup *-- vo_goals_savingsgroup_boxshare
  ent_goals_savingsgroup_savingsgroup *-- vo_goals_savingsgroup_groupmovement
```
