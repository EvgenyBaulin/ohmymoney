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

## Record and verify

Run from the repository root with the project's configured Swift toolchain:

```sh
OHMYMONEY_RECORD_VECTORS=1 TZ=UTC swift test --package-path Packages/AppCore --scratch-path "$HOME/Library/Developer/OhMyMoney/spm-core-vectors" --filter VectorsTests
```

This creates or atomically replaces all topic JSON files. Review and commit the
resulting files together with their test changes. To verify, run the same command
without `OHMYMONEY_RECORD_VECTORS=1`. A missing fixture fails; a differing fixture
reports the first zero-based byte offset, one-based line, and expected/actual
byte values (or EOF). Verification never writes fixtures. Recording is only for
an intentional baseline update, never a remedy for an unexplained regression.
