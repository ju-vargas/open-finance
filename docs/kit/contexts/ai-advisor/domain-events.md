# On-Demand AI — Domain Events

## AnalysisRequest

#### AnalysisRequested

**Comando**: `RequestAnalysis`

O usuário clicou para pedir uma análise de planos de longo prazo, sugestão de orçamento de caixinhas ou pesquisa sobre ações. O app montou o texto só com dados agregados e anonimizados, para o usuário conferir e levar ao Claude; o próprio AnalysisRequest segue com AnalysisAnswered quando o usuário cola a resposta.

**Payload**:
- `analysisRequestId: AnalysisRequestId`
- `occurredOn: DateTime`
- `type: AnalysisType`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

#### AnalysisAnswered

**Comando**: `RecordAnalysisAnswer`

Depois de AnalysisRequested, o usuário colou a resposta do Claude e ela foi guardada; ela volta ao usuário sem alterar as caixinhas.

**Payload**:
- `analysisRequestId: AnalysisRequestId`
- `occurredOn: DateTime`
- `response: string`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.

## Conversation

#### QuestionAnswered

**Comando**: `AskQuestion`

O usuário enviou uma pergunta, o Claude respondeu e as duas foram guardadas. O evento não leva o texto.

**Payload**:
- `conversationId: ConversationId`
- `occurredOn: DateTime`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.
