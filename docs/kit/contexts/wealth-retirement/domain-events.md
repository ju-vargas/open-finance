# Wealth and Retirement — Domain Events

## Wealth

#### WealthConsolidated

Em reação a InvestmentPositionUpdated, o patrimônio foi consolidado com o total igual à soma das posições. On-Demand AI o lê quando o usuário pede uma análise, sem reagir ao evento.

**Payload**:
- `wealthId: WealthId`
- `occurredOn: DateTime`
- `total: Money`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

## RetirementPlan

#### RetirementPlanGenerated

**Comando**: `AnswerQuestionnaire`

O usuário respondeu o questionário, com a taxa de retirada, e o plano de aposentadoria foi gerado por juros compostos e taxa de retirada. On-Demand AI o lê quando o usuário pede uma análise, sem reagir ao evento.

**Payload**:
- `retirementPlanId: RetirementPlanId`
- `occurredOn: DateTime`
- `result: RetirementProjection`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

## Reage a

### Wealth

- InvestmentPositionUpdated, levantado por InvestmentPosition (Ingestion)
