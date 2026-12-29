# Goals

Gerencia as caixinhas com meta e prazo e determina o aporte mensal de cada uma. Também guarda as contas fixas do mês, que o usuário cadastra, inclusive as que o app sugere a partir de padrões nas transações. Contexto separado do Daily Limit porque aqui caixinha e conta fixa são coisas com meta, prazo e cadastro próprios, e não só números a descontar. Também fica separado da aposentadoria porque as metas de longo prazo acompanhadas aqui são as caixinhas, com meta, prazo e aporte mensal, enquanto a aposentadoria é um plano calculado a partir de um questionário, com outra língua.

## Classificação de subdomínio

- Caixinhas, Metas e Contas Fixas — Supporting Subdomain: Gerencia as caixinhas com meta e prazo, determinando o aporte mensal de cada uma, e as contas fixas do mês, que o usuário cadastra no app; o app pode sugerir novas contas fixas ao perceber padrões nas transações, e o usuário as cadastra. Aportes e contas fixas entram no cálculo do limite diário. Supporting: é específica do negócio e alimenta diretamente o Core, mas sozinha não é o que diferencia o app.

## Arquivos deste contexto

- [Aggregates](aggregates.md)
- [Entidades e Value Objects](entities-value-objects.md)
- [Domain Events](domain-events.md)
