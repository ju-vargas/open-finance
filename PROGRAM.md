# Como o programa funciona

Para conhecer o app e instalá-lo, comece pelo [README](README.md). Este é o mapa do código como ele está hoje, para pedir mudanças em qualquer parte sem reler o histórico. Ordem de autoridade quando os documentos discordam:

1. **O código e os testes** dizem o que acontece hoje.
2. **`DECISIONS.md`** diz por quê. Uma seção mais nova vale sobre uma mais antiga do mesmo assunto.
3. **O kit** (`docs/kit/model.json` e o markdown derivado) descreve o modelo de domínio. Foi atualizado com o que está implementado (§44).
4. **`docs/kit/modeling-decisions.md`** guarda as respostas que você deu na modelagem: valem como regra, a não ser que uma decisão posterior sua diga outra coisa.

## 1. Como rodar

- **Rust:** `export PATH="$HOME/.cargo/bin:$PATH"`. Compile e teste sempre com `--offline`.
- **Testes:** `cargo test --workspace --offline`.
- **Verificações:** `cargo clippy --workspace --all-targets --offline` e `cargo fmt --all --check`. Os lints de `Cargo.toml` proíbem `unwrap`, `expect`, `panic`, indexação direta e aritmética que pode estourar. Os testes liberam isso com `#![allow(...)]`.
- **App:** `cargo run --offline -p ui` gera o binário `financas` (Dioxus desktop).
- **Onde ficam os dados:**
  - o banco é `financas.db`, cifrado com SQLCipher, na pasta de dados do usuário (`crates/adapters/src/location.rs`);
  - a variável `FINANCAS_DATA_DIR` troca a pasta, para abrir um banco de teste;
  - a chave do banco e a credencial do Meu Pluggy ficam no cofre do sistema, num serviço com prefixo `financas:` ligado à pasta.
- **Cuidado ao testar à mão:**
  - o app sincroniza com o Pluggy sozinho ao abrir e a cada 6 horas, se houver credencial salva (`ui/src/sync.rs`, `Trigger::Automatic`);
  - para testar sem tocar na API real, use uma pasta e um cofre de teste, sem credencial.
- **Kit:** depois de mudar o `docs/kit/model.json`, rode `python3 tools/gen_kit.py docs/kit docs/kit` e depois `tools/render_svgs.sh`.

## 2. Os crates

Um crate por Bounded Context, sem dependência entre eles. Quem liga os contextos é o `app`.

| Crate | Bounded Context | Aggregates | O que faz |
| --- | --- | --- | --- |
| `crates/ingestion` | Ingestion | Account, Card, Transaction, CashExpense, CategoryRule, InvestmentPosition | Importa do Open Finance, deduplica por hash, marca transferência interna e saque, guarda o nome da contraparte, registra gasto em dinheiro. |
| `crates/daily-limit` | Daily Limit | DailyLimit, SpendingCategory, BillCeiling | O limite do dia, as receitas esperadas, a carteira, a fatura do cartão e o desvio por categoria. |
| `crates/goals` | Goals | SavingsBox, FixedBill, SavingsGroup | Caixinhas, contas fixas, a sugestão de contas fixas e as caixinhas que dividem uma aplicação do banco. |
| `crates/wealth` | Wealth and Retirement | Wealth, RetirementPlan | O patrimônio e o plano de aposentadoria. |
| `crates/avatar` | Avatar | Avatar | O estado do avatar (bem, atenção, mal). Não levanta eventos. |
| `crates/ai-advisor` | On-Demand AI | Conversation, AnalysisRequest | Monta o resumo anonimizado e guarda a conversa com o Claude; monta os pedidos para levar à mão. |
| `crates/credentials` | Credentials | Credential | A credencial do Open Finance, com o segredo só no cofre. |
| `crates/app` | (aplicação) | — | Serviços que a tela chama, a entrega de eventos entre contextos e as views. |
| `crates/adapters` | (infraestrutura) | — | SQLite cifrado, cofre do sistema, conector do Pluggy, chamada ao Claude Code, relógio, abertura do banco. |
| `ui` | (interface) | — | A tela em Dioxus. Chama só o `app` e, na abertura, o `adapters`. |

