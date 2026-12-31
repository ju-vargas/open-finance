# Ingestion — Aggregates

### Account

Account tem ciclo de vida próprio e é atualizada a cada busca no Open Finance, sem mexer nas transações, que a referenciam por identidade. A mudança do saldo é uma consequência no DailyLimit, que reage por consistência eventual ao que Ingestion entrega como fornecedor, segundo o Context Map.

- **Entidade Raiz**: Account
- **Fronteira de consistência**: Os dados de uma conta trazida do Open Finance e o seu saldo são mantidos consistentes na mesma transação.

**Invariantes**: nenhuma própria. Regra com outro Aggregate, se houver, está na descrição acima e vale igual.

**Comandos**:
- `SyncOpenFinance` levanta AccountBalanceUpdated

### Card

Card tem ciclo de vida próprio, vindo do Open Finance, e as transações feitas nele o referenciam por identidade. Ele guarda a fatura em aberto: o limite usado menos as parcelas futuras, nunca abaixo de zero. Guarda também as parcelas futuras que o banco já informa, trocadas inteiras a cada sincronização; elas não são gasto, não levantam evento e viram Transaction quando a data chega. A mudança da fatura é uma consequência no DailyLimit, que reage por consistência eventual descontando-a do saldo. O comando SetBillingCycle guarda os dias de fechamento e de vencimento que o usuário informa, sem levantar evento.

- **Entidade Raiz**: Card
- **Fronteira de consistência**: Os dados de um cartão trazido do Open Finance são mantidos consistentes na mesma transação.

**Invariantes**: nenhuma própria. Regra com outro Aggregate, se houver, está na descrição acima e vale igual.

**Comandos**:
- `SyncOpenFinance` levanta CardFetched
- `SyncOpenFinance` levanta CardBillsUpdated

### Transaction

Transaction isola cada transação bruta com o seu hash e a sua classificação, e referencia conta ou cartão por identidade. Deduplicar por hash é condição para executar o comando de registrar uma transação importada do Open Finance: antes de registrá-la, a importação confere se já existe outra Transaction com o mesmo hash e, se existe, não a registra de novo. O registro de uma transação é uma consequência no DailyLimit e no SpendingCategory, que reagem por consistência eventual aos dados limpos que Ingestion entrega como fornecedor; Goals também lê as transações, como conformista, para sugerir contas fixas e para reconhecer o pagamento de uma FixedBill e a transferência de aporte de uma SavingsBox, que reagem por consistência eventual. Entram as transações já lançadas e, do cartão, também as pendentes com data até hoje. Uma transação pode ser saque em dinheiro, que não é gasto: o dinheiro vai para a carteira. O comando CorrectInternalTransfer corrige a marca de transferência interna, hoje quando a sincronização encontra o par de uma transferência entre contas do próprio usuário, e os consumidores reagem a TransactionReclassified. A transação guarda o nome da contraparte quando a fonte o informa; esse nome não entra no hash. Se ele só chega numa sincronização posterior, a transação já gravada o recebe e levanta CounterpartyIdentified. A data é o dia em São Paulo; uma transação já gravada com o dia em UTC é corrigida pela sincronização, com o hash, e levanta TransactionDateCorrected. O comando ChangeCategory troca a categoria de um gasto por outra, que já existe ou é nova, a pedido do usuário, e levanta CategoryChanged; uma entrada, um saque ou uma transferência interna não troca de categoria, e uma sincronização posterior não desfaz a troca. A troca vale para as outras transações com o mesmo nome, pela CategoryRule, ou só para esta, se o usuário escolher: nesse caso, nenhuma CategoryRule muda a categoria dela depois. O comando AnnotateExpense guarda ou apaga a nota do usuário num gasto, sem levantar evento; a nota não entra na descrição nem no hash. O comando MarkOneOff diz que um gasto não vai se repetir, e ele sai da média do CardBudget, sem levantar evento.

- **Entidade Raiz**: Transaction
- **Fronteira de consistência**: Os dados de uma transação trazida do Open Finance, o seu hash e a marca de transferência interna são mantidos consistentes na mesma transação.

**Invariantes**:
- O hash da transação é formado por data + valor + descrição.
- Uma transação marcada como transferência interna não entra no cálculo de despesa.

**Comandos**:
- `SyncOpenFinance` levanta TransactionImported
- `CorrectInternalTransfer` levanta TransactionReclassified
- `SyncOpenFinance` levanta CounterpartyIdentified
- `SyncOpenFinance` levanta TransactionDateCorrected
- `ChangeCategory` levanta CategoryChanged

### CashExpense

CashExpense tem ciclo de vida próprio: nasce do registro manual do usuário, fora do Open Finance. A deduplicação por hash não se aplica a ele: dois gastos em dinheiro físico com a mesma data, o mesmo valor e a mesma descrição são aceitos como registros distintos. O registro é uma consequência no DailyLimit e no SpendingCategory, que reagem por consistência eventual ao que Ingestion entrega, como as demais despesas. O comando ChangeCategory troca a categoria dele por outra, que já existe ou é nova, a pedido do usuário, e levanta CategoryChanged. O comando AnnotateExpense guarda ou apaga a nota do usuário, sem levantar evento.

- **Entidade Raiz**: CashExpense
- **Fronteira de consistência**: Os dados de um gasto em dinheiro físico registrado à mão são mantidos consistentes na mesma transação.

**Invariantes**: nenhuma própria. Regra com outro Aggregate, se houver, está na descrição acima e vale igual.

**Comandos**:
- `RecordCashExpense` levanta CashExpenseRecorded
- `ChangeCategory` levanta CategoryChanged

### CategoryRule

CategoryRule diz que as compras com um nome vão para uma categoria. O comando SetCategoryRule cria a regra do nome ou troca a categoria dela, na tela de regras ou quando o usuário troca a categoria de uma transação; RemoveCategoryRule apaga a regra e não muda os gastos já categorizados. Uma transação nova que é gasto já é importada na categoria da regra, depois da marca de transferência interna; as já importadas, menos as que o usuário mudou sozinhas, são trocadas por ChangeCategory, uma por transação, ao salvar a regra e no fim de cada sincronização. Pix e transferências não têm regra, porque gastos diferentes têm a mesma descrição, e a regra não alcança CashExpense. CategoryRule não levanta eventos.

- **Entidade Raiz**: CategoryRule
- **Fronteira de consistência**: O nome da loja e a categoria da regra são mantidos consistentes na mesma transação.

**Invariantes**:
- Só existe uma CategoryRule por nome de loja, sem diferenciar maiúsculas, acentos nem o número da parcela.

### InvestmentPosition

InvestmentPosition tem ciclo de vida próprio, atualizado a cada busca no Open Finance. Guarda o saldo e, quando o banco informa, o valor aplicado. A mudança de uma posição é uma consequência no Wealth, que reage por consistência eventual ao que Ingestion entrega como fornecedor, e no SavingsGroup do Goals, que reage às posições com o nome do grupo.

- **Entidade Raiz**: InvestmentPosition
- **Fronteira de consistência**: Os dados de uma posição de investimento ou de ação trazida do Open Finance são mantidos consistentes na mesma transação.

**Invariantes**: nenhuma própria. Regra com outro Aggregate, se houver, está na descrição acima e vale igual.

**Comandos**:
- `SyncOpenFinance` levanta InvestmentPositionUpdated
