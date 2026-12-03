# Numbers in a write-up

A model is calculated exactly, and then someone writes about it: a memo to a partner, an answer in a chat, the description of a pull request. Each number in it is typed by hand, and nothing checks that it is the model's. This page is a write-up whose numbers Forge fills in and checks: each number is a link to the result it is, `forge calculate` writes it, and `forge validate` fails when the model has changed and the number has not ([ADR-085](../architecture/ADR-085-EVERY-NUMBER-HAS-A-RECEIPT.md)).

The commands run on the bagel shop of [lesson 1](01-first-ten-minutes.md), in [`examples/bagel/`](../../examples/bagel/), from the folder that holds `examples/`. The write-up goes beside the model, in `examples/bagel/memo.md`.

## A number is a link to its result

Write the number as a Markdown link: its text is the number, and its destination is the model, with the result's name after the `#`. Where you do not know the number yet, write `?`. A scenario goes in the link's query, `?scenario=rainy_year`.

```markdown
<!-- examples/bagel/memo.md -->
# Bagel Lune: should we open?

The plan makes [786](bagel.yaml#year.profit) in the first year, a margin of
[?](bagel.yaml#year.margin) on [?](bagel.yaml#year.revenue) of sales. The
worst month makes [?](bagel.yaml#year.worst_month_profit).

A rainy year makes [?](bagel.yaml?scenario=rainy_year#year.profit), so the
shop needs a cushion before it opens.
```

Rendered, a reader sees the numbers, and each one links to the model it came from. The path is read from the write-up's folder, so `bagel.yaml` is the one beside `memo.md`. A name is what an `expect:` may name ([FEATURES.md](../FEATURES.md)): an input, a formula, a game's result, `@costs.flour_per_kg` from an included file.

## forge calculate fills them in

A file ending `.md` is a write-up. `forge calculate` calculates each model it links to, in memory, and writes each number into the write-up. The models are not written.

```text
$ forge calculate examples/bagel/memo.md
✅ Wrote 4 numbers of 5 from 1 model
   line 4  bagel.yaml#year.margin
      Written: ?
      Forge:   0.2%
   line 7  bagel.yaml?scenario=rainy_year#year.profit
      Written: ?
      Forge:   -71,197.20
```

```markdown
<!-- examples/bagel/memo.md, after forge calculate -->
The plan makes [786](bagel.yaml#year.profit) in the first year, a margin of
[0.2%](bagel.yaml#year.margin) on [386,827.45](bagel.yaml#year.revenue) of sales. The
worst month makes [-7,935.53](bagel.yaml#year.worst_month_profit).

A rainy year makes [-71,197.20](bagel.yaml?scenario=rainy_year#year.profit), so the
shop needs a cushion before it opens.
```

The number's own text is its format. A `?` is written in the result's `format:` when it has one (`year.margin` is `0.0%`), and otherwise with two decimals. The profit was written as `786`, with no decimals, and Forge kept it: 786.32 rounded to no decimals is 786, so it is right. Change `386,827.45` to `386,827` and Forge keeps that too. A number may have a minus sign, `,` between thousands, decimals and a `%`; a currency sign or a word goes outside the link: `$[786](bagel.yaml#year.profit)`.

## forge validate: the model changed

Raise the price, and every number in the memo is now out of date:

```text
$ forge edit examples/bagel/bagel.yaml --set assumptions.price_per_dozen=17
✅ Wrote bagel.yaml (as it was: examples/bagel/bagel.yaml.bak)
```

```text
$ forge validate examples/bagel/memo.md
❌ 5 of 5 numbers are not what their models give
   line 3  bagel.yaml#year.profit
      Written: 786
      Forge:   24,334
   line 7  bagel.yaml?scenario=rainy_year#year.profit
      Written: -71,197.20
      Forge:   -53,032.42
Error: Validation error: 5 of 5 numbers are not what their models give
```

A number is right when its text is exactly what Forge would write in that format, so there is no tolerance to choose: what the reader sees is checked to the digits the reader sees. `forge validate` exits 1, so it can be the gate of [a pipeline](pipeline.md), with the models: `forge validate examples/bagel/bagel.yaml examples/bagel/memo.md`.

```text
$ forge calculate examples/bagel/memo.md
✅ Wrote 5 numbers of 5 from 1 model
```

```text
$ forge validate examples/bagel/memo.md
✅ 5 numbers are what their models give (1 model)
```

Forge fills in numbers, not words. With the price at 17 the rainy year still loses money, so the sentence around it holds; a sentence that said "the shop loses money in its first year" would now be wrong. That is why `forge calculate` lists each number it changed, with its line: read those sentences again.

## A link to the model in Studio

`forge calculate examples/bagel/memo.md --studio-link` adds, at the end of the write-up, a link that opens the model in [Forge Studio](studio.md), with the files it includes. The model travels in the link after the `#`, so a reader with nothing installed sees the figures, and no server sees the model. Forge rewrites the link whenever it fills in the numbers, and `forge validate` fails on one that is older than the model. It is added only when asked for, because it carries the whole model to whoever reads the write-up.

## With an AI

An agent can write its answer the same way: `[?](bagel.yaml#year.profit)` wherever a number goes. The MCP tool `forge_calculate` takes the answer as `markdown` (or a `.md` `file_path`) and gives back the text with every number filled in, and `forge_validate` checks one; the REST API's `/api/v1/calculate` and `/api/v1/validate` take the same ([MCP.md](../MCP.md)). Every number the user reads is then Forge's, and each is a link to where it came from. [Forge with an AI](ai.md) has the setup.

## Your turn

Add a sentence on the tourist summer to the memo, with its profit as `[?]`, and fill it in. What does the shop make in that scenario, at 17 a dozen, to the dollar?

<details>
<summary>Answer</summary>

```markdown
<!-- examples/bagel/summer.md -->
A tourist summer makes [0](bagel.yaml?scenario=tourist_summer#year.profit).
```

```text
$ forge calculate examples/bagel/summer.md
   line 1  bagel.yaml?scenario=tourist_summer#year.profit
      Forge:   110,344
```

`110,344`: written as `0`, with no decimals, so Forge writes it to the dollar.

</details>
