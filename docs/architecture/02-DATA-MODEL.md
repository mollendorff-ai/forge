# 02 - Data model

How a YAML file becomes the model Forge calculates: the file's shape, the steps that read it, the types it is read into, and the format versions that say which keys a file may use.

The user's view of the same file is [FEATURES.md](../FEATURES.md#the-model-file); the exact rules of each format are the JSON schemas in `schema/` and [schema/README.md](../../schema/README.md).

## A model file

```yaml
_forge_version: "5.4.0"          # the model format, not the Forge version (required)
_includes:                       # other files, read under a name
  - file: costs.yaml
    as: costs

assumptions:                     # a group of scalars
  price_per_dozen: {value: 16, unit: CAD, format: "$#,##0.00"}
  opening_dozens_per_day: 55     # an input in the short form (5.1.0)

months:                          # a table: columns of equal length
  month: [1, 2, 3]
  season: [0.85, 1.25, 0.8]
  dozens: "=assumptions.opening_dozens_per_day * season * 30"   # a row formula
  revenue: "=dozens * assumptions.price_per_dozen"
  flour: "=dozens * 12 / 9 * @costs.ingredients.flour_per_kg"   # a value of costs.yaml

year:
  revenue: {formula: "=SUM(months.revenue)", value: 76560}      # a result, written back

scenarios:                       # named overrides
  flour_shock:
    scalars:
      "@costs.ingredients.flour_per_kg": 1.70
```

