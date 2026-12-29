# Context Map

## Relações

- Credentials → Ingestion — Open Host Service: Ingestion precisa da credencial do Open Finance para buscar contas, cartões, transações e posições, e a obtém pelo serviço que Credentials expõe sobre o Keychain ou Credential Manager do sistema operacional. Credentials é upstream; Ingestion, downstream, sem guardar o segredo.
- Ingestion → Daily Limit — Customer/Supplier: Daily Limit (cliente) precisa do saldo, da fatura em aberto dos cartões, das receitas e dos gastos, já deduplicados e sem as transferências internas, para calcular o limite do dia, reduzi-lo a cada gasto e detectar desvios por categoria. Ingestion (fornecedor) entrega esses dados limpos no formato que o Core requer, incluindo os gastos em dinheiro físico registrados à mão.
- Ingestion → Goals — Conformist: Goals lê as transações limpas que Ingestion publica para perceber padrões e sugerir contas fixas ao usuário, que as cadastra, e para reconhecer pagamentos de contas fixas e aportes. Também lê as posições de investimento, para dividir entre as caixinhas o dinheiro que o banco guarda sob um mesmo nome. Ingestion é upstream; Goals, downstream conformista, que usa os dados como vêm.
- Ingestion → Wealth and Retirement — Customer/Supplier: Wealth and Retirement (cliente) consolida o patrimônio e as ações a partir das posições de investimento que Ingestion (fornecedor) traz do Open Finance e entrega já como posição. Ingestion é upstream; Wealth and Retirement, downstream.
- Goals → Daily Limit — Customer/Supplier: Daily Limit (cliente) deduz do cálculo as contas fixas cadastradas e o aporte mensal de cada caixinha, que Goals (fornecedor) determina e entrega como valores a descontar. Goals é upstream; Daily Limit, downstream, sem depender do cadastro de meta e prazo.
- Daily Limit → Avatar — Conformist: Avatar muda de cor e de estado conforme o cumprimento do limite diário e adota o resultado como Daily Limit o publica, sem calculá-lo. Daily Limit é upstream; Avatar, downstream conformista.
- Goals → Avatar — Conformist: Avatar também reflete o cumprimento das metas e contas do mês, que lê de Goals como vem, sem calcular nada. Goals é upstream; Avatar, downstream conformista.
- Wealth and Retirement → On-Demand AI — Conformist: Quando o usuário pede, On-Demand AI lê o plano de aposentadoria, o patrimônio e as ações de Wealth and Retirement para analisar planos de longo prazo e pesquisar informações sobre as ações, agregando e anonimizando os dados no resumo da conversa ou no pedido que o usuário leva ao Claude. Wealth and Retirement é upstream; On-Demand AI, downstream conformista.
- Goals → On-Demand AI — Conformist: Para sugerir orçamento de caixinhas sob demanda, On-Demand AI lê as caixinhas, metas, prazos e contas fixas de Goals, agregando e anonimizando os dados no resumo da conversa ou no pedido que o usuário leva ao Claude. Goals é upstream; On-Demand AI, downstream conformista, e a sugestão volta ao usuário sem que Goals dependa do modelo de On-Demand AI.
- Daily Limit → On-Demand AI — Conformist: Ao começar uma conversa, On-Demand AI lê de Daily Limit o limite e o gasto de hoje e os totais por categoria e mês, com a média, agregando e anonimizando os dados no resumo. Nenhuma compra é lida. Daily Limit é upstream; On-Demand AI, downstream conformista.

## Diagrama

```mermaid
flowchart TB
  accTitle: Context Map
  accDescr {
    Credentials é upstream de Ingestion (OHS).
    Ingestion é upstream de Daily Limit (C/S).
    Ingestion é upstream de Goals (CF).
    Ingestion é upstream de Wealth and Retirement (C/S).
    Goals é upstream de Daily Limit (C/S).
    Daily Limit é upstream de Avatar (CF).
    Goals é upstream de Avatar (CF).
    Wealth and Retirement é upstream de On-Demand AI (CF).
    Goals é upstream de On-Demand AI (CF).
    Daily Limit é upstream de On-Demand AI (CF).
    A seta vai do upstream, que dita o contrato, ao downstream, que se adapta.
    OHS: Open Host Service. C/S: Customer/Supplier. CF: Conformist.
    ● Core, caixa cheia: Daily Limit.
    ○ Supporting, caixa em contorno: Ingestion, Goals, Wealth and Retirement e Avatar.
    ◌ Generic, caixa tracejada: On-Demand AI e Credentials.
  }
  bc_ingestion["○ Ingestion"]:::supporting
  bc_daily_limit["● Daily Limit"]:::core
  bc_goals["○ Goals"]:::supporting
  bc_wealth_retirement["○ Wealth and Retirement"]:::supporting
  bc_avatar["○ Avatar"]:::supporting
  bc_ai_advisor["◌ On-Demand AI"]:::generic
  bc_credentials["◌ Credentials"]:::generic
  bc_credentials -->|OHS| bc_ingestion
  bc_ingestion -->|C/S| bc_daily_limit
  bc_ingestion -->|CF| bc_goals
  bc_ingestion -->|C/S| bc_wealth_retirement
  bc_goals -->|C/S| bc_daily_limit
  bc_daily_limit -->|CF| bc_avatar
  bc_goals -->|CF| bc_avatar
  bc_wealth_retirement -->|CF| bc_ai_advisor
  bc_goals -->|CF| bc_ai_advisor
  bc_daily_limit -->|CF| bc_ai_advisor
```