Nomes que não batem: o contexto "Wealth and Retirement" é o crate `wealth`, e "On-Demand AI" é o crate `ai-advisor`.

**Como cada crate de domínio é organizado:**
- em geral, cada Aggregate fica em `src/<aggregate>.rs`, os eventos em `src/events.rs` (ou junto do Aggregate), o trait do Repository em `src/repository.rs` e um Repository em memória em `src/in_memory.rs`;
- os testes das invariantes ficam em `tests/`;
- todo Aggregate tem versão. O Repository recusa a gravação com `Conflict` se alguém gravou depois da leitura, e o app relê e tenta de novo (`MAX_ATTEMPTS`).

## 3. A tela

Arquivo principal: `ui/src/home.rs`. As telas estão em `enum Tab`. `Home` tem a barra do topo, com as telas em três grupos e Configurações à direita, e a troca de tela.

| Aba | Componente | Arquivo | Funções do app que chama |
| --- | --- | --- | --- |
| Início | `Start` | `ui/src/start_tab.rs`, `ui/src/today.rs`, `ui/src/avatar.rs`, `ui/src/upcoming.rs`, `ui/src/bank_tabs.rs` | `today_limit`, `limit_breakdown`, `avatar`, `sync_open_finance_now`, movimentos do grupo do banco (`assign_group_movement`, `split_group_movement`), os empates (`goal_ties`, `resolve_goal_tie`), "Até o fim do mês" (`fixed_bills`, `expected_incomes`, `savings_boxes`, `default_contribution_day`) |
| Dinheiro | `CashTab` | `ui/src/money_tabs.rs` | `record_cash_expense`, `wallet`, `set_wallet` |
| Extrato | `StatementTab` | `ui/src/statement.rs` | `statement` (`crates/app/src/statement.rs`), `category_names`, `change_expense_category` |
| Calendário | `CalendarTab` | `ui/src/calendar.rs` | `calendar` (`crates/app/src/calendar.rs`) |
| Receitas | `IncomeTab` | `ui/src/money_tabs.rs` | `expected_incomes`, `register_expected_income`, `remove_expected_income`, `mark_expected_income_received`, o salário pelo nome da empresa (`crates/app/src/salary.rs`) |
| Patrimônio e caixinhas | `SavingsBoxesTab`, `WealthSection` | `ui/src/boxes_tab.rs`, `ui/src/wealth.rs`, `ui/src/bank_tabs.rs` | `wealth_distribution` (`crates/app/src/distribution.rs`), `savings_boxes`, `bank_places`, `create_savings_box`, `create_bank_savings_box`, `link_savings_box`, `update_savings_box`, `close_savings_box`, `record_savings_box_yield`, `move_group_share`, `savings_groups`, `remove_savings_group`, `set_default_contribution_day` |
| Cartão | `CardTab` | `ui/src/cards.rs`, `ui/src/later_bills.rs`, `ui/src/card_budget.rs`, `ui/src/bill_ceiling.rs`, `ui/src/installment_chart.rs` | `cards`, `set_billing_cycle` (`crates/app/src/cards.rs`), `bill_ceilings`, `set_bill_ceiling` (`crates/app/src/bill_ceilings.rs`), `card_budget`, `simulate_card_purchase`, `mark_one_off_expense` (`crates/app/src/card_budget.rs`) |
| Contas fixas | `FixedBillsTab` | `ui/src/goals_tabs.rs` | `fixed_bills`, `register_fixed_bill`, `update_fixed_bill`, `remove_fixed_bill`, `fixed_bill_suggestions`, `dismiss_fixed_bill_suggestion` |
| Categorias | `CategoriesTab` | `ui/src/categories.rs`, `ui/src/chart.rs` | `spending_history`, `category_expenses` (`crates/app/src/categories.rs`), `category_names`, `change_expense_category` (`crates/app/src/category_change.rs`), as regras (`ui/src/category_rules.rs`): `category_rules`, `set_category_rule`, `remove_category_rule` (`crates/app/src/category_rules.rs`) |
| Aposentadoria | `RetirementTab` | `ui/src/wealth.rs` | `retirement_plan`, `answer_retirement_questionnaire`, `recalculate_retirement_plan` |
| IA | `AiTab`, `ManualRequests` | `ui/src/chat.rs`, `ui/src/analysis.rs` | `ask_assistant`, `preview_question`, `conversations` (`crates/app/src/conversation.rs`), `request_analysis`, `record_analysis_answer`, `analysis_requests` |
| Configurações | `SettingsTab` (`Credentials`, `Connections`) | `ui/src/settings_tab.rs` | `credential_status`, `configure_open_finance`, `remove_credential`, `open_finance_connections`, `set_open_finance_connections` |

