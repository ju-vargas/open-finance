# Goals — Aggregates

### SavingsBox

SavingsBox agrupa a meta, o prazo, o valor guardado e o aporte mensal porque o aporte só é válido em relação ao que falta para a meta e ao prazo da própria caixinha. O aporte do mês é registrado por consistência eventual: SavingsBox reage quando chega de Ingestion, lida como conformista, a transferência correspondente nas transações do Open Finance. A mudança do aporte mensal é uma consequência no DailyLimit, que reage por consistência eventual ao valor a descontar que Goals entrega; o cumprimento da meta do mês chega ao Avatar, que reage por consistência eventual ao que Goals publica. O aporte do mês é calculado sobre o valor guardado no começo do mês e fica fixo durante o mês; se o valor guardado chega à meta antes de os aportes do mês somarem o aporte mensal, ele passa a zero (§59). O usuário edita ou encerra a caixinha (UpdateSavingsBox, CloseSavingsBox). Rendimentos e resgates mudam o valor guardado (SavingsBoxBalanceUpdated). Passado o dia do aporte sem ele, a caixinha levanta ContributionMissed. Uma caixinha pode seguir um SavingsGroup do banco e reage às partes que ele publica.

- **Entidade Raiz**: SavingsBox
- **Fronteira de consistência**: A meta, o prazo, o valor já guardado, os aportes registrados e o aporte mensal de uma caixinha são mantidos consistentes na mesma transação.

**Invariantes**:
- Toda caixinha tem uma meta e um prazo.
- O aporte mensal é (meta − valor já guardado) dividido pelos meses restantes até o prazo, recalculado a cada mês.

**Comandos**:
- `CreateSavingsBox` levanta SavingsBoxCreated
- `UpdateSavingsBox` levanta SavingsBoxUpdated
- `CloseSavingsBox` levanta SavingsBoxClosed
- `RecordSavingsBoxYield` levanta SavingsBoxBalanceUpdated

### FixedBill

FixedBill tem ciclo de vida próprio, do cadastro feito pelo usuário. O app sugere contas fixas ao perceber padrões nas transações que lê de Ingestion como conformista, e a sugestão só vira FixedBill pelo cadastro. A conta fixa fica paga no mês por consistência eventual: FixedBill reage quando chega de Ingestion a transação do pagamento correspondente vinda do Open Finance. O valor da conta ainda a pagar no mês é uma consequência no DailyLimit, que reage por consistência eventual ao que Goals entrega; o cumprimento das contas do mês chega ao Avatar por consistência eventual. O usuário edita ou remove a conta (UpdateFixedBill, RemoveFixedBill); a conta removida não é apagada e não reage mais. Ao ser cadastrada ou editada, a conta procura o pagamento do mês já importado. Passado o dia do vencimento sem pagamento, a conta levanta FixedBillOverdue.

- **Entidade Raiz**: FixedBill
- **Fronteira de consistência**: Os dados de uma conta fixa cadastrada e a sua situação no mês (a pagar ou paga) são mantidos consistentes na mesma transação.

**Invariantes**:
- Uma conta fixa só passa a existir quando o usuário a cadastra; a sugestão do app não a cria sozinha.

**Comandos**:
- `RegisterFixedBill` levanta FixedBillRegistered
- `UpdateFixedBill` levanta FixedBillUpdated
- `RemoveFixedBill` levanta FixedBillRemoved

### SavingsGroup

SavingsGroup representa o dinheiro que o banco informa sob um mesmo nome de investimento e como esse total se divide entre as caixinhas e uma parte fora das caixinhas. Reage por consistência eventual às posições de Ingestion com o nome do grupo: aplicação ou resgate novo vira um movimento sem caixinha, e o resto da mudança é rendimento. O usuário atribui cada movimento a uma caixinha ou ao fora (AssignGroupMovement), ou dividi-lo antes (SplitGroupMovement). A caixinha reage às partes que o grupo publica; se ela recusar, o que o grupo segurou volta. O usuário pode mover um valor entre o fora e uma caixinha (MoveGroupShare), sem mudar o total; a caixinha fica com a parte nova como numa edição, sem aporte nem rendimento (§48). O usuário pode desligar o grupo (RemoveSavingsGroup): ele fica vazio e desligado, as caixinhas voltam a ser manuais, e o mesmo nome pode ser ligado de novo (§47).

- **Entidade Raiz**: SavingsGroup
- **Fronteira de consistência**: As posições lidas, as partes das caixinhas, a parte fora e os movimentos sem caixinha de um grupo são mantidos consistentes na mesma transação.

**Invariantes**:
- A soma das partes das caixinhas, da parte fora das caixinhas e dos movimentos ainda sem caixinha é igual ao total que o banco informa sob o nome do grupo.
- Há no máximo um grupo por nome de investimento.
- O rendimento é dividido entre as partes na proporção do que cada uma tem.
- Um grupo desligado não tem posições, partes, parte fora nem movimentos, e ignora as posições do banco.

**Comandos**:
- `CreateSavingsGroup` levanta SavingsGroupCreated
- `AssignGroupMovement` levanta GroupMovementAssigned
- `SplitGroupMovement` levanta GroupMovementSplit
- `MoveGroupShare` levanta GroupShareMoved
- `RemoveSavingsGroup` levanta SavingsGroupRemoved
