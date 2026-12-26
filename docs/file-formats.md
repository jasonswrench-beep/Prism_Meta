# File formats

Both files are JSON in UTF-8. Prism Meta refuses a file whose format it doesn't
know or whose version is newer than it can read.

## Project, `.pmeta`, version 1

| Field | Contents |
|---|---|
| `format`, `version` | `"prism-meta-project"`, `1` |
| `saved_by` | The Prism Meta version that saved it, for information only |
| `project.title` | The project's name |
| `project.measure` | `correlation`, `mean_difference`, `two_by_two` or `computed` |
| `project.columns` | Each column's `id`, `name`, `kind` (`text` or `number`) and `role` (`label`, `statistic`, `moderator` or `record`) |
| `project.rows` | Each row's `id`, a number that identifies it, and `cells`, from column id to the text entered. Empty cells are left out |

## Hand-off, `.pmetax`, version 1

Another program writes this to open Prism Meta with data in it: see [the example](examples/handoff.pmetax), whose studies
are made up.

| Field | Contents |
|---|---|
| `format`, `version` | `"prism-meta-handoff"`, `1` |
| `from` | The name of the program that wrote it |
| `title` | The new project's name |
| `measure` | As above. It decides which statistics a row can have |
| `moderators` | Optional. Each one's `key` (used in the rows), `name` and `kind` |
| `rows` | One object for each effect size. Values are text, numbers or `null` |

Every row can have `study`, `outcome`, `source` and `notes`, its moderators' keys, and these statistics:

| Measure | Statistics |
|---|---|
| `correlation` | `r`, `n` |
| `mean_difference` | `mean1`, `sd1`, `n1`, `mean2`, `sd2`, `n2` |
| `two_by_two` | `events1`, `n1`, `events2`, `n2` (`n1` and `n2` are group totals) |
| `computed` | `effect`, `se` |

A key that isn't one of these is an error, so no value is ever dropped without a word.
