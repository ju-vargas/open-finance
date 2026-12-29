# Avatar — Aggregates

### Avatar

Avatar guarda só o seu estado e interpreta resultados sem calculá-los. O cumprimento do limite chega do DailyLimit, e o das metas e contas do mês chega de Goals; Avatar reage a eles por consistência eventual, como conformista, segundo o Context Map. As pendências do mês são as contas atrasadas (FixedBillOverdue) e os aportes perdidos (ContributionMissed); o pagamento, o aporte, a remoção da conta ou o encerramento da caixinha tiram a pendência. O Avatar não levanta eventos.

- **Entidade Raiz**: Avatar
- **Fronteira de consistência**: O estado e a cor do avatar e o cumprimento que os determina são mantidos consistentes na mesma transação.

**Invariantes**:
- O avatar tem três estados: bem, atenção e mal.
- O avatar fica bem quando o limite do dia e as metas e contas do mês estão cumpridos, em atenção quando um dos dois falhou e mal quando os dois falharam.
