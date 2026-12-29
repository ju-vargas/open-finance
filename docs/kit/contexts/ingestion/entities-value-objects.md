# Ingestion — Entidades e Value Objects

## Account

#### Account (raiz) — Entidade

Raiz do Aggregate; conta trazida do Open Finance com o seu saldo, atualizada a cada busca.

- **Identidade**: AccountId

**Atributos**:
- `id: AccountId`
- `name: string`
- `type: AccountType`
- `balance: Money`

#### Money — Value Object

Quantia monetária imutável, definida por valor e moeda. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

#### AccountType — Value Object

Tipo da conta: corrente, que entra no saldo do limite diário, ou outra, como poupança e caixinha do banco, que não entra.

**Atributos**:
- `value: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Account, no Bounded Context Ingestion (Supporting)
  accDescr {
    Account é o Aggregate Root.
    Account contém Money (Value Object) e AccountType (Value Object).
  }
  class ent_ingestion_account_account["Account"] {
    <<Aggregate Root>>
    id: AccountId
    name: string
    type: AccountType
    balance: Money
  }
  class vo_ingestion_account_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  class vo_ingestion_account_accounttype["AccountType"] {
    <<Value Object>>
    value: string
  }
  ent_ingestion_account_account *-- vo_ingestion_account_money
  ent_ingestion_account_account *-- vo_ingestion_account_accounttype
```

## Card

#### Card (raiz) — Entidade

Raiz do Aggregate; cartão trazido do Open Finance, referenciado por identidade pelas transações feitas nele.

- **Identidade**: CardId

**Atributos**:
- `id: CardId`
- `name: string`
- `openBill: Money`
- `futureInstallments: FutureInstallment[]`
- `billingCycle: BillingCycle`
- `datedBills: DatedBill[]`

#### Money — Value Object

Valor da fatura em aberto, imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

#### FutureInstallment — Value Object

Transação pendente do cartão com data depois de hoje, como a próxima parcela de uma compra. Serve só para mostrar os meses seguintes.

**Atributos**:
- `date: Date`
- `amount: Money`
- `description: string`
- `category: string`

#### BillingCycle — Value Object

Dias em que a fatura do cartão fecha e vence, informados pelo usuário. São diferentes e vão de 1 a 31; num mês mais curto, vale o último dia. A compra feita no dia do fechamento já é da fatura seguinte. Com ele, a fatura em aberto é separada em aberta, fechada e próximas.

**Atributos**:
- `closingDay: number`
- `dueDay: number`

#### DatedBill — Value Object

O que vence de um cartão numa data: a parte devida da fatura em aberto e as parcelas futuras que ainda entram nela. Uma delas é a que recebe as compras de hoje.

**Atributos**:
- `due: Date`
- `owed: Money`
- `installments: Money`
- `isOpen: boolean`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Card, no Bounded Context Ingestion (Supporting)
  accDescr {
    Card é o Aggregate Root.
    Card contém Money (Value Object), FutureInstallment (Value Object), BillingCycle (Value Object) e DatedBill (Value Object).
  }
  class ent_ingestion_card_card["Card"] {
    <<Aggregate Root>>
    id: CardId
    name: string
    openBill: Money
    futureInstallments: FutureInstallment[]
    billingCycle: BillingCycle
    datedBills: DatedBill[]
  }
  class vo_ingestion_card_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  class vo_ingestion_card_future_installment["FutureInstallment"] {
    <<Value Object>>
    date: Date
    amount: Money
    description: string
    category: string
  }
  class vo_ingestion_card_billing_cycle["BillingCycle"] {
    <<Value Object>>
    closingDay: number
    dueDay: number
  }
  class vo_ingestion_card_dated_bill["DatedBill"] {
    <<Value Object>>
    due: Date
    owed: Money
    installments: Money
    isOpen: boolean
  }
  ent_ingestion_card_card *-- vo_ingestion_card_money
  ent_ingestion_card_card *-- vo_ingestion_card_future_installment
  ent_ingestion_card_card *-- vo_ingestion_card_billing_cycle
  ent_ingestion_card_card *-- vo_ingestion_card_dated_bill
