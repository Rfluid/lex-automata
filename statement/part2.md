# Trabalho 2

## Gerador de Analisadores Sintáticos

Linguagens Formais e Compiladores
Profa. Jerusa Marchi

1. Objetivo do trabalho:
   O objetivo deste trabalho é o desenvolvimento de um arcabouço (framework) para gerar
   analisadores sintáticos do tipo SLR.

   Para a construção de um gerador de analisador sintático são necessários os seguintes
   algoritmos (livro do Aho — seção 4.6. _Introduction to LR Parsing: Simple LR_):

```
(a) Algoritmos First e Follow (seção 4.4.2 do livro);
(b) Algoritmo da figura 4.32 - Closure;
(c) Algoritmo da figura 4.33 - Coleção canônica;
(d) Algoritmo 4.44 (figura 4.36) - LR Parsing;
(e) Algoritmo 4.38 - Construção da tabela do analisador SLR.
```

   Novamente o trabalho se divide em "interface de projeto" e "interface de execução". Para
   a interface de projeto, deve ser recebida como entrada uma Gramática Livre de Contexto
   e a lista de palavras reservadas (que deve ser armazenada na tabela de símbolos).

   Para esta gramática será construída a tabela de análise. Assuma que a gramática de entrada
   vem no formato:

```
<Não terminal> ::= <Corpo da produção>
```

   e que cada produção usa uma linha.

   Para a interface de execução, a entrada é a lista de tokens resultante como saída do
   analisador léxico implementado no trabalho I.

   A atualização da tabela de símbolos agora deve ser alterada da seguinte forma: se o
   lexema identificado já estiver na tabela de símbolos, deve-se retornar o token lá indicado,
   por exemplo `<for, PR>`, onde `PR` endereça a categoria léxica "Palavra-Reservada". Caso
   contrário, o lexema deve ser incluído na tabela de símbolos e o lexema retornado deve ser
   do tipo `<id, 10>` onde `10` é a linha da tabela de símbolos onde o `id` foi armazenado.

2. Formato de Entrega: o trabalho deve ser entregue via moodle até a data de 25/06 (12:00
   horas).

3. Grupos: o mesmo dos trabalhos I.

4. Apresentação: a apresentação do trabalho será nos horários de aula dos dias 29/06, 02/07,
   06/07 e 09/07 na sala INE 512. Preparem exemplos de gramáticas para compilar e também
   de sentenças de entrada (que compilem e que tenham erro).

---

## Notas de integração (parte I → parte II)

Estas notas não fazem parte do enunciado; registram como o trabalho 2 se conecta
ao trabalho 1 dentro deste arcabouço. A teoria está no
[wiki](../docs/wiki/README.md); o plano de implementação está no
[roadmap](../docs/project/roadmap.md).

- **Interface de projeto.** Entrada = um arquivo de Gramática Livre de Contexto no
  formato `<Não terminal> ::= <Corpo da produção>` (uma produção por linha,
  alternativas separadas por `|`, `&` para ε — mesma convenção de ε do trabalho 1)
  e um arquivo opcional de palavras reservadas. Saída = a tabela de análise SLR
  (ACTION/GOTO) serializável, análoga à tabela léxica do trabalho 1. Veja
  [`docs/reference/grammar-format.md`](../docs/reference/grammar-format.md).
- **Interface de execução.** Entrada = a lista de tokens `⟨lexema, padrão⟩`
  produzida pelo `lex-automata run` do trabalho 1. Saída = aceita/rejeita com a
  sequência de reduções (derivação mais à direita ao contrário) ou um erro
  sintático posicionado.
- **Tabela de símbolos.** As palavras reservadas são pré-carregadas na tabela de
  símbolos. Durante a varredura, um lexema já presente devolve o token registrado
  (`<for, PR>`); um lexema novo é inserido e devolve `<id, linha>`. Isto altera a
  saída do analisador léxico do trabalho 1 quando alimentado ao sintático.
