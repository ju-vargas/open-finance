# Ingestion

Traz do Open Finance as contas, os cartões, as transações e as posições de investimento, e recebe os gastos em dinheiro físico registrados à mão. Também deduplica por hash (data + valor + descrição) e marca as transferências internas. Contexto próprio porque fala a língua da origem dos dados: conta, cartão, transação bruta, hash e transferência interna. Nos demais contextos, transação já chega limpa como gasto ou posição.

## Classificação de subdomínio

- Ingestão de Transações e Investimentos — Supporting Subdomain: Reúne do Open Finance as contas, os cartões, as transações e também as posições de investimento e ações, além dos gastos em dinheiro físico registrados à mão. Deduplica por hash (data + valor + descrição) e ignora transferências internas no cálculo de despesa. Supporting: as regras de deduplicação e de transferências internas são específicas e sob medida para alimentar o limite diário e o patrimônio, mas não são o diferencial. O acesso em si ao Open Finance é um serviço externo integrado.

## Arquivos deste contexto

- [Aggregates](aggregates.md)
- [Entidades e Value Objects](entities-value-objects.md)
- [Domain Events](domain-events.md)
