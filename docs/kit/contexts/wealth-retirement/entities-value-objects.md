# Wealth and Retirement — Entidades e Value Objects

## Wealth

#### Wealth (raiz) — Entidade

Raiz do Aggregate; patrimônio consolidado, cujo total é mantido igual à soma do valor das posições.

- **Identidade**: WealthId

**Atributos**:
- `id: WealthId`
- `positions: List<ConsolidatedPosition>`
- `total: Money`

#### ConsolidatedPosition — Value Object

Posição de investimento ou de ação consolidada, referenciando por identidade a posição vinda de Ingestion.

**Atributos**:
- `investmentPositionId: InvestmentPositionId`
- `assetName: string`
- `ticker: string`
- `value: Money`
- `assetClass: AssetClass`

#### Money — Value Object

Quantia monetária imutável. A moeda é um código ISO 4217 de três letras.

**Atributos**:
- `amount: decimal`
- `currency: string`

#### AssetClass — Value Object

Classe da posição consolidada: renda fixa (FixedIncome), ações (Stock), fundos imobiliários (RealEstateFund) ou outros (Other). Ausente enquanto o banco não a informou (§50).

**Atributos**:
- `value: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Wealth, no Bounded Context Wealth and Retirement (Supporting)
  accDescr {
    Wealth é o Aggregate Root.
    Wealth contém ConsolidatedPosition (Value Object), Money (Value Object) e AssetClass (Value Object).
  }
  class ent_wealth_retirement_wealth_wealth["Wealth"] {
    <<Aggregate Root>>
    id: WealthId
    positions: List~ConsolidatedPosition~
    total: Money
  }
  class vo_wealth_retirement_wealth_consolidatedposition["ConsolidatedPosition"] {
    <<Value Object>>
    investmentPositionId: InvestmentPositionId
    assetName: string
    ticker: string
    value: Money
    assetClass: AssetClass
  }
  class vo_wealth_retirement_wealth_money["Money"] {
    <<Value Object>>
    amount: decimal
    currency: string
  }
  class vo_wealth_retirement_wealth_assetclass["AssetClass"] {
    <<Value Object>>
    value: string
  }
  ent_wealth_retirement_wealth_wealth *-- vo_wealth_retirement_wealth_consolidatedposition
  ent_wealth_retirement_wealth_wealth *-- vo_wealth_retirement_wealth_money
  ent_wealth_retirement_wealth_wealth *-- vo_wealth_retirement_wealth_assetclass
```

## RetirementPlan

#### RetirementPlan (raiz) — Entidade

Raiz do Aggregate; plano de aposentadoria calculado a partir das respostas do questionário, com juros compostos e a taxa de retirada informada.

- **Identidade**: RetirementPlanId

**Atributos**:
- `id: RetirementPlanId`
- `questionnaire: Questionnaire`
- `result: RetirementProjection`

#### Questionnaire — Value Object

Respostas do questionário, incluindo a taxa de retirada informada pelo usuário, um percentual entre 0 e 100.

**Atributos**:
- `answers: List<QuestionnaireAnswer>`
- `withdrawalRate: decimal`

#### QuestionnaireAnswer — Value Object

Uma resposta do questionário, definida pela pergunta e pela resposta.

**Atributos**:
- `question: string`
- `answer: string`

#### RetirementProjection — Value Object

Resultado do cálculo de juros compostos e taxa de retirada, substituído por inteiro quando o questionário muda.

**Atributos**:
- `targetAmount: decimal`
- `monthlyWithdrawal: decimal`
- `calculatedAt: DateTime`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate RetirementPlan, no Bounded Context Wealth and Retirement (Supporting)
  accDescr {
    RetirementPlan é o Aggregate Root.
    RetirementPlan contém Questionnaire (Value Object), QuestionnaireAnswer (Value Object) e RetirementProjection (Value Object).
  }
  class ent_wealth_retirement_retirementplan_retirementplan["RetirementPlan"] {
    <<Aggregate Root>>
    id: RetirementPlanId
    questionnaire: Questionnaire
    result: RetirementProjection
  }
  class vo_wealth_retirement_retirementplan_questionnaire["Questionnaire"] {
    <<Value Object>>
    answers: List~QuestionnaireAnswer~
    withdrawalRate: decimal
  }
  class vo_wealth_retirement_retirementplan_questionnaireanswer["QuestionnaireAnswer"] {
    <<Value Object>>
    question: string
    answer: string
  }
  class vo_wealth_retirement_retirementplan_retirementprojection["RetirementProjection"] {
    <<Value Object>>
    targetAmount: decimal
    monthlyWithdrawal: decimal
    calculatedAt: DateTime
  }
  ent_wealth_retirement_retirementplan_retirementplan *-- vo_wealth_retirement_retirementplan_questionnaire
  ent_wealth_retirement_retirementplan_retirementplan *-- vo_wealth_retirement_retirementplan_questionnaireanswer
  ent_wealth_retirement_retirementplan_retirementplan *-- vo_wealth_retirement_retirementplan_retirementprojection
```
