# File formats

Both files are JSON in UTF-8. Prism Meta refuses a file whose format it doesn't
know or whose version is newer than it can read.

Version 2 of each added the `proportion` and `mean` measures and the statistics listed after "Also" below. Version 3 of
project files added analyses, the report and the Group column. Version 4 added
moderators in analyses, their parts of the report, and citations. Older files still open.

## Project, `.pmeta`, version 4

| Field | Contents |
|---|---|
| `format`, `version` | `"prism-meta-project"`, `4` |
| `saved_by` | The Prism Meta version that saved it, for information only |
| `project.title` | The project's name |
| `project.measure` | `correlation`, `mean_difference`, `two_by_two`, `proportion`, `mean` or `computed` |
| `project.columns` | Each column's `id`, `name`, `kind` (`text` or `number`) and `role` (`label`, `statistic`, `moderator` or `record`) |
| `project.rows` | Each row's `id`, a number that identifies it, and `cells`, from column id to the text entered. Empty cells are left out |
| `project.analyses` | Each analysis's `id`, `name`, `settings` (scale, estimator, adjustment, level, outcome, rows left out, and the columns used as `subgroup` and `moderators`) and how its `forest`, `funnel` and `bubble` plots look. Results aren't stored: they are worked out from the table each time |
| `project.report` | The report's pieces in order: a `heading` or `text` with its `text`, or a `paragraph`, `summary`, `studies`, `forest`, `funnel`, `subgroups`, `regression`, `bubble`, `bias`, `leave_one_out` or `influence` with the `analysis` it comes from |
| `project.citations` | What studies from Prism Reference Manager cite: the `study` as it is named in the table, the `library` and `id` of the source, its `citekey`, and its details as CSL JSON in `csl`, without the abstract |

## Exchange file from Prism Reference Manager

Prism Meta reads the file that Prism Reference Manager saves with **Notes > Exchange file for Prism research tools**
(`prism-family-exchange`, version 1). That program's `docs/exchange-format.md` describes it. Prism Meta uses its
`sources` and leaves its `excerpts` alone. It never writes the file.

## Hand-off, `.pmetax`, version 2

Another program writes this to open Prism Meta with data in it: see [the example](examples/handoff.pmetax), whose studies
are made up.

| Field | Contents |
|---|---|
| `format`, `version` | `"prism-meta-handoff"`, `2` |
| `from` | The name of the program that wrote it |
| `title` | The new project's name |
| `measure` | As above. It decides which statistics a row can have |
| `moderators` | Optional. Each one's `key` (used in the rows), `name` and `kind` |
| `rows` | One object for each effect size. Values are text, numbers or `null` |

Every row can have `study`, `outcome`, `group`, `source` and `notes`, its moderators' keys, and these statistics:

| Measure | Statistics |
|---|---|
| `correlation` | `r`, `n`. Also `t`, `p`, `direction`, `b`, `se_b` and `predictors` |
| `mean_difference` | `mean1`, `sd1`, `n1`, `mean2`, `sd2`, `n2`. Also `d`, `t`, `f`, `p` and `direction`, and for one group measured twice `mean_pre`, `sd_pre`, `mean_post`, `n_pairs` and `r_pairs` |
| `two_by_two` | `events1`, `n1`, `events2`, `n2` (`n1` and `n2` are group totals). Also `prop1` and `prop2` |
| `proportion` | `events`, `n`. Also `prop` |
| `mean` | `mean`, `sd`, `n` |
| `computed` | `effect`, `se` |

- A row needs only what its study reports. The statistics after "Also" get a column when a row uses them.
- `t` for a mean difference is from two independent groups. For a correlation it is the correlation's own t, or a
  regression coefficient's when `predictors` (how many the model had) is given.
- `f` is from a comparison of two groups. `p` is two-tailed. Neither has a sign, so each needs `direction`, `+` or `-`.
- Proportions are from 0 to 1.

A key that isn't one of these is an error, so no value is ever dropped without a word.
