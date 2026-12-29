# Daily Limit — Aggregates

### DailyLimit

DailyLimit agrupa o limite de hoje e o dos dias restantes porque só olhando todos eles juntos se dilui o excesso de um dia nos seguintes. Saldo, receitas e gastos chegam de Ingestion, e as contas fixas ainda a pagar e os aportes ainda a fazer no mês chegam de Goals como valores a descontar; DailyLimit reage a eles por consistência eventual, segundo as relações cliente-fornecedor do Context Map. O cumprimento do limite é uma consequência no Avatar, que reage por consistência eventual ao que DailyLimit publica. O usuário cadastra as receitas esperadas do mês (RegisterExpectedIncome, RemoveExpectedIncome), reconhecidas quando o depósito chega, pela palavra-chave na descrição ou no nome de quem pagou, e o dinheiro da carteira (AdjustWallet), que entra no saldo; a fatura em aberto dos cartões sai do saldo. Na virada do dia, ele guarda o último limite do dia que fecha, que não muda mais (§62); nenhum evento avisa disso. As faturas com vencimento chegam de Ingestion em CardBillsUpdated; a compra no cartão sempre pesa em algum dos dois prazos, e a parcela que já estava reservada não conta como gasto do dia em que chega.

- **Entidade Raiz**: DailyLimit
- **Fronteira de consistência**: Os valores-base do mês (saldo, receitas a receber, contas fixas a pagar e aportes a fazer), os dias restantes, o limite de cada dia que resta e os gastos do dia são mantidos consistentes na mesma transação.

**Invariantes**:
- Em cada prazo, o limite diário é (Saldo + Receitas que caem no prazo − Contas Fixas que vencem no prazo − Aportes das metas a fazer) dividido pelos dias do prazo; vale o menor entre os prazos.
- Receitas, contas fixas e aportes já ocorridos no mês não entram no cálculo, porque já estão refletidos no saldo.
- Cada gasto reduz o limite do dia no valor do gasto.
- O gasto que passa do limite do dia é diluído nos dias restantes, reduzindo o limite de cada um deles.
- Uma receita só conta a partir do dia dela: além do fim do mês, há um prazo até a véspera de cada receita deste mês e do próximo, e a receita atrasada não conta até cair.
- Com as datas de algum cartão, há também um prazo que passa por todo o mês que vem, até a véspera da primeira receita do mês seguinte a ele, com todas as faturas devidas; nos outros prazos, só pesam as faturas que vencem neles.

### SpendingCategory

SpendingCategory agrupa o histórico e a média de cada categoria porque o desvio só se decide comparando o gasto com a média da própria categoria. Os gastos chegam de Ingestion, e SpendingCategory reage a eles por consistência eventual. Uma transferência interna corrigida (TransactionReclassified) entra ou sai do histórico. Quando o usuário troca a categoria de um gasto (CategoryChanged), ele sai do histórico da categoria antiga e entra no da nova, no mês dele, uma categoria por transação; um desvio já detectado não é desfeito.

- **Entidade Raiz**: SpendingCategory
- **Fronteira de consistência**: O histórico de gastos de uma categoria, a sua média móvel e os desvios detectados são mantidos consistentes na mesma transação.

**Invariantes**:
- A média histórica da categoria é a média móvel dos gastos dela nos 3 meses anteriores.
- O gasto da categoria acima de 20% da sua média histórica é detectado como desvio.

### BillCeiling

BillCeiling diz até quanto comprar na fatura aberta de um cartão. O app o abre quando a fatura abre, com o que já está nela, as parcelas que ainda entram e o menor entre o que o DailyLimit deixa gastar até a véspera do fechamento e o que cabe no CardBudget. O comando SetBillCeiling baixa o valor, ou volta até o automático. As compras são lidas do Card de Ingestion, por identidade.

- **Entidade Raiz**: BillCeiling
- **Fronteira de consistência**: O histórico de gastos de uma categoria, a sua média móvel e os desvios detectados são mantidos consistentes na mesma transação.

**Invariantes**:
- Há um só BillCeiling por cartão e fechamento.
- O teto fica entre zero e o valor automático, que não muda até a fatura fechar.
- O teto só avisa: não muda o limite do dia nem recusa uma compra.

**Comandos**:
- `SetBillCeiling` levanta BillCeilingSet
