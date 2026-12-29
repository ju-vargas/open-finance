# Finanças

Aplicativo de computador que responde todo dia a uma pergunta: **quanto dá para gastar hoje sem comprometer as contas, as caixinhas e a aposentadoria?**

Ele lê as contas, os cartões e os investimentos pelo Open Finance, soma os gastos em dinheiro que você registra e calcula o limite do dia. Os dados ficam num banco cifrado no seu computador: não há servidor nem cadastro no app.

É um projeto pessoal, escrito em Rust com [Dioxus](https://dioxuslabs.com/), em português.

## Como o limite do dia é calculado

```
  saldo das contas correntes + dinheiro na carteira
− faturas do cartão
+ receitas que ainda vão cair
− contas fixas a pagar
− aportes das caixinhas a fazer
= dinheiro disponível  ÷  dias que faltam  =  limite de hoje
```

- **Um gasto** reduz o limite de hoje. O que passar dele é dividido pelos dias seguintes.
- **Cada receita só conta a partir do dia em que é esperada.** O app faz a conta para vários prazos, como até a próxima receita e até o fim do mês, e usa o menor resultado.
- **O que não é gasto fica de fora:** transferência entre as próprias contas, pagamento de fatura e aplicação.

A tela inicial abre a conta linha por linha, com os valores do dia.

## O que há em cada tela

| Tela | Para que serve |
| --- | --- |
| Início | O limite de hoje, o avatar que mostra se o mês vai bem e o que ainda vence até o fim do mês |
| Dinheiro | Registrar gastos em dinheiro e quanto há na carteira |
| Extrato | Tudo o que veio do banco, mês a mês |
| Calendário | O gasto e o limite de cada dia, o resumo do mês e a previsão do próximo |
| Receitas | O salário e as outras receitas esperadas |
| Cartão | A fatura aberta, as próximas, as parcelas e quanto ainda cabe |
| Contas fixas | As contas do mês, com sugestões a partir do extrato |
| Categorias | Para onde foi o dinheiro, comparado com a média dos 3 meses anteriores |
| Patrimônio e caixinhas | Os investimentos por tipo e as reservas com meta e prazo |
| Aposentadoria | Um plano a partir de 6 perguntas |
| IA | Conversar com o Claude sobre um resumo sem nomes, só quando você pede |
| Configurações | A credencial e as conexões do Open Finance |

## Privacidade

- **O banco de dados** é cifrado com SQLCipher. A chave dele e a credencial do Open Finance ficam só no cofre do sistema (Keychain, Credential Manager ou Secret Service).
- **O app só acessa a rede em dois casos:** para ler os dados pela API da Pluggy e, quando você faz uma pergunta na aba IA, para falar com o Claude.
- **O que vai para o Claude** são totais arredondados, com rótulos no lugar dos nomes ("Caixinha 1"), e a pergunta que você escreveu. Nenhuma compra é enviada. O Claude roda sem acesso aos seus arquivos e pode pesquisar na web. Um botão mostra o texto exato antes do envio.
- **Os testes e os exemplos** deste repositório usam só dados fictícios.

## Como rodar

**Você precisa de:**

- [Rust](https://rustup.rs/) estável, um compilador C e Perl. O SQLCipher e o OpenSSL são compilados junto;
- no Linux, um cofre de senhas ativo (GNOME Keyring ou KWallet) e as bibliotecas da janela. No Ubuntu:

  ```sh
  sudo apt-get install libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev
  ```

O código tem suporte a Linux, macOS e Windows, mas os testes automáticos rodam só no Linux.

**Para abrir o app:**

```sh
cargo run -p ui
```

Na primeira vez, ele cria o banco e mostra um **código de recuperação**. Guarde-o: sem o código e sem o cofre do sistema, os dados se perdem.

**Para trazer os dados do banco:** conecte suas contas no [Meu Pluggy](https://meu.pluggy.ai/) e copie da tela "Acesso à API" dele o Client ID, o Client Secret e os ids das conexões para as Configurações do app. Com a credencial salva, o app sincroniza ao abrir e a cada 6 horas.

**Para usar a aba IA** (opcional): instale o [Claude Code](https://claude.com/claude-code) e entre na sua conta. Sem ele, o app monta um texto para você colar no claude.ai.

**Para experimentar sem tocar nos seus dados**, use outra pasta. Ela tem banco e chave próprios:

```sh
mkdir -p /tmp/financas-teste
FINANCAS_DATA_DIR=/tmp/financas-teste cargo run -p ui
```

## Como o código é organizado

O projeto segue o Domain-Driven Design: cada assunto (*Bounded Context*) tem o seu crate, e nenhum depende do outro. Quem os liga é o crate `app`, que entrega os eventos de um aos outros.

```mermaid
flowchart LR
  pluggy(["Open Finance<br>(Meu Pluggy)"]) --> ingestion["ingestion<br>importa e limpa"]
  credentials["credentials<br>credencial"] --> ingestion
  ingestion --> limit["daily-limit<br>limite do dia"]
  ingestion --> goals["goals<br>caixinhas e contas"]
  ingestion --> wealth["wealth<br>patrimônio e aposentadoria"]
  goals --> limit
  limit --> avatar["avatar<br>como vai o mês"]
  goals --> avatar
  limit --> ai["ai-advisor<br>resumo sem nomes"]
  goals --> ai
  wealth --> ai
  ai --> claude(["Claude<br>(só quando você pede)"])
```

| Pasta | O que tem |
| --- | --- |
| `crates/ingestion`, `daily-limit`, `goals`, `wealth`, `avatar`, `ai-advisor`, `credentials` | As regras de cada assunto, sem banco, rede nem tela |
| `crates/app` | Os serviços que a tela chama e a entrega dos eventos |
| `crates/adapters` | Banco cifrado, cofre do sistema, Pluggy e Claude Code |
| `ui` | As telas |
| `docs/kit` | O modelo do domínio, os diagramas e o vocabulário |
| `tools` | Os scripts que geram os documentos de `docs/kit` |

Os termos do domínio ficam em inglês no código (`DailyLimit`, `SavingsBox`), e a prosa e as telas, em português.

## Testes

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
```

O GitHub Actions roda os três em cada pull request, com uma auditoria de segurança das dependências. Os testes marcados com `#[ignore]` usam serviços reais e só rodam à mão.

## Por onde ler

| Se você quer | Leia |
| --- | --- |
| Entender o código e mexer nele | [PROGRAM.md](PROGRAM.md): os crates, as telas, os fluxos, o banco e as regras de segurança |
| Saber por que algo é assim | [DECISIONS.md](DECISIONS.md): as decisões, com índice por assunto |
| Conhecer o domínio | [docs/kit/README.md](docs/kit/README.md): a descrição completa e o modelo |
| Entender um termo | [Ubiquitous Language](docs/kit/ubiquitous-language.md) |
| Ver como os contextos se ligam | [Context Map](docs/kit/context-map.md) e [fluxo de eventos](docs/kit/event-flow.md) |
| Programar com uma IA | [AGENTS.md](AGENTS.md): as regras que ela segue. O `CLAUDE.md` e o `GEMINI.md` só apontam para ele e para o `PROGRAM.md` |

## Licença

Sem licença de uso: todos os direitos reservados.
