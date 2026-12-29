# Avatar — Entidades e Value Objects

## Avatar

#### Avatar (raiz) — Entidade

Raiz do Aggregate; fica bem quando limite do dia e metas e contas do mês estão cumpridos, em atenção quando um falhou e mal quando os dois falharam.

- **Identidade**: AvatarId

**Atributos**:
- `id: AvatarId`
- `state: AvatarState`
- `dailyLimitMet: boolean`
- `overdueFixedBills: List<FixedBillId>`
- `missedContributions: List<SavingsBoxId>`

#### AvatarState — Value Object

Estado do avatar e sua cor; vale bem, atenção ou mal.

**Atributos**:
- `value: string`
- `color: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Avatar, no Bounded Context Avatar (Supporting)
  accDescr {
    Avatar é o Aggregate Root.
    Avatar contém AvatarState (Value Object).
  }
  class ent_avatar_avatar_avatar["Avatar"] {
    <<Aggregate Root>>
    id: AvatarId
    state: AvatarState
    dailyLimitMet: boolean
    overdueFixedBills: List~FixedBillId~
    missedContributions: List~SavingsBoxId~
  }
  class vo_avatar_avatar_avatarstate["AvatarState"] {
    <<Value Object>>
    value: string
    color: string
  }
  ent_avatar_avatar_avatar *-- vo_avatar_avatar_avatarstate
```