**Antes das abas:**
- **Abertura do banco** (`ui/src/view.rs`, `ui/src/startup.rs`): cria ou abre o banco e mostra o código de recuperação na primeira vez (`ui/src/recovery.rs`). Com o código, também recupera o banco quando a chave do cofre some.
- **`ui/src/style.css`:** o estilo de todas as telas. Só há tema claro (§53). O conteúdo ocupa a janela até 2200 px (§63).
- **`ui/src/zoom.rs`:** o zoom com Ctrl +, Ctrl − e Ctrl 0, guardado no armazenamento da janela (§63).
- **`ui/src/widgets.rs`:** as peças comuns: ícones, valor com centavos claros, medidor e o menu "…".
- **`ui/src/chart.rs`:** a conta dos gráficos (mapa das categorias, barras do limite e curva da aposentadoria), em `Decimal` e sem JavaScript.

**Padrões da tela:**
- **Chamadas ao app:** as que entregam eventos rodam em `tokio::task::spawn_blocking`.
- **Atualização entre abas:** o sinal `limit` avisa as outras abas que algo mudou.
- **JavaScript:** só para fechar os menus, copiar textos e ouvir as teclas do zoom. Dado do usuário nunca entra no texto de um script.
- **Formulários:**
  - um formulário se limpa quando a `key` dele muda;
  - os textos e números são conferidos por funções puras, testadas em `ui/tests/`.

## 4. Os fluxos principais

### Sincronização com o Open Finance
- **Passos:**
  1. `sync_open_finance_now` lê a credencial e as conexões.
  2. O conector do Pluggy (`crates/adapters/src/pluggy/`) busca contas, cartões, transações e posições.
  3. O Ingestion (`crates/ingestion/src/sync.rs`) grava e levanta os eventos.
  4. `dispatch` entrega os eventos aos outros contextos.
- **Investimento não é gasto:** aplicação, resgate e compra ou venda de renda variável são transferência interna, pela descrição ou pela categoria do Pluggy (`internal_transfer.rs`). A regra é conferida de novo nas transações já gravadas que o Pluggy ainda devolve, de até 90 dias (§56).
- **O que entra:**
  - as transações lançadas e, do cartão, também as pendentes até hoje;
  - a fatura em aberto é o limite usado menos as parcelas futuras;
  - o dia de cada transação em São Paulo; à meia-noite exata em UTC, a data como veio (`transaction_date`). Uma transação já gravada com o dia em UTC é corrigida e levanta `TransactionDateCorrected`, que o DailyLimit e o SpendingCategory leem (§76);
  - o nome de quem pagou (numa entrada) ou recebeu (numa saída), de `paymentData`. Ele fica fora do hash. Uma transação já gravada sem nome o recebe numa sincronização seguinte e levanta `CounterpartyIdentified`;
  - a classe de cada investimento (`AssetClass`), pelo `type` e `subtype` da Pluggy: renda fixa, ações, fundos imobiliários ou outros. Sem ela, a posição fica sem classe (§50).
- **Diagnósticos à mão** (`crates/adapters/src/pluggy/`): testes `#[ignore]` em `crates/adapters/tests/pluggy.rs` que chamam a API real e mostram só contagens e nomes de campo (fatura, ciclo da fatura, posições, nomes das caixinhas, TED e DOC, entradas de um dia, horas das transações).
- **Decisões:** §16, §29, §31, §45, §50, §65, §76.

