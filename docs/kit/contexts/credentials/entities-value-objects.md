# Credentials — Entidades e Value Objects

## Credential

#### Credential (raiz) — Entidade

Raiz do Aggregate; registro da credencial configurada pela interface, que guarda só a referência ao segredo, mantido exclusivamente no Keychain ou Credential Manager do sistema operacional.

- **Identidade**: CredentialId

**Atributos**:
- `id: CredentialId`
- `provider: CredentialProvider`
- `secretReference: string`
- `configuredAt: DateTime`

#### CredentialProvider — Value Object

Provedor da credencial: Open Finance.

**Atributos**:
- `value: string`

```mermaid
classDiagram
  direction TB
  accTitle: Aggregate Credential, no Bounded Context Credentials (Generic)
  accDescr {
    Credential é o Aggregate Root.
    Credential contém CredentialProvider (Value Object).
  }
  class ent_credentials_credential_credential["Credential"] {
    <<Aggregate Root>>
    id: CredentialId
    provider: CredentialProvider
    secretReference: string
    configuredAt: DateTime
  }
  class vo_credentials_credential_credentialprovider["CredentialProvider"] {
    <<Value Object>>
    value: string
  }
  ent_credentials_credential_credential *-- vo_credentials_credential_credentialprovider
```
