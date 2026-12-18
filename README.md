# lola

[![](https://github.com/jococo-ch/lola/actions/workflows/verify.yml/badge.svg?branch=main)](https://github.com/jococo-ch/lola/actions/workflows/verify.yml)
[![Quality gate status](https://sonarcloud.io/api/project_badges/measure?project=jococo-ch_lola&metric=alert_status)](https://sonarcloud.io/summary/new_code?id=jococo-ch_lola)

CLI to evaluate the monthly Banana accounting Excel export and prepare the monthly closing summary sheet.

Note: The content of this repo was extracted from https://github.com/jococo-ch/lola-sumup.git.

## Summary

The cli application `lola` is used in context of the monthly-closing process of the Quartiertreffpunkt LoLa in Basel.

After the general ledger has been updated, the accounts are exported to an Excel file via Banana accounting software.
The subcommand `close` processes the Excel file and creates the budget year-to-date report for the management
and the board.

## CLI

The `lola` command has one subcommand:

```
A cli program to create the monthly closing report from the Banana Excel export

Usage: lola <COMMAND>

Commands:
  close  Run the monthly closing process
  help   Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

### The close step

The `lola close` command:

```
Run the monthly closing process

Usage: lola close <BUDGET_CONFIG_FILE> <ACCOUNTS_FILE>

Arguments:
  <BUDGET_CONFIG_FILE>  the budget configuration file in TOML format
  <ACCOUNTS_FILE>       The spreadsheet export file from the accounting software

Options:
  -h, --help     Print help
  -V, --version  Print version
```

The month is derived from the name of the accounts file (`konten_<yyyymm>_….xls`).
The command writes the budget year-to-date report `LoLa_BudgetYTD_<yymm>_<yyyymmdd_HHMMSS>.xlsx`
into the current directory, e.g. `LoLa_BudgetYTD_2611_20261217_201500.xlsx` for November 2026.

The report contains one sheet `<yyyy> Total` with

- the budget of the year,
- one column per month from January up to the month of the accounts file with the year-to-date figures,
  all calculated from the given accounts file (later corrections affect earlier months as well),
- the remaining amount compared to the latest month: positive values are better than budgeted
  (revenues: latest month minus budget, costs: budget minus latest month).

Totals, results and remaining amounts are spreadsheet formulas, written together with their calculated results.

Afterwards the report is exported to PDF next to the xlsx file with `soffice` (LibreOffice, expected in the `PATH`).
A separate temporary LibreOffice profile is used, so this also works while LibreOffice is running.
If the export fails, a warning is printed and the xlsx file is kept.

On success, the command reports the written files and the results of the latest month, e.g.

```
Bericht «LoLa_BudgetYTD» nach LoLa_BudgetYTD_2611_20261217_230217.xlsx geschrieben, Blatt «2026 Total» mit 11 Monaten (1.1.-31.1.26 bis 1.1.-30.11.26).
Stand 1.1.-30.11.26: Betriebs-Gew./Verl. 19'255.36 (Budget -446.00), Rein-Gew./-Verlust 19'469.51.
PDF nach LoLa_BudgetYTD_2611_20261217_230217.pdf exportiert.
```

### The budget configuration

The budget configuration file defines

- `post_groups`: the rows of the report in the order of `sort`. A group with `header` starts with a header row,
  a group with `footer` ends with a total row and is part of the operating result (`Betriebs-Gew./Verl.`).
  The posts of groups without footer are extraordinary and are added to the net result (`Rein-Gew./-Verlust`).
- `posts`: the name, the accounts and the `factor` (`-1` for revenues, `1` for costs) of every budget post.
- `years`: the budget amounts per post and year.

The configuration is validated: every post is part of exactly one group, every account is assigned to at most one
post, groups only refer to existing posts and posts of a group with footer share the same factor.
