# Wealth and Retirement — Aggregates

### Wealth

Wealth agrupa as posições consolidadas e o total porque o patrimônio só é válido em relação às posições que o compõem. As posições chegam de Ingestion, e Wealth reage a elas por consistência eventual; On-Demand AI o lê como conformista quando o usuário pede.

- **Entidade Raiz**: Wealth
- **Fronteira de consistência**: As posições de investimento e de ações consolidadas e o total do patrimônio são mantidos consistentes na mesma transação.

**Invariantes**:
- O patrimônio consolidado é a soma do valor das posições de investimento e de ações consolidadas.

### RetirementPlan

RetirementPlan agrupa o questionário e o plano porque o plano só é válido em relação às respostas que o geraram, entre elas a taxa de retirada, e tem ciclo de vida próprio, separado do patrimônio.

- **Entidade Raiz**: RetirementPlan
- **Fronteira de consistência**: As respostas do questionário, incluindo a taxa de retirada, e o plano de aposentadoria calculado a partir delas são mantidos consistentes na mesma transação.

**Invariantes**:
- O plano de aposentadoria é calculado a partir das respostas do questionário, com juros compostos e taxa de retirada.
- A taxa de retirada usada no cálculo é a informada pelo usuário no questionário.

**Comandos**:
- `AnswerQuestionnaire` levanta RetirementPlanGenerated