### Extrato
- **A tela** lista tudo o que foi importado das contas e dos cartões, num mês por vez (o atual e os 3 anteriores), com filtro por conta ou cartão. Lê as transações do Ingestion; só a categoria e a nota de um gasto podem mudar (§57, §61).
- **O que não é gasto** (entrada, saque, pagamento de fatura, transferência interna) também aparece, com um rótulo.
- **"Dados do banco de…"** é quando o Meu Pluggy leu o banco (`lastUpdatedAt`), guardado na tabela `settings`. Uma compra mais nova que isso ainda não chegou.
- **Decisões:** §54.

### Cartão
- **A tela** (§72): a fatura aberta com o teto, uma lista só das próximas faturas ("já tem X de Y", que abre as parcelas) e, recolhidos, a conta do orçamento, o simulador e o gráfico. Se nada cabe no orçamento, um aviso só diz quanto falta e o que mais pesa (CD2).
- **As datas** (`BillingCycle`): o usuário informa o fechamento e o vencimento. Uma compra no dia do fechamento já é da fatura seguinte.
- **As faturas** (`Card::bills`, `crates/ingestion/src/card_bills.rs`): a aberta, a fechada e as próximas, calculadas na leitura com as transações do cartão. A aberta mais a fechada é sempre a fatura em aberto que o limite desconta.
- **As parcelas:** cada fatura lista as suas. Na aberta, também as já lançadas, reconhecidas pelo número no fim da descrição ("02/10").
- **O teto da fatura** (`BillCeiling`, `crates/app/src/bill_ceilings.rs`, `ui/src/bill_ceiling.rs`): até quanto comprar até fechar. É automático e fixo até o fechamento, e o usuário só pode baixá-lo. Só avisa, no Início e no Cartão. É aberto e atualizado ao ler a tela (BC15, BC16). O automático também não passa do que cabe no orçamento do cartão (OC4).
- **Quanto gastar por mês** (`CardBudget` em `crates/daily-limit/src/card_budget.rs`, `crates/app/src/card_budget.rs`, `ui/src/card_budget.rs`): receitas − contas fixas − aportes − gasto médio fora do cartão, o que cabe em cada fatura e um simulador de compra parcelada. É um só para todos os cartões com datas. Não é gravado (OC1–OC5).
  - **"Não se repete"** (`Transaction.is_one_off`, `mark_one_off_expense`): o usuário tira da média um gasto grande da conta. Só a média muda (OF1, OF2).
- **O gráfico das parcelas** (`crates/ingestion/src/installment_schedule.rs`, `ui/src/installment_chart.rs`): uma coluna por fatura até a última parcela, dividida por compra parcelada e outras compras, com as parcelas que o banco ainda não informou previstas pelo número (BC13, BC14).
- **Para o limite:** depois de cada sincronização e de mudar as datas, `update_card_bills` publica `CardBillsUpdated`, com quanto vence em cada data.
- **Decisões:** §65, §67, §69, §72.

### Calendário
- **A tela** mostra o gasto e o limite de cada dia, no mês atual e nos 3 anteriores. Só leitura.
- **O mês que vem** (`DailyLimit::forecast_next_month`) mostra o limite previsto, as receitas, contas e faturas em cada dia e uma caixa com a conta e o limite de cada período, antes e depois das receitas. Não é gravado (CL5, PD6).
- **O resumo do mês** (`month_summary`), no mês atual e nos anteriores (CL6, §68), com a média por dia separada em débito, cartão e dinheiro. Não é gravado:
  - **Na conta:** do saldo do começo ao do fim, com uma linha por tipo de movimento (`AccountMovement`, do Ingestion). O saldo do começo é calculado a partir do atual;
  - **No cartão:** as compras do mês por fatura, com o período das compras e o vencimento (MD5);
  - **Ainda dá para gastar:** no débito (`cash_left_this_month`) e no crédito (o que resta do teto), que não se somam.
- **As cores** (`flow_class`): no resumo e na conta do mês que vem, entrada em verde e saída em vermelho, pelo sinal do rótulo (DC2).
- **O limite:** dos dias passados, vem de `closedDays`, que o DailyLimit guarda na virada do dia. De hoje e dos próximos, vem dos dias que ele já calcula. Um dia em que o app não foi aberto não tem limite.
- **O gasto** vem do SpendingCategory, na data da compra, sem os pagamentos de conta fixa e os aportes reconhecidos. A soma pode ser menor que a de Categorias.
- **Decisões:** §62, §68.

