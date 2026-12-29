# Contexto do modelo para IA de código

> Gerado e regenerável a partir de `docs/kit/model.json`. Não edite à mão; reexporte o modelo para atualizar.

## Índice

- [Visão geral do kit](docs/kit/README.md)
- [Decisões do usuário na modelagem (as perguntas do DIA e as respostas escolhidas)](docs/kit/modeling-decisions.md)
- [Ubiquitous Language (a espinha-guardrail)](docs/kit/ubiquitous-language.md)
- [Context Map (relações entre Bounded Contexts)](docs/kit/context-map.md)
- [Fluxo de Domain Events](docs/kit/event-flow.md)
- [Guia de arquitetura (postura DDD + mapa estrutural)](docs/kit/architecture.md)
- [Modelo em JSON (dados exatos: ids, atributos, consumidores)](docs/kit/model.json)

### Por Bounded Context

- [Ingestion](docs/kit/contexts/ingestion/README.md)
- [Daily Limit](docs/kit/contexts/daily-limit/README.md)
- [Goals](docs/kit/contexts/goals/README.md)
- [Wealth and Retirement](docs/kit/contexts/wealth-retirement/README.md)
- [Avatar](docs/kit/contexts/avatar/README.md)
- [On-Demand AI](docs/kit/contexts/ai-advisor/README.md)
- [Credentials](docs/kit/contexts/credentials/README.md)

## Por onde começar

1. Leia a Ubiquitous Language e o Context Map: eles dão os nomes e as fronteiras de todo o código.
2. Crie um módulo por Bounded Context, com o nome dele.
3. Em cada módulo, escreva primeiro um teste para cada invariante dos Aggregates (em `docs/kit/contexts/<contexto>/aggregates.md`) e depois o código que faz os testes passarem.
4. Ligue os módulos pelos Domain Events de `docs/kit/event-flow.md` e pela descrição de cada um, na tabela abaixo do diagrama: ela diz o que vem depois, inclusive dentro do mesmo Aggregate, que o diagrama não desenha. Siga esse fluxo de eventos. Quando ele liga dois contextos que o Context Map não liga, a ligação vale, porque já foi aprovada no modelo; registre-a em DECISIONS.md.
5. Quando precisar do dado exato (ids, atributos, consumidores), leia o `docs/kit/model.json`.

## Guardrails

- MUST: use os termos da Ubiquitous Language exatamente como nomes de classes, métodos e módulos.
- NEVER: traduza a Ubiquitous Language. Os termos são canônicos em qualquer idioma da prosa.
- NEVER: unifique termos iguais de Bounded Contexts diferentes. O mesmo nome em dois contextos são dois conceitos, cada um no módulo do seu contexto.
- MUST: respeite as fronteiras de cada Aggregate — altere um só Aggregate por transação, dentro da sua fronteira de consistência; ler outros Aggregates para conferir antes de decidir é permitido.
- MUST: referencie outros Aggregates por identidade (por id), nunca por objeto (regra 3, Cap. 10).
- MUST: mudança que cruza a fronteira de um Bounded Context é proposta, não edição. Pare, descreva a mudança e espere o ok antes de mexer no outro contexto.
- MUST: trate cada invariante do modelo como um teste — ela deve falhar quando a regra for violada. A regra que a descrição de um Aggregate traz também ganha teste, cumprida como a descrição diz: conferida antes do comando, ou depois, pela reação ou pela chamada.
- MUST: cada Aggregate carrega uma versão, e o Repository dele só grava o Aggregate se ninguém o gravou depois da leitura (concorrência otimista); cada regra de unicidade ou de limite, seja invariante ou da descrição de um Aggregate, ganha um teste com duas chamadas simultâneas.
- MUST: quando um Aggregate segura uma vaga ou uma contagem (vagas, estoque, capacidade) para uma operação de outro Aggregate que ainda não aconteceu, o que foi segurado volta se essa operação não acontecer, por desistência ou falha.
- MUST: a consistência eventual exige que todo Domain Event chegue a quem reage a ele e que a reação que falha seja refeita, não descartada.
- MUST: a reação aguenta receber o mesmo evento duas vezes, e a recusa por regra não é refeita.
- MUST: a descrição do domínio (a seção "Descrição do domínio" do `docs/kit/README.md`) é a fonte do modelo. Siga o modelo; onde uma regra dele contradisser a descrição, siga a descrição; onde a descrição pedir algo que o modelo não diz, implemente o que ela pede dentro dos contextos e Aggregates do modelo. Registre cada um desses casos em DECISIONS.md, na raiz do projeto e fora dos arquivos do kit, antes de escrever o código, e repita-os na sua mensagem final.
- MUST: cada resposta em `docs/kit/modeling-decisions.md` é uma regra do domínio que o usuário deu durante a modelagem. Implemente-a como as outras regras do modelo. No ponto que ela decide, a resposta vale mais que a descrição, porque muitas respondem justamente a uma contradição da descrição.
- MUST: onde o modelo e a descrição deixam algo em aberto, decida pela opção mais provável. Registre a decisão em DECISIONS.md, junto com os casos em que seguiu a descrição, e avise na sua mensagem final com a frase "Decidi X porque Y; se não concordar, me diga e eu troco."

## Ordem de leitura

Carregue sob demanda, nesta ordem: 1º a descrição do domínio (no começo do `docs/kit/README.md`); 2º Ubiquitous Language; 3º invariantes e Domain Events; 4º diagramas Mermaid (texto); 5º SVG (só para humanos).

Estilo arquitetural (CQRS, event-driven vs in-process, monolito vs serviços) e stack são decisão sua — este kit não os prescreve (Vernon, Cap. 4).