```

## Transaction

#### Transaction (raiz) — Entidade

Raiz do Aggregate; transação bruta do Open Finance, ligada a uma conta ou a um cartão por identidade, com o hash de deduplicação e a marca de transferência interna, que a tira do cálculo de despesa.

- **Identidade**: TransactionId

**Atributos**:
- `id: TransactionId`
- `accountId: AccountId`
- `cardId: CardId`
- `date: Date`
- `amount: Money`
- `description: string`
- `category: string`
- `hash: TransactionHash`
- `isInternalTransfer: boolean`
- `isCashWithdrawal: boolean`
- `counterpartyIsSelf: boolean`
- `isOneOff: boolean`

#### TransactionHash — Value Object

Hash de deduplicação da transação, formado por data + valor + descrição; duas transações com o mesmo hash são a mesma.

**Atributos**:
- `value: string`

#### Money — Value Object

Valor da transação, imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

#### AccountMovement — Value Object

Por que o dinheiro entrou numa conta ou saiu dela. Calculado na leitura, com as regras da transferência interna.

**Atributos**:
- `value: Income | Spending | CardBillPayment | Investment | CashWithdrawal | OwnTransfer`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Transaction, no Bounded Context Ingestion (Supporting)
  accDescr {
    Transaction é o Aggregate Root.
    Transaction contém TransactionHash (Value Object), Money (Value Object) e AccountMovement (Value Object).
  }
  class ent_ingestion_transaction_transaction["Transaction"] {
    <<Aggregate Root>>
    id: TransactionId
    accountId: AccountId
    cardId: CardId
    date: Date
    amount: Money
    description: string
    category: string
    hash: TransactionHash
    isInternalTransfer: boolean
    isCashWithdrawal: boolean
    counterpartyIsSelf: boolean
    isOneOff: boolean
  }
  class vo_ingestion_transaction_transactionhash["TransactionHash"] {
    <<Value Object>>
    value: string
  }
  class vo_ingestion_transaction_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  class vo_ingestion_transaction_account_movement["AccountMovement"] {
    <<Value Object>>
    value: Income | Spending | CardBillPayment | Investment | CashWithdrawal | OwnTransfer
  }
  ent_ingestion_transaction_transaction *-- vo_ingestion_transaction_transactionhash
  ent_ingestion_transaction_transaction *-- vo_ingestion_transaction_money
  ent_ingestion_transaction_transaction *-- vo_ingestion_transaction_account_movement
```

## CashExpense

#### CashExpense (raiz) — Entidade

Raiz do Aggregate; gasto em dinheiro físico registrado à mão, sem deduplicação por hash: registros iguais são distintos.

- **Identidade**: CashExpenseId

**Atributos**:
- `id: CashExpenseId`
- `date: Date`
- `amount: Money`
- `description: string`
- `category: string`

#### Money — Value Object

Valor do gasto, imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate CashExpense, no Bounded Context Ingestion (Supporting)
  accDescr {
    CashExpense é o Aggregate Root.
    CashExpense contém Money (Value Object).
  }
  class ent_ingestion_cashexpense_cashexpense["CashExpense"] {
    <<Aggregate Root>>
    id: CashExpenseId
    date: Date
    amount: Money
    description: string
    category: string
  }
  class vo_ingestion_cashexpense_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  ent_ingestion_cashexpense_cashexpense *-- vo_ingestion_cashexpense_money
```

## CategoryRule

#### CategoryRule (raiz) — Entidade

Raiz do Aggregate; a identidade é o nome da loja normalizado, sem maiúsculas, acentos nem o número da parcela.

- **Identidade**: CategoryRuleId

**Atributos**:
- `id: CategoryRuleId`
- `name: string`
- `category: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate CategoryRule, no Bounded Context Ingestion (Supporting)
  accDescr {
    CategoryRule é o Aggregate Root.
  }
  class ent_ingestion_categoryrule_categoryrule["CategoryRule"] {
    <<Aggregate Root>>
    id: CategoryRuleId
    name: string
    category: string
  }
```

## InvestmentPosition

#### InvestmentPosition (raiz) — Entidade

Raiz do Aggregate; posição de investimento ou de ação trazida do Open Finance, atualizada a cada busca.

- **Identidade**: InvestmentPositionId

**Atributos**:
- `id: InvestmentPositionId`
- `assetName: string`
- `ticker: string`
- `quantity: decimal`
- `value: Money`
- `applied: Money`
- `assetClass: AssetClass`

#### Money — Value Object

Valor da posição, imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

#### AssetClass — Value Object

Classe da posição como o banco a informa: renda fixa (FixedIncome), ações (Stock), fundos imobiliários (RealEstateFund) ou outros (Other). Ausente quando o banco nunca a informou; nunca é deduzida do nome ou do ticker (§50).

**Atributos**:
- `value: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate InvestmentPosition, no Bounded Context Ingestion (Supporting)
  accDescr {
    InvestmentPosition é o Aggregate Root.
    InvestmentPosition contém Money (Value Object) e AssetClass (Value Object).
  }
  class ent_ingestion_investmentposition_investmentposition["InvestmentPosition"] {
    <<Aggregate Root>>
    id: InvestmentPositionId
    assetName: string
    ticker: string
    quantity: decimal
    value: Money
    applied: Money
    assetClass: AssetClass
  }
  class vo_ingestion_investmentposition_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  class vo_ingestion_investmentposition_assetclass["AssetClass"] {
    <<Value Object>>
    value: string
  }
  ent_ingestion_investmentposition_investmentposition *-- vo_ingestion_investmentposition_money
  ent_ingestion_investmentposition_investmentposition *-- vo_ingestion_investmentposition_assetclass
```
