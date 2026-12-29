# Credentials — Aggregates

### Credential

Credential tem ciclo de vida próprio, configurado pela interface. Ingestion obtém o segredo pela chamada ao serviço que Credentials expõe, sem guardá-lo. O comando RemoveCredential apaga o registro e o segredo do cofre; remover a credencial do Open Finance apaga também a lista de conexões.

- **Entidade Raiz**: Credential
- **Fronteira de consistência**: O registro de uma credencial configurada pela interface e a referência ao segredo no cofre do sistema operacional são mantidos consistentes na mesma transação.

**Invariantes**:
- Uma credencial é do Open Finance.
- O segredo da credencial é guardado exclusivamente no Keychain ou Credential Manager do sistema operacional.

**Comandos**:
- `ConfigureCredential` levanta CredentialConfigured