Besides tables, groups and scenarios, a file can hold analysis sections (`monte_carlo`, `tornado`, `decision_tree`, `real_options`, `bootstrap`, `bayesian_network`), `games:` (5.5.0), `expect:` (5.6.0) and `decision:` (5.7.0, ADR-083: a choice between named options, which `forge simulate` makes on its draws, [09](09-ANALYSIS-ENGINES.md#a-decision-on-the-draws)). A file can also be several YAML documents separated by `---`, which share one namespace (ADR-052): each document's `expect:` is kept, and the file has at most one `decision:`.

## Reading a file

```mermaid
flowchart TB
    start(["parse_model(path)<br/>or parse_model_text(name, text, files)"])
    text["parse_model: read_model_text, from disk<br/>or from the files of with_files_in_memory;<br/>parse_model_text is given its text"]
    multi{"two or more<br/>--- lines?"}
    split["split into documents,<br/>each read as below,<br/>merged into one namespace"]
    yaml["read_yaml<br/>YAML to a value; a merge key<br/>(&lt;&lt;) is refused (ADR-071)"]
    finite["check_finite<br/>no .nan or .inf anywhere"]
    schema["validate_against_schema<br/>jsonschema, against the schema of<br/>the file's _forge_version (ADR-072)"]
    read["read_model<br/>each top-level key to a table,<br/>a group, a scalar, scenarios,<br/>games, expect, decision or an analysis"]
    includes["resolve_includes<br/>each included file read as one document<br/>(below), a circular include refused"]
    model(["ParsedModel"])

    start --> text --> multi
    multi -- yes --> split --> model
    multi -- no --> yaml --> finite --> schema --> read --> includes --> model
```

| Step | Code | Fails with |
| --- | --- | --- |
| Read the text | `src/parser/memory.rs` (`read_model_text`) | the file cannot be read, or is not among the files in memory (`parse_model_text` is given its text and skips this step) |
| Split documents | `src/parser/multi_doc.rs` | a name defined in two documents, naming both; a `decision:`, a network or one analysis section in two; a table and a group of one name; a document's label in a formula |
| YAML | `src/parser/merge_keys.rs` (`read_yaml`) | invalid YAML; a `<<` merge key |
| Finite numbers | `src/parser/finite.rs` | `.nan`, `.inf` |
| Schema | `src/parser/schema.rs`, `schema_reader.rs`, `schema_errors.rs` | an unknown version; a key or a value the format does not allow, with its path and a suggestion (`'formla': did you mean 'formula'?`) |
| Sections | `src/parser/model.rs` (`read_model`), `variables.rs`, `arrays.rs`, `periods.rs`, `expect.rs`, `decision.rs` | a mixed array, a bad date, a game named like a table |
| Includes | `src/parser/includes.rs` | a missing file, a circular include, one `as` that names two files (the same file named again, in each document or spelt another way, is one include) |

### Resolving the includes

`resolve_includes_from` (`src/parser/includes.rs`) reads each file of `_includes`, depth first, from one of three sources: the disk (`FileSource`); the disk behind the root's check (`CheckedFileSource`), which only checks first: `check_included_files` (`src/parser/mod.rs`) reads the model through it for `forge mcp` and `forge serve` with a root (`Root::model`) and for Studio's link to a write-up, keeps the first refusal and drops the model, and the command then reads it from the disk; or the request's files in memory (`MemorySource`, the browser), where a path is normalized (`./a/../costs.yaml` is `costs.yaml`).

```mermaid
flowchart TB
    start(["a model with _includes<br/>(each entry has file: and as:)"])
    seen{"this file already<br/>in visited?"}
    circular(["refused: Circular dependency detected"])
    add["add the file to visited, the chain being read<br/>(its canonical path, or its normalized name in memory)"]
    twice{"one as names<br/>two files?"}
    twicerr(["refused: Include namespace names two files"])
    next{"another include?"}
    again{"its as already read?<br/>(the same file named again)"}
    path["its path: the including file's folder + file:"]
    exists{"the source has it?<br/>(with a root: inside it)"}
    missing(["refused: Included file not found,<br/>or the root's refusal"])
    parse["read it: read_yaml, then parse_v1_model<br/>(finite numbers, the schema, its sections)"]
    decision{"it has a decision:?"}
    nodecision(["refused: a decision belongs<br/>to the model simulated (ADR-083)"])
    nested{"it has _includes<br/>of its own?"}
    recurse["resolve its includes the same way,<br/>with the same visited"]
    store["store it in resolved_includes<br/>under its as name"]
    leave["take the file off visited"]
    done(["the model, its includes resolved;<br/>their names read @as.name"])

    start --> seen
    seen -- yes --> circular
    seen -- no --> add --> twice
    twice -- yes --> twicerr
    twice -- no --> next
    next -- yes --> again
    again -- yes --> next
    again -- no --> path --> exists
    exists -- no --> missing
    exists -- yes --> parse --> decision
    decision -- yes --> nodecision
    decision -- no --> nested
    nested -- yes --> recurse --> seen
    recurse -. "resolved" .-> store
    nested -- no --> store --> next
    next -- no --> leave --> done
```

`visited` holds the chain being read: a file goes on it before its includes are read and comes off after them, so only a file that includes itself, through its includes, is circular. A file two includes reach is read for each, with its own includes, and is no cycle. A model that reads more than 1,000 included files, counting a file once for each include that reaches it, is refused: include a shared file under one name.

The schemas are embedded in the binary (`include_str!` in `src/parser/schema_reader.rs`) and compiled once. They check the shape of a file. Whether a formula's names exist, and whether its stored results are current, is checked later, by the calculator and `forge validate`.

## How a top-level key is read

`read_model` in `src/parser/model.rs` looks at each key once, in the file's order. The order of these tests matters: a group and a table are told apart by their contents, not their names.

```mermaid
flowchart TB
    key["a top-level key"] --> special{"_forge_version<br/>or _name?"}
    special -- yes --> skip["skipped"]
    special -- no --> analysis{"monte_carlo, tornado, decision_tree,<br/>real_options, bootstrap,<br/>bayesian_network?"}
    analysis -- yes --> noted["noted in model.analyses;<br/>its command reads the section<br/>(bayesian_network is also read<br/>into model.network)"]
    analysis -- no --> games{"games, from 5.5.0?"}
    games -- yes --> parsegames["games::parse_games"]
    games -- no --> expect{"expect, from 5.6.0?"}
    expect -- yes --> parseexpect["model.expect"]
    expect -- no --> decision{"decision, from 5.7.0?"}
    decision -- yes --> parsedecision["decision::parse_decision,<br/>model.decision"]
    decision -- no --> inc{"_includes?"}
    inc -- yes --> parseinc["model.includes"]
    inc -- no --> scen{"scenarios, and its entries<br/>hold numbers or scalars:?"}
    scen -- yes --> parsescen["model.scenarios"]
    scen -- no --> num{"a number,<br/>or a date (5.4.0)?"}
    num -- yes --> input["an input scalar"]
    num -- no --> map{"a mapping"}
    map --> one{"one scalar:<br/>value: or formula:<br/>and no list?"}
    one -- yes --> scalar["a scalar"]
    one -- no --> table{"a list, or a value: list,<br/>or a period column?"}
    table -- yes --> tbl["a table"]
    table -- no --> group{"nested scalars?"}
    group -- yes --> grp["a group of scalars,<br/>named group.key"]
    group -- no --> formulas["a table of formula columns"]
```

A group's scalars are stored flat under their full dotted name (`assumptions.price_per_dozen`); there is no group type. A table keeps its data columns and its row formulas in two maps and remembers the order they came in, so an export and a write-back keep the file's column order.

## The types

In `src/types.rs`, with how a scenario or a simulation sets an input in `src/types/overrides.rs`, and a decision and its options in `src/types/decision.rs` (`Decision`, `DecisionOption`).

```mermaid
classDiagram
    class ParsedModel {
        tables: IndexMap~String, Table~
        scalars: IndexMap~String, Variable~
        scenarios: HashMap~String, Scenario~
        includes: Vec~Include~
        resolved_includes: HashMap~String, ResolvedInclude~
        games: IndexMap~String, Game~
        analyses: Vec~String~
        expect: Vec~Expected~
        network: Option~WrittenNetwork~
        decision: Option~Decision~
        documents: Vec~String~
        source: Option~PathBuf~
        override_scalar()
        set_input()
    }
    class Table {
        name: String
        columns: IndexMap~String, Column~
        row_formulas: IndexMap~String, String~
        formula_metadata: IndexMap~String, Metadata~
        row_count()
        column_names()
    }
    class Column {
        name: String
        values: ColumnValue
        metadata: Metadata
    }
    class ColumnValue {
        <<enumeration>>
        Number(Vec~f64~)
        Text(Vec~String~)
        Date(Vec~String~)
        Boolean(Vec~bool~)
        Blanks(Vec~Option~f64~~)
        Mixed(Vec~CellValue~)
    }
    class CellValue {
        <<enumeration>>
        Number(f64)
        Text(String)
        Boolean(bool)
        Empty
    }
    class Variable {
        path: String
        value: Option~f64~
        formula: Option~String~
        metadata: Metadata
        is_date: bool
    }
    class Metadata {
        unit, notes, source
        validation_status, last_updated
        better, format
    }
    class Scenario {
        overrides: HashMap~String, f64~
        description: Option~String~
        dates: BTreeSet~String~
        expect: Vec~Expected~
    }
    class Include {
        file: String
        namespace: String
    }
    class ResolvedInclude {
        include: Include
        resolved_path: PathBuf
        model: ParsedModel
    }
    ParsedModel "1" *-- "*" Table
    ParsedModel "1" *-- "*" Variable
    ParsedModel "1" *-- "*" Scenario
    ParsedModel "1" *-- "*" Include
    ParsedModel "1" *-- "*" ResolvedInclude
    ResolvedInclude --> ParsedModel : an included file is a whole model
    Table "1" *-- "*" Column
    Column --> ColumnValue
    ColumnValue --> CellValue : a Mixed column's rows
    Column --> Metadata
    Variable --> Metadata
```

Points that are easy to miss:

- **A value is an `f64`.** A date is its day number with `is_date` set (ADR-054, ADR-060); a text or a boolean exists only in a table column or inside a formula. A scalar holds one number.
- **A formula scalar's stored `value` is never read.** The calculator clears it before calculating (`calculate_cells` in `src/core/array_calculator/mod.rs`): a stored result is a cache for people and `git diff`, not an input.
- **`Blanks` is data only.** A `null` in a column of numbers (5.3.0, ADR-059); a formula never produces an empty cell. Arithmetic and comparison read one as 0; aggregates skip it, so the average of 10, an empty cell and 30 is 20, `COUNTA` leaves it out and `COUNTBLANK` counts it.
- **`Mixed` is a formula's, and a column of data's too, from 5.7.0.** A row formula whose rows give values of more than one kind (`=IF(n > 3, "big", n)`: text in some rows, numbers in others) is `ColumnValue::Mixed`, each row a `CellValue` kept as it was given, as a cell is in Excel; a formula column of one kind is `Number`, `Text` or `Boolean` (`ColumnValue::from_cells` in `src/types.rs`, roadmap E-MIXED-FORMULA-COLUMN). A column of data may be Mixed as well (`v: ['n/a', 100, 200]`: `SUM` is 300, `COUNT` 2, `COUNTA` 3, as in Excel), and a `null` in it is `CellValue::Empty`, an empty cell that a formula never gives (ADR-095, roadmap F-MIXED-DATA-COLUMN). A data column of one kind is read as before.
- **An included file is a whole `ParsedModel`**, kept in `resolved_includes` by its `as` name and calculated first. A formula reads it as `@costs.ingredients.flour_per_kg`; a scenario can override it under the same name.
- **`ParsedModel` derives `Serialize`.** forge-wasm's `model` tool and several MCP answers return parts of it as JSON.

## Names

| A formula writes | It means | Resolved in |
| --- | --- | --- |
| `assumptions.price_per_dozen` | The scalar with that full name | `src/core/array_calculator/names.rs` |
| `price_per_dozen` | In order: the scalar of the formula's own group with that name, a top-level scalar with that name, the one scalar in any group whose last part it is (an error if there are several) | `src/core/array_calculator/names.rs` |
| `revenue` in a row formula | The current row of the table's own column | `src/core/array_calculator/mod.rs` (`evaluate_in_context`) |
| `months.revenue` | Another table's column: the current row in a row formula, the whole column in an aggregate (ADR-058) | `src/core/array_calculator/whole_column.rs` |
| `@costs.ingredients.flour_per_kg` | A scalar of the file included as `costs` | `src/core/array_calculator/includes.rs` |
| `price_war.equilibria` | A game's result, named under the game (ADR-068) | `src/core/array_calculator/games.rs` |

Names are Unicode (`hypothèses.coût_unitaire`, `假设.单价`): anything that matches a name must use `char::is_alphanumeric`, never an ASCII class.

## Format versions

Every file states the format it is written in. A newer format only adds; a file of an older format reads exactly as before. `forge upgrade` moves a file to a newer one, and the writer writes in the file's own format (a date as a date only from 5.4.0).

| Format | Adds | Decision |
| --- | --- | --- |
| 1.0.0 | Scalars only | ADR-014 |
| 5.0.0 | Tables, row formulas, includes, the analysis sections | ADR-014 |
| 5.1.0 | Plain-number inputs and `{formula: ...}` without `value: null` | ADR-051 |
| 5.2.0 | Period columns (`{start: 2026-12, count: 300, unit: month}`) | ADR-053 |
| 5.3.0 | The empty cell, `null` in a number column | ADR-059 |
| 5.4.0 | A date as a scalar; `format:` beside `unit:` | ADR-060, ADR-061 |
| 5.5.0 | `games:` | ADR-068, ADR-073 |
| 5.6.0 | `expect:`, at the top and in each scenario | ADR-074 |
| 5.7.0 | `decision:`, a choice between named options (a group of that name is refused from this format) | ADR-083 |

[10 - Extending Forge](10-EXTENDING-FORGE.md#add-a-key-or-a-model-format-version) lists every place a new format version touches.

## Writing results back

`forge calculate` (without `--dry-run`) writes each formula scalar's result into its `value:`, rounded to 15 significant digits as Excel shows it, and changes nothing else in the file: comments, quotes, blank lines and key order stay byte for byte (ADR-051).

```mermaid
sequenceDiagram
    participant Core as calculate_core
    participant W as writer::write_calculated_results
    participant IP as writer::in_place
    participant V as in_place::verify
    participant F as model.yaml

    Core->>W: path, calculated ParsedModel
    W->>F: read the text
    W->>IP: edit each result's line, document by document
    IP->>V: read the edited text back
    V-->>IP: only the values changed?
    alt nothing else changed
        W->>F: write model.yaml.bak (the command line only),<br/>then the new text (only if a value changed)
    else a layout the editor does not handle
        W-->>Core: error, the file left as it was
    end
```

Table columns are never written back: a row formula's results are recalculated each time. Under a scenario (`--scenario`) nothing is written, since the file holds the base case; nor at plan (`--plan`), whose figures are not the model's.

## Changing the model's text

Results are one kind of write; a change to the model itself (a new input value, a new formula, an added or deleted input, formula or column, a name renamed, an input made uncertain or certain again) is another. `src/edit/` makes those (ADR-075), for `forge edit`, the MCP tool `forge_edit` and forge-wasm's `edit`:

```mermaid
flowchart LR
    req["changes, each named and typed:<br/>set_value, set_formula, add, delete,<br/>rename, make_uncertain, make_certain,<br/>add_strategy, delete_strategy,<br/>set_habit,<br/>add_player, delete_player, insert,<br/>add_threshold<br/>(in the model, or @alias.name in an include)"] --> text["edit/text.rs<br/>find the place in yaml-edit's<br/>lossless tree, write in the file's style"]
    text --> check["edit/check.rs<br/>read the model back: valid, with<br/>that change and nothing else?"]
    check -- yes --> out["the new text of each changed file<br/>(forge edit writes it, with a .bak;<br/>forge_edit with none)"]
    check -- no --> none["no file changes; the message says why"]
```

Every byte outside a change stays as it was, comments included. `edit` never writes results; `forge calculate` does.

- **`rename`** (`edit/rename/`) renames a scalar, a group, a table or a column, a game, a player or a strategy (`rename/game.rs`), and every name that reads it, in every file of the model, a game's results included (`price_war.dominated.lune.hold`). What a name in a formula reads is found by the calculator's own reader, so a short name is written again short unless, renamed, it would read something else. Names outside formulas (a scenario's, an expectation's, a simulation's output and correlated inputs, a tornado's output and inputs, a network's prior formula, a decision's `maximize:` or `minimize:` objective and the inputs its options set) are renamed too. `decision` is not among the section names, so a group called `decision` in a file before 5.7.0 is renamed as any group is; from 5.7.0 `check_decision` (`parser/schema.rs`) refuses such a group. The model read back must read the same things, renamed.
- **`make_uncertain` and `make_certain`** (`edit/uncertain.rs`, ADR-076) turn an input into a distribution, its value kept as the plan, and back. A model with no `monte_carlo:` block gets one, with the model's results as its outputs.
- **`add_strategy`, `delete_strategy`, `add_player` and `delete_player`** (`edit/games/`) change a game's lists, each level of `payoffs:` that is the player's, the count form and `dynamics.start`, in the style the file writes each (`games/write.rs`); a new cell is 0, a new player comes last with the last player's strategies, and a deleted player leaves the payoffs of its first strategy. The model read back must be the game as asked (`games/mod.rs`, `after`), and nothing else changed.
- **`set_habit`** (`edit/games/habit.rs`) changes the habit a tournament's player plays, where the file writes it (`copycat: tit_for_tat`, or the `plays:` of `{plays: random, cooperate: 0.5}`), in the file's quotes. The model is read back with exactly that player's habit changed; a chance the player was given stays, so Forge refuses a habit that does not take it, and a roster two tournaments share (`players: *roster`).
- **`insert`** (`edit/insert.rs`, ADR-075 step 6, ADR-076) adds a template's game block to the model's `games:`, after the last game and indented as the file's games are.
- **`add_threshold`** (`edit/threshold.rs`, ADR-075 step 8) asks a chance of a simulation's output: the threshold (`< 1500`) is added to the output's `thresholds` in the main file's `monte_carlo.outputs`, in the list's own style, and an output the simulation does not list is added.

Forge Studio makes its changes through forge-wasm's `edit` (ADR-075): a value, a formula, an added or a deleted element, an input made uncertain or certain, a game's strategies, players and habits, and a template inserted, and a chance asked of an output.