### O limite do dia
- **A conta:**
  - (saldo das contas correntes + carteira − faturas em aberto + receitas a receber − contas fixas a pagar − aportes a fazer) / dias restantes;
  - o gasto do dia reduz o limite de hoje, e o excesso é diluído nos dias seguintes.
- **São vários prazos, e vale o menor** (`horizons`). Em cada um só entram as receitas, contas e faturas com data até o fim dele:
  - até o fim deste mês;
  - até a véspera de cada receita, deste mês e do próximo: ela só conta a partir do dia dela, e a atrasada não conta até cair (§66);
  - com as datas de algum cartão, também por todo o mês que vem, até a véspera da primeira receita do mês seguinte, com tudo o que é devido no cartão e os aportes dos dois meses.
- **Os próximos dias** podem ter limites diferentes: o prazo mais apertado dá o limite até acabar, e depois vale o seguinte (`fill_following_days`).
- **Sem as datas de nenhum cartão**, a fatura inteira sai do saldo em todos os prazos.
- **Parcela já reservada:** ao chegar, não é gasto do dia. Ela aparece em Categorias e não no Calendário.
- **Onde fica:** `crates/daily-limit/src/daily_limit.rs` e a pasta ao lado, com a conta em `calculation.rs`. A tela mostra a conta pelo `limit_breakdown`.
- **Decisões:** §1, §19–§21, §29–§32, §65, §66.

### Receitas esperadas
- **Reconhecimento:** a palavra-chave casa com a descrição do depósito **ou** com o nome de quem pagou (`TransactionImported::mentions`). Sem palavra-chave, vale o valor a ±5% e o dia a até 5 dias.
- **Onde:** na importação, no cadastro (procura o depósito já importado) e quando o nome chega depois (`apply_counterparty_identified`).
- **Decisões:** G4, IR1–IR4, SL1–SL5, §45.

### Caixinhas e contas fixas
- **Reconhecimento:**
  - a conta paga e o aporte são reconhecidos pela palavra-chave na transação importada (`crates/app/src/goals_link.rs`);
  - um cadastro novo procura o pagamento já importado (SG10, §26);
  - quando dois itens disputam a mesma transação, a tela pergunta (empates).
- **O aporte do mês:** calculado sobre o valor guardado no começo do mês e fixo durante o mês (G10). Se o rendimento completa a meta antes, ele vai a zero, e o limite para de descontá-lo (§59).
- **Atrasos:**
  - passado o vencimento, a conta levanta `FixedBillOverdue`;
  - passado o dia do aporte, a caixinha levanta `ContributionMissed`.
- **Caixinhas do banco** (`SavingsGroup`): dividem o total de uma aplicação. Cada aplicação ou resgate novo pede ao usuário de qual caixinha foi (§33, §34).
  - o nome com mais de 100 caracteres vira o começo dele mais uma impressão digital no id do grupo (§46);
  - "Desligar do banco" esvazia o grupo e solta as caixinhas, que voltam a ser manuais; o mesmo nome pode ser ligado de novo (§47);
  - "Mover" passa um valor entre o "fora" e uma caixinha, sem aporte nem rendimento (§48).
- **O cadastro** (`ui/src/boxes_tab.rs`): um bloco por caixinha, com as ações dela ali mesmo. "Nova caixinha" pergunta onde está o dinheiro. No banco, `create_bank_savings_box` cria a caixinha e a liga ao investimento, em duas gravações: se a segunda falhar, ela fica manual e a tela avisa (§52).
- **Decisões:** §3, §23–§27, §33, §34, §46–§48, §52, §59.

