# Decisões do usuário na modelagem

Estas são as perguntas que o DIA fez durante a modelagem, com a resposta que o usuário escolheu em cada uma. Cada resposta é uma regra do domínio.

## Subdomains

### Como o app fica sabendo das suas contas fixas do mês, como aluguel e assinaturas: você as cadastra no app, ou ele as reconhece sozinho nas transações que vêm do Open Finance?

Resposta: Eu cadastro no APP. No entento, ele pode sugerir contas fixas ao perceber padrões.

### Os seus investimentos e ações chegam ao app pelo Open Finance, junto com contas e cartões, ou você os registra à mão?

Resposta: Vêm do Open Finance, junto com contas e cartões (sugestão do DIA)

## Bounded Contexts

### As metas de longo prazo que o app acompanha são as mesmas caixinhas com meta e prazo, ou são outra coisa, como o plano de aposentadoria?

Resposta: São coisas diferentes: a caixinha tem meta, prazo e aporte mensal, e a aposentadoria é um plano calculado a partir de um questionário (sugestão do DIA)

## Aggregates

### No cálculo do limite diário, entram só as receitas, contas fixas e aportes que ainda vão acontecer até o fim do mês, ou também os do mês que já aconteceram e já estão refletidos no saldo?

Resposta: Só os que ainda vão acontecer no mês; os já ocorridos já estão no saldo (sugestão do DIA)

### Como se chega ao aporte mensal de uma caixinha?

Resposta: O que falta para a meta dividido pelos meses até o prazo, recalculado todo mês (sugestão do DIA)

### Quais estados o avatar tem, e o que leva a cada um?

Resposta: Três estados: bem quando o limite do dia e as metas e contas do mês estão cumpridos, atenção quando um dos dois falhou, mal quando os dois falharam (sugestão do DIA)

### Como o app sabe que uma conta fixa do mês foi paga?

Resposta: O app reconhece a transação do pagamento que chega pelo Open Finance (sugestão do DIA)

### Como o app sabe que o aporte do mês numa caixinha foi feito?

Resposta: O app reconhece a transferência nas transações do Open Finance

### A taxa de retirada usada no plano de aposentadoria é informada pelo usuário no questionário ou é um valor fixo do app?

Resposta: O usuário informa a taxa de retirada no questionário (sugestão do DIA)

### A média histórica de cada categoria considera os gastos de quantos meses anteriores?

Resposta: Os últimos 3 meses (sugestão do DIA)

### Dois gastos em dinheiro físico registrados à mão com a mesma data, o mesmo valor e a mesma descrição contam como duplicados?

Resposta: Não: a deduplicação vale só para o que vem do Open Finance (sugestão do DIA)

## Domain Events

### O limite diário é recalculado uma vez por dia, na virada do dia, ou sempre que mudam o saldo, as contas fixas ou os aportes?

Resposta: Sempre que mudam os valores-base (saldo, contas fixas, aportes) e também na virada do dia (sugestão do DIA)
