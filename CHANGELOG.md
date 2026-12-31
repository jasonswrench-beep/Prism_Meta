# Changes

## 0.1.2

Fixes for faults found while the training videos were made.

- After saving, or after undo or redo, the cell or text box you were in keeps the focus.
- **Studies > Show formula of current row** shows how a row's effect size was calculated, or what it still needs. Until now
  the formula showed only under the mouse pointer.
- A statistic or moderator that is added to the study table is moved into view.
- What a row still needs is written on two lines. When that column gets wider, the study table moves along, so that the
  last column in view isn't covered.
- A project that is opened starts at the left of its study table, wherever the one before it was.
- After another project is opened, **Studies > Delete current row** waits until you click a cell in it. It could delete the
  row with the number that was last used in the project before.
- In a smaller window, the buttons above the study table stay on one line.
- The boxes for the words beside the forest plot are as wide as the panel, and the list of analyses shows a long name in full
  under the mouse pointer.
- "Correlation, r" stays on one line in the effect size calculator.

## 0.1.1

Fixes for faults found while the manual was written.

- The Study column stays in view while you move across the study table, and the effect size column no longer covers the
  cell you are in.
- A row with something wrong in it, such as a word where a number belongs, says so before it says what is missing.
- The status bar counts the rows that have an effect size, not every row with something in it.
- **File > Open project** also lists the hand-off files (`.pmetax`) of other Prism programs.
- After an import from Prism Reference Manager, the message tells new studies from those that were linked or updated.
- A title that ends in a question mark no longer gets a full stop after it in a study's source line.
- The Summary table has more room in a smaller window.
- A project from another program starts with empty rows below its studies.
- The bubble plot's axis has no marks between whole numbers for a moderator such as year.
- A message such as "File saved." stays its full time when it follows another one.
- Without a mouse: F6 moves between the menu bar, the screens and the main area, **Studies > Delete current row** deletes a
  row, the arrow keys open "Add statistic…" and "Add from an analysis…" instead of adding the first item, a menu with
  nothing to choose can be closed with Escape, and the focus is no longer lost when a button disappears.
- In Windows high contrast, the control with the focus and the selected tab can be seen.
- About no longer calls the program an early build, and the plots' "Gray, for print" is in American spelling.

## 0.1.0

The first version.

- A study table for correlations, mean differences, two-group counts and effect sizes that are already calculated.
- Import from CSV and Excel files, and studies with their citations from Prism Reference Manager.
- Fixed and random-effects models with heterogeneity and prediction intervals.
- Subgroups, meta-regression, tests and adjustments for publication bias, and influential studies.
- Forest, funnel and bubble plots as PNG, PDF or SVG, tables in APA style, and a report as a Word document.
- A calculator that converts among effect sizes.
- For Windows, and for Macs with Apple silicon and macOS 13 or later.
