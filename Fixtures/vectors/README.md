# Core vectors

Each topic is a UTF-8 JSON file at `<target>/<topic>.json`. The document has
`cases` (an ordered array) and `schemaVersion` (currently 1). Each case contains
`input` and `expected`. Object keys are sorted alphabetically at every depth;
arrays retain their documented input order. Files use two-space indentation,
LF newlines, unescaped slashes, and one final newline. Compare the complete bytes.

Money and rates are decimal strings with a point and no grouping or exponent.
`rawE4` is a decimal integer string counting units of 1/10000. Missing results
are JSON null. Errors use explicit stable names. Days use `YYYY-MM-DD`;
month boundaries use the first day of the month. Instants use UTC ISO 8601
with milliseconds. UUIDs use uppercase canonical spelling.

`CoreKit` covers rounding half away from zero, remainder distribution in array
order, decimal parsing and amount printing, day arithmetic and month boundaries.
`CoreParse` uses an empty entry vocabulary, fixed today and UTC. Input lines
cover every supported entry language, with additional Russian and English
expressions and dates. Category lookup is a separate question-term resolver
case with its complete synthetic catalogue; entry-line parsing itself does not
assign categories. Tokens retain parser order.

`CoreAccounting` contains six histories: seeds 7, 42, 20260918 and lengths 6 and
24 months, density 1, English, ending 2026-09-18 in UTC. The accounts layer is
included. Inputs contain the generated operations, categories, links, debts,
accounts, transfers, debt journals and reconciliation anchors. Input amounts
keep their stored form: the integer count of 1/10000 under a name ending in `E4`
(`amountE4`), as the app's own Codable writes it.
Expected results contain each Ledger row's monetary contributions, monthly
income and my expenses, and account/currency balances. Rows follow Ledger
order; months ascend; balances sort by account UUID then currency. Ledger
identity and other transient identifiers are excluded.

`CoreCSV` keys are lower-case letters and underscores only, so they sort the same
under `JSONSerialization` (case-insensitive and numeric) and under a plain byte
order. Bytes that need not be UTF-8 travel as base64 under `base64`. Amounts of
statement lines are `rawE4`-style decimal integer strings without the suffix.
Topics: `values` (amount, decimal and instant text, instants read back),
`writer` (rows → file text), `reader` (bytes → rows and header-keyed rows as
pairs, or the error: `invalid_encoding`, `column_count_mismatch` with
`expected`/`found`/`row`, `duplicate_column` with `name`; an unterminated quote
is no error), `tables` (the 60 export files in order), `paste` (a pasted table
as tab-separated text and HTML), `regex` (every pattern of the statement
profiles against every synthetic statement text, plus probes of ICU meanings:
groups as text, `null` for a group that took no part, `groups: null` for no
match, `invalid_pattern`), `statements` (the synthetic statements of
`CoreCSVTests`, CSV bytes and PDF text lines, read into operations, head facts,
unread lines and checks) and `migration` (other applications' exports read,
their columns guessed and rows read; sums and dates of other applications).

## Record and verify

Run from the repository root with the project's configured Swift toolchain:

```sh
OHMYMONEY_RECORD_VECTORS=1 TZ=UTC swift test --package-path Packages/AppCore --scratch-path "$HOME/Library/Developer/OhMyMoney/spm-core-vectors" --filter VectorsTests
```

This creates or atomically replaces all topic JSON files. Review and commit the
resulting files together with their test changes. To verify, run the same command
without `OHMYMONEY_RECORD_VECTORS=1`. One target's topics alone — for example
`CoreCSV`, with a scratch path of its own:

```sh
OHMYMONEY_RECORD_VECTORS=1 TZ=UTC swift test --package-path Packages/AppCore --scratch-path "$HOME/Library/Developer/OhMyMoney/spm-rust-csv/appcore" --filter CoreCSVVectors
```

A missing fixture fails; a differing fixture
reports the first zero-based byte offset, one-based line, and expected/actual
byte values (or EOF). Verification never writes fixtures. Recording is only for
an intentional baseline update, never a remedy for an unexplained regression.
