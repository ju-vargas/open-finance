# Daily Limit

Responde quanto o usuário pode gastar hoje: (Saldo + Receitas - Contas Fixas - Aporte Metas) / Dias Restantes. Os gastos reduzem o limite do dia, os excessos são diluídos nos dias restantes, e desvios por categoria são detectados por médias móveis. Contexto próprio porque aqui conta fixa e aporte são apenas valores a deduzir, e o vocabulário é de limite, dias restantes, excesso e desvio. Essa língua não se confunde com a do cadastro de caixinhas nem com a da ingestão.

## Classificação de subdomínio

- Motor de Limite Diário — Core Domain: Calcula automaticamente quanto o usuário pode gastar hoje: (Saldo + Receitas - Contas Fixas - Aporte Metas) / Dias Restantes. As Contas Fixas vêm do cadastro feito pelo usuário. Os gastos reduzem o limite do dia, os excessos são diluídos nos dias restantes, e desvios por categoria são detectados por médias móveis, por exemplo acima de 20% da média histórica. Core: a narrativa o nomeia como Core, e é a resposta à pergunta principal que o app existe para dar todo dia. É onde se concentra o maior investimento e o que diferencia o produto.

## Arquivos deste contexto

- [Aggregates](aggregates.md)
- [Entidades e Value Objects](entities-value-objects.md)
- [Domain Events](domain-events.md)
