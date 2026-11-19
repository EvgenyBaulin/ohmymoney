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

`CoreSample` holds the synthetic sets the app opens, made in Moscow on
2026-09-18 and written as the app writes them into a new database: the history,
every layer after it (`withEveryFeature`), then every account filed under a
group and a bank. `demo` is the demo set of `make demo SEED=314159265`, twelve
months, in full — in English made at 15:30 of its last day and in Russian made
at 06:40 of it, so nothing of that day comes after the moment the set is made.
Rows keep the app's Codable shape, as `CoreAccounting` inputs do: moments in
ISO 8601, months as their first day, money as the integer count of 1/10000
under a name ending in `E4`. Keys of the document itself are lower-case letters
and underscores; the settings and every map of the known answers are arrays of
pairs sorted by key; `known_answers` gives, month by month, my expenses by root
category and by quality, the parts paid for others and how they ended, income,
surplus and cashback by account; `account_expectations` the money of each
account and currency at the end, sorted by account UUID then currency. `large`
is the set of the performance suite (seed 20260918, 24 months, density 15,
about 20 000 operations): the same document is not stored, only the SHA-256 of
its bytes as the vector files are written (two-space indentation, keys sorted,
slashes unescaped, no final newline) and the counts of its rows. The demo
showcase the app adds after writing a demo set (an old card merged, dollars from
an ATM abroad) belongs to the app and is not part of these sets.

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

`CoreArchive` keys are lower-case letters and underscores; bytes travel as base64,
maps whose keys come from the data as arrays of pairs, moments as whole seconds
since 1970 in strings. Topics: `digests` (SHA-256, CRC-32, HMAC-SHA-256, PBKDF2
and HKDF on synthetic messages and keys), `zip` (containers written from sets of
files, and containers read — whole, foreign and damaged — into entries or the
error), `manifest` (manifests written as text, and read back into fields or the
`manifest_unreadable` field and problem: every field missing, null and of every
wrong type, `JSONDecoder` numbers, dates, byte-order marks, nesting),
`archives` (archives built plain and sealed — fixed salt and nonce, and drawn
from a seeded generator — and opened: passwords composed, decomposed and wrong,
edited, cut, newer and older formats, schema, checksums and row counts),
`header` (the encryption header read, written, the key from a password and the
password's bytes), `peek` (what a file says of itself without being opened, and
CSV rows counted), `recovery` (sync keys, their words, fingerprints and derived
keys, typed recovery codes), `backups` (thinning, freeing space, copies before
an update, the next daily run and weeks of the year in four calendars), and
`rules` (attachment paths and plans, storage sizes, the privacy journal's
days). Sealed archives use the stand-in cipher of the archive tests — a SHA-256
keystream with a truncated HMAC tag — since this package never sees CryptoKit;
the vectors fix the format around the cipher byte for byte, and AES-256-GCM is
checked by the Rust core against the published GCM cases and CryptoKit's output.

`CoreModel` uses synthetic notes drawn by a seeded generator from a vocabulary
that mixes scripts, combining marks, digits and emoji. Topics: `features`
(normalized text, words, grams, exact keys, feature keys, amount buckets),
`recency` (weights and day numbers), `model` (five trainings — standard, small
options, too few examples, a long history, no half-life — each with fifty
questions and their suggestions in basis points, the summary, the model file
and the file after corrections; one file whole, the others by SHA-256),
`file` (model files as written and edited, read back into the file's digest and
summary or the refusal), `training` (what may be learned from and the
fingerprint), `evaluation` (the replay's metrics, months and report text, the
coverage curve, fractions, shares and macro-F1) and `reader` (a synthetic CSV
export read into rows in three calendars).

`CoreSync` keys are lower-case letters and underscores; journal files and other
bytes travel as base64, field maps as arrays of pairs, and instants in the
journal's own UTC spelling. Topics: `format` (file names written and read back,
device names, instants of the journal — overflowing fields, the Julian days
before 1582, five-digit years), `coder` (journal files encoded and decoded:
every field missing, null and of a wrong type, duplicate keys, newer formats,
foreign bytes), `merge` (synthetic change sets of several devices applied in
different orders — every permutation for the small ones — into one final state,
the records, their dispositions and the conflicts between devices; `order_free`
says the result did not depend on the order), `state` (stored states read back
and written in their canonical form — the stored input is a seeded shuffle of
the canonical pairs, so the text is the same on every run), `history` (the
events of a record and the differences of its fields), `run` (sync runs over an
in-memory folder: each run's report, what was applied and remembered, and the
writer numbering after the device's last file) and `sealed` (payloads sealed
with the stand-in cipher of the archive vectors and fixed nonces, and opened:
whole, plain accepted or refused, garbage, cut and edited bytes).

`CorePipeline` covers graphs of steps drawn by a seeded generator: steps that
succeed, fail, fail only the first time, wait on a step nobody has or on each
other. Each graph is run, retried (the first flaky step, the first step, a step
that does not exist) and run again. Steps run side by side, so only what does not
depend on the scheduler is recorded: for every run and every step the sequence
of its outcomes, its value, why it failed and which step its skip names. A
graph lets a step wait on at most one step that can fail, so that name is certain.
Topic: `graphs`.

`CoreGuide` keys are lower-case letters and underscores; the inputs hold every
fact a case needs, so no random numbers cross the languages. Topics: `catalog`
(every scenario, lesson, task of the first month and step of «Показать, куда
нажимать» as data, texts in both languages, conditions and audiences),
`conditions` (synthetic facts — events, operations with Russian, Greek, Turkish
and decomposed words, counts — against probe conditions and against every task
of the tutorial: lower case per scalar, «ё» as «е», characters compared
canonically), `tutorial` (the tasks of a starter set, unknown names dropped,
recorded over three steps of facts, then restarted), `versions` (version texts
read — signs, leading zeros, combining marks, other digits — and «Что нового»
due for every pair of version seen and version now), `beginner` (the quiet
sections and what each waits for), `first_month` (the day of the month, open
tasks, «N из M», whether the card shows and the tasks found done), `walkthrough`
(walks of every task and card driven by «Далее» and clicks on and off their
places) and `memory` (stored memories of the guide and of the first month read
back: fields missing, null, of a wrong type, repeated, unknown ways of living,
canonically equal texts collapsing into the first spelling).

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
