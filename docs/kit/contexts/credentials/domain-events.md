# Credentials — Domain Events

## Credential

#### CredentialConfigured

**Comando**: `ConfigureCredential`

O usuário configurou pela interface a credencial do Open Finance, guardada só no Keychain ou Credential Manager. Ingestion obtém o segredo chamando a operação GetSecret do serviço de Credentials quando precisa, sem consumer.

**Payload**:
- `credentialId: CredentialId`
- `occurredOn: DateTime`
- `provider: CredentialProvider`

**Consumidores**:
- Nenhum Aggregate do modelo reage a este evento; o que vem depois, se houver, está na descrição acima.
