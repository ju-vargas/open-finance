# On-Demand AI — Entidades e Value Objects

## AnalysisRequest

#### AnalysisRequest (raiz) — Entidade

Raiz do Aggregate; pedido criado só por clique do usuário, que envia ao Claude apenas dados agregados e anonimizados e guarda a resposta.

- **Identidade**: AnalysisRequestId

**Atributos**:
- `id: AnalysisRequestId`
- `type: AnalysisType`
- `requestedAt: DateTime`
- `aggregatedData: string`
- `legend: List<LegendEntry>`
- `response: string`

#### AnalysisType — Value Object

Tipo do pedido: analisar planos de longo prazo, sugerir orçamento de caixinhas ou pesquisar informações sobre ações.

**Atributos**:
- `value: string`

#### LegendEntry — Value Object

Liga um rótulo do texto do pedido, como "Caixinha 1", ao nome real. Fica só no computador e nunca entra no texto.

**Atributos**:
- `label: string`
- `name: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate AnalysisRequest, no Bounded Context On-Demand AI (Generic)
  accDescr {
    AnalysisRequest é o Aggregate Root.
    AnalysisRequest contém AnalysisType (Value Object) e LegendEntry (Value Object).
  }
  class ent_ai_advisor_analysisrequest_analysisrequest["AnalysisRequest"] {
    <<Aggregate Root>>
    id: AnalysisRequestId
    type: AnalysisType
    requestedAt: DateTime
    aggregatedData: string
    legend: List~LegendEntry~
    response: string
  }
  class vo_ai_advisor_analysisrequest_analysistype["AnalysisType"] {
    <<Value Object>>
    value: string
  }
  class vo_ai_advisor_analysisrequest_legendentry["LegendEntry"] {
    <<Value Object>>
    label: string
    name: string
  }
  ent_ai_advisor_analysisrequest_analysisrequest *-- vo_ai_advisor_analysisrequest_analysistype
  ent_ai_advisor_analysisrequest_analysisrequest *-- vo_ai_advisor_analysisrequest_legendentry
```

## Conversation

#### Conversation (raiz) — Entidade

Raiz do Aggregate; conversa com o Claude, com o resumo fixo do momento em que começou.

- **Identidade**: ConversationId

**Atributos**:
- `id: ConversationId`
- `startedAt: DateTime`
- `summary: string`
- `legend: List<LegendEntry>`
- `turns: List<Turn>`

#### Turn — Value Object

Uma pergunta do usuário e a resposta do Claude, com rótulos no lugar dos nomes.

**Atributos**:
- `question: string`
- `answer: string`
- `answeredAt: DateTime`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Conversation, no Bounded Context On-Demand AI (Generic)
  accDescr {
    Conversation é o Aggregate Root.
    Conversation contém Turn (Value Object).
  }
  class ent_ai_advisor_conversation_conversation["Conversation"] {
    <<Aggregate Root>>
    id: ConversationId
    startedAt: DateTime
    summary: string
    legend: List~LegendEntry~
    turns: List~Turn~
  }
  class vo_ai_advisor_conversation_turn["Turn"] {
    <<Value Object>>
    question: string
    answer: string
    answeredAt: DateTime
  }
  ent_ai_advisor_conversation_conversation *-- vo_ai_advisor_conversation_turn
```