### Categorias
- **A tela** mostra os 3 meses anteriores, o atual e os 2 seguintes: o mapa por categoria, as colunas mês a mês, os gastos da categoria aberta e a comparação com a média (§53, VS1, VS2).
- **Os meses seguintes** têm só as parcelas do cartão que o banco já informa: `Card.futureInstallments`, trocadas inteiras a cada sincronização. Não são gasto nem `Transaction` e não mudam a média (§55). Com as datas do cartão, o limite conta com elas, pelo `CardBillsUpdated` (BC8, BC9).
- **Os gastos** vêm do que o SpendingCategory já contou. O dia e a descrição são lidos do Ingestion pelo id, e um gasto que falte lá aparece sem eles.
- **Débito e crédito** (`PaidWithView`): o total do mês e o da categoria aberta dizem quanto saiu da conta, do cartão e da carteira. O app separa pela origem da transação no Ingestion, só na leitura (DC1).
- **Trocar a categoria** (`ui/src/category_picker.rs`, também no Extrato): `ChangeCategory` muda o gasto para uma categoria que já existe, ou para uma nova ("Nova categoria…", §60), e levanta `CategoryChanged`. O SpendingCategory tira o gasto da antiga e o põe na nova, em duas gravações. O limite não muda, e a sincronização não desfaz a troca (§57).
- **"Só esta compra":** troca a categoria de uma compra sem criar regra. A transação fica marcada (`has_own_category`), e nenhuma regra a muda depois (§61).
- **Nota** (`ui/src/note.rs`, também no Extrato): `annotate_expense` guarda um texto do usuário no gasto, mostrado depois do nome ("Amazon · fone"). Fica fora da descrição, do hash e do texto da IA, e não levanta evento (§61).
- **Regras por nome** (`CategoryRule`, `crates/ingestion/src/category_rule.rs`): trocar a categoria de uma compra cria a regra do nome dela, que vale para as compras já importadas, as próximas e as parcelas futuras. Pix, transferências e gastos em dinheiro mudam sozinhos. As regras são criadas, mudadas e apagadas no fim da aba Categorias (§58).

### Avatar
- Fica **bem**, **atenção** ou **mal** conforme o limite de hoje e as pendências do mês, que são as contas atrasadas e os aportes perdidos.
- `crates/app/src/avatar_link.rs` traduz os eventos para ele.
- **Decisões:** §27, §28, §35.

### Patrimônio e aposentadoria
- **O patrimônio** soma as posições de investimento e guarda a classe de cada uma (§50).
- **A distribuição** (`wealth_distribution`, só leitura, no `app`) junta o Wealth e os grupos do banco, por tipo de investimento, cada tipo com o seu subtotal e a porcentagem do total (§51). Cada grupo ligado entra inteiro num tipo e aparece dividido em caixinhas e "fora". A tela mostra uma barra dividida pelos tipos e uma linha por tipo, que abre os investimentos dele. As caixinhas manuais aparecem à parte, fora do total. Fica no topo da aba Patrimônio e caixinhas (§49).
- **O plano** vem do questionário: juros compostos e taxa de retirada. A curva ano a ano é recalculada na leitura e não é gravada (§53, VS3).
- **Decisões:** §37–§39, §49–§51, §53.

### IA sob demanda
- **A conversa** (`Conversation`, `ui/src/chat.rs`): cada pergunta roda o `claude` do computador, com a conta logada nele e sem chave de API (`crates/adapters/src/claude_code.rs`).
  1. `ask_assistant` monta o resumo (só ao começar a conversa), troca os nomes por rótulos e recusa documento, cartão, telefone, e-mail e números longos (CC7);
  2. o texto vai pela entrada padrão, e a resposta aparece enquanto é escrita;
  3. só a pergunta respondida é gravada. "Parar", erro ou 3 minutos sem fim não gravam nada.
- **O que sai:** o limite e o gasto de hoje, os totais por categoria e mês, caixinhas, contas fixas, patrimônio, ações e aposentadoria, arredondados. Nenhuma compra. `preview_question` mostra o texto exato.
- **Isolamento:** pasta vazia, poucas variáveis de ambiente, só a pesquisa na web. Se o programa abrir com outra ferramenta, servidor MCP ou chave de API, a resposta é recusada. O `@` é trocado por `＠`, porque o Claude Code abre o arquivo citado em `@/caminho`.
- **Categorias:** só os nomes de `crates/ai-advisor/src/known_categories.rs` saem; as outras viram "Categoria 1".
- **O caminho à mão** (`AnalysisRequest`, `ui/src/analysis.rs`): o app monta um pedido, o usuário o cola no claude.ai e pode guardar a resposta. Fica recolhido na mesma aba.
- **Nomes reais:** ficam numa legenda local, que nunca entra no texto.
- **Histórico:** ficam as 20 conversas e os 20 pedidos mais recentes.
- **Teste com o Claude real:** `cargo test --offline -p adapters --test claude_code -- --ignored`. Gasta a cota do plano e só envia dados falsos.
- **Decisões:** §22, §40–§42, §64.

