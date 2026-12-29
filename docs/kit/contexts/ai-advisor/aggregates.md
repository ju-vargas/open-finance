# On-Demand AI — Aggregates

### AnalysisRequest

AnalysisRequest isola cada pedido sob demanda. Os dados vêm da leitura de Wealth, RetirementPlan e Goals, como conformista, no momento do pedido. É o caminho de reserva da Conversation: o texto do pedido é mostrado ao usuário, que o confere, copia e leva ao claude.ai, e pode colar a resposta de volta. O pedido guarda, só no computador, a legenda que liga cada rótulo do texto ("Caixinha 1") ao nome real. Ficam os 20 pedidos mais recentes. A sugestão de orçamento volta ao usuário sem alterar as caixinhas.

- **Entidade Raiz**: AnalysisRequest
- **Fronteira de consistência**: Um pedido do usuário, o texto montado, a legenda local e a resposta colada pelo usuário são mantidos consistentes na mesma transação.

**Invariantes**:
- Um pedido só é criado por ação explícita do usuário.
- Um pedido é de um destes tipos: analisar planos de longo prazo, sugerir orçamento de caixinhas ou pesquisar informações sobre ações.
- O texto do pedido leva apenas dados agregados e anonimizados; nomes e identificadores ficam só na legenda local.

**Comandos**:
- `RequestAnalysis` levanta AnalysisRequested
- `RecordAnalysisAnswer` levanta AnalysisAnswered

### Conversation

Conversation reúne o resumo das finanças, a legenda local e as perguntas respondidas pelo Claude. Só começa por ação explícita do usuário. O resumo é lido de DailyLimit, SpendingCategory, SavingsBox, FixedBill, Wealth e RetirementPlan, como conformista, ao começar. Uma pergunta parada ou que falhou não é guardada. Tudo fica com rótulos, como foi enviado, e os nomes só voltam na tela. Ficam as 20 conversas mais recentes. O Claude não muda nada no app.

- **Entidade Raiz**: Conversation
- **Fronteira de consistência**: O resumo, a legenda local e as perguntas com as suas respostas são mantidos consistentes na mesma transação.

**Invariantes**:
- O que sai do computador leva apenas dados agregados e anonimizados e a pergunta do usuário; os nomes de caixinhas, contas fixas e categorias próprias saem como rótulos.
- Uma pergunta com CPF, CNPJ, cartão, telefone, e-mail, UUID ou 9 dígitos seguidos é recusada.
- Uma conversa guardada tem de 1 a 20 perguntas, todas respondidas.
- O resumo e a legenda não mudam durante a conversa.

**Comandos**:
- `AskQuestion` levanta QuestionAnswered