### Credenciais
- Só a do Open Finance: Client ID e Client Secret do Meu Pluggy.
- **Decisões:** §13, §18, §43.

## 5. Onde o código difere do kit, e por quê

- **A IA é chamada pelo Claude Code do computador**, não por uma chave de API (CC1, §64). O kit foi atualizado para isso.
- **A chave do banco não é uma Credential:** é infraestrutura de `adapters` (§13).
- **O Avatar reage a mais eventos que o modelo original:** `FixedBillRemoved` e `SavingsBoxClosed` (AV2). Isso já está no kit atualizado.
- **`CorrectInternalTransfer` não tem botão na tela:** hoje só a sincronização o usa, ao achar o par de uma transferência interna.

## 6. Banco e eventos

- **Esquema:** formato 21, em `crates/adapters/src/sqlite/mod.rs`.
  - **Para mudar o formato:** crie `MIGRATION_V22`, ponha na lista `MIGRATIONS` e suba `SCHEMA_VERSION`.
  - **Testes que mudam junto:** os de formato antigo (`crates/adapters/tests/*_persisted.rs`, `sqlite_store.rs`) conferem o número da versão e precisam subir com ele.
  - **Migrações antigas:** nunca altere uma que já existe.
- **Repositories SQLite:** `crates/adapters/src/sqlite/repositories.rs`. Cada Aggregate é uma linha com `version` e `state` em JSON. Um formato de linha e de evento fica congelado em teste.
- **Outbox:** cada gravação de Aggregate grava os eventos dele na tabela `outbox`, na mesma transação, com o contexto de origem (`ingestion`, `goals`, `daily_limit`, `credentials`, `avatar`, `wealth`, `retirement`, `analysis`, `conversation`...).
- **Entrega:** `crates/app/src/delivery.rs`.
  - Cada consumidor (`enum Consumer`) tem um cursor próprio.
  - Uma reação que falha é refeita na próxima entrega. Uma recusa por regra é registrada e não volta.
  - Toda reação aguenta o mesmo evento duas vezes.
  - `dispatch` roda depois da sincronização e da maioria dos comandos, e antes das leituras que a tela mostra.
- **Quem consome o quê:**
  - Ingestion → DailyLimit, SpendingCategory, Goals (transações e posições) e Wealth;
  - Goals → DailyLimit, Goals (cadastro procurando pagamento e caixinhas do grupo) e Avatar;
  - DailyLimit → Avatar.
- **Limpeza da outbox:**
  - os eventos de `ingestion`, `goals` e `daily_limit` saem quando todos os consumidores já os leram;
  - os outros saem depois de 30 dias.

## 7. Segurança: regras para qualquer mudança

- **Segredos** (credencial, chave do banco, código de recuperação):
  - ficam só no cofre do sistema;
  - nunca vão para log, mensagem de erro, `Debug`, evento, banco ou tela;
  - os tipos que os carregam não têm `Debug`, `Display` nem `Clone` e são apagados da memória (`zeroize`).
- **Dados externos** (Pluggy, formulários, texto colado): sempre conferidos, com limites de tamanho e sem caracteres de controle.
- **Texto para a IA:** só números arredondados, rótulos e a pergunta que o usuário escreveu. Uma compra nunca sai. Nada de nome, descrição, CPF, id de conta ou de conexão. Há duas barreiras: os tipos e a busca de identificadores no texto pronto.
- **Testes à mão:** com pasta e cofre de teste, para não tocar na API real nem no banco de verdade.
- **Mudança que cruza um Bounded Context:** é proposta. Primeiro descrevo e espero o seu ok.
