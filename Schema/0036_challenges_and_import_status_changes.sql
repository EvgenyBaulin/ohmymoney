-- The challenges get a table of their own, so they travel between devices, and an import of a
-- statement remembers the statuses of the bank it changed, so undoing it puts them back. Forward
-- only.
--
-- Two new tables with their triggers, and one data step: the challenges kept until now as one
-- JSON text under the key `challenges.items` of `settings` become rows of `challenges`, and the
-- key goes once every one of them is a row. No other row is inserted or updated, so every
-- operation, import and setting the update finds reads exactly as it did.
--
-- Needs SQLite 3.37 or later, as 0004 to 0035 do (the data step reads the JSON with `json_each`,
-- which every such SQLite has).

-- 1. Challenges ------------------------------------------------------------------------------------
-- One challenge the owner took on (`Challenge` of the app). Until 0036 they were one setting of the
-- device, and `settings` is not followed by the journal of changes: a challenge started on the Mac
-- never reached the iPhone. As rows of their own they travel like any table of the books.
--
-- `kind`: `avoid`, `cap` or `noNewSubscriptions`; no CHECK — a kind a newer build writes is kept
-- and shown as nothing, as the JSON kept it before.
-- `start_on`, `end_on`: the first and the last day, both counted, `YYYY-MM-DD`.
-- `category_ids`, `keywords`, `known_subscription_ids`: JSON arrays, as the JSON of the setting
-- held them — the categories and words the challenge is about, the subscriptions running when it
-- began.
-- `limit_e4`: the most the challenge lets be spent; NULL for the kinds without one.
-- `baseline_e4`: what the owner says he would have spent; NULL — the median of the periods before.
-- `stopped_on`: the day he gave it up, NULL while it runs. `created_on`: the day it was started.
-- `sort`: the place in the list, oldest first, as the JSON array of the setting kept them (its
-- index); two rows with one place — two devices started one each — read by `id`.
CREATE TABLE challenges (
  id                      TEXT PRIMARY KEY,
  title                   TEXT NOT NULL DEFAULT '',
  kind                    TEXT NOT NULL,
  start_on                TEXT NOT NULL,
  end_on                  TEXT NOT NULL,
  category_ids            TEXT NOT NULL DEFAULT '[]',
  keywords                TEXT NOT NULL DEFAULT '[]',
  limit_e4                INTEGER,
  baseline_e4             INTEGER,
  known_subscription_ids  TEXT NOT NULL DEFAULT '[]',
  stopped_on              TEXT,
  created_on              TEXT NOT NULL,
  sort                    INTEGER NOT NULL DEFAULT 0
);

-- 2. Statuses an import changed ------------------------------------------------------------------
-- A second statement finds a line the first one loaded «в обработке» and now posted: the import
-- changes the status and the posting day of that operation (`StatementImportRepository.apply`).
-- Each such change is a row here, made by the import that changed it:
--
-- * undoing that import puts the status and the day back (`status_before`, `posted_on_before`)
--   when the operation still has what the import set; `undone_at` is the moment it did, cleared
--   again when the undoing is itself undone;
-- * a change by the bank is not an edit of the owner: undoing the first import still takes the
--   operation away, although its `updated_at` moved. An operation counts as touched only when its
--   `updated_at` is neither its `created_at` nor the `changed_at` or `undone_at` of a row here.
--
-- `status_before` / `status_after`: `posted`, `pending`, `declined` or `unknown`, as
-- `transactions.bank_status` keeps them; NULL reads as `posted`, as there. `posted_on_*`:
-- `YYYY-MM-DD` or NULL. `changed_at`, `undone_at`: moments, as `transactions.updated_at` keeps them.
CREATE TABLE import_status_changes (
  id                TEXT PRIMARY KEY,
  import_batch_id   TEXT NOT NULL REFERENCES import_batches(id) ON DELETE CASCADE,
  transaction_id    TEXT NOT NULL REFERENCES transactions(id) ON DELETE CASCADE,
  status_before     TEXT,
  posted_on_before  TEXT,
  status_after      TEXT,
  posted_on_after   TEXT,
  changed_at        TEXT NOT NULL,
  undone_at         TEXT
);
CREATE INDEX idx_import_status_changes_batch ON import_status_changes(import_batch_id);
CREATE INDEX idx_import_status_changes_transaction ON import_status_changes(transaction_id);

-- 3. Exchange of changes -------------------------------------------------------------------------
-- Created before the data step below, so challenges moved out of the setting of a device that
-- already exchanges are written to its outbox and reach its other devices.

-- challenges
CREATE TRIGGER sync_challenges_insert AFTER INSERT ON challenges WHEN (SELECT value FROM sync_meta WHERE key = 'recording') = '1'
BEGIN
  INSERT INTO sync_outbox (table_name, row_key, at) VALUES ('challenges', NEW.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
END;
CREATE TRIGGER sync_challenges_update AFTER UPDATE ON challenges WHEN (SELECT value FROM sync_meta WHERE key = 'recording') = '1'
BEGIN
  INSERT INTO sync_outbox (table_name, row_key, at) VALUES ('challenges', NEW.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
  INSERT INTO sync_outbox (table_name, row_key, at)
    SELECT 'challenges', OLD.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE OLD.id IS NOT NEW.id;
END;
CREATE TRIGGER sync_challenges_delete AFTER DELETE ON challenges WHEN (SELECT value FROM sync_meta WHERE key = 'recording') = '1'
BEGIN
  INSERT INTO sync_outbox (table_name, row_key, at) VALUES ('challenges', OLD.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
END;

-- import_status_changes
CREATE TRIGGER sync_import_status_changes_insert AFTER INSERT ON import_status_changes WHEN (SELECT value FROM sync_meta WHERE key = 'recording') = '1'
BEGIN
  INSERT INTO sync_outbox (table_name, row_key, at) VALUES ('import_status_changes', NEW.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
END;
CREATE TRIGGER sync_import_status_changes_update AFTER UPDATE ON import_status_changes WHEN (SELECT value FROM sync_meta WHERE key = 'recording') = '1'
BEGIN
  INSERT INTO sync_outbox (table_name, row_key, at) VALUES ('import_status_changes', NEW.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
  INSERT INTO sync_outbox (table_name, row_key, at)
    SELECT 'import_status_changes', OLD.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE OLD.id IS NOT NEW.id;
END;
CREATE TRIGGER sync_import_status_changes_delete AFTER DELETE ON import_status_changes WHEN (SELECT value FROM sync_meta WHERE key = 'recording') = '1'
BEGIN
  INSERT INTO sync_outbox (table_name, row_key, at) VALUES ('import_status_changes', OLD.id, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
END;

-- 4. The challenges move out of the setting --------------------------------------------------------
-- The setting held the JSON array the app's `JSONEncoder` wrote: an object per challenge with
-- `id`, `title`, `kindText`, `start`, `end`, `categoryIds`, `keywords`, `knownSubscriptionIds`,
-- `createdOn`, and `limit`, `baseline`, `stoppedOn` when set. The app read the whole array or
-- nothing: one object it could not read made it show no challenges. So the move is all or
-- nothing too: the rows are made only when every element is such an object, and only then does the
-- key go. A text that does not read stays in `settings` as it was — nothing the owner saw is lost,
-- and nothing he did not see appears. An id met twice (a damaged or hand-edited text) was two
-- challenges on the screen, so it makes two rows: the first object keeps the id, a later one takes
-- the id with its last twelve digits replaced by its place in the array, in hex — the same on
-- every device that moves the same text. The key goes only when every element became a row.
INSERT OR IGNORE INTO challenges (
  id, title, kind, start_on, end_on, category_ids, keywords, limit_e4, baseline_e4,
  known_subscription_ids, stopped_on, created_on, sort)
SELECT
  CASE
    WHEN EXISTS (
      SELECT 1 FROM json_each(setting.value) AS earlier
      WHERE earlier.key < item.key
        AND json_extract(earlier.value, '$.id') = json_extract(item.value, '$.id'))
    THEN substr(json_extract(item.value, '$.id'), 1, 24) || printf('%012X', item.key)
    ELSE json_extract(item.value, '$.id')
  END,
  json_extract(item.value, '$.title'),
  json_extract(item.value, '$.kindText'), json_extract(item.value, '$.start'),
  json_extract(item.value, '$.end'), json_extract(item.value, '$.categoryIds'),
  json_extract(item.value, '$.keywords'), json_extract(item.value, '$.limit'),
  json_extract(item.value, '$.baseline'), json_extract(item.value, '$.knownSubscriptionIds'),
  json_extract(item.value, '$.stoppedOn'), json_extract(item.value, '$.createdOn'), item.key
FROM settings AS setting, json_each(setting.value) AS item
WHERE setting.key = 'challenges.items'
  AND json_valid(setting.value) AND json_type(setting.value) = 'array'
  AND NOT EXISTS (
    SELECT 1 FROM json_each(setting.value) AS other
    WHERE other.type IS NOT 'object'
      OR json_type(other.value, '$.id') IS NOT 'text'
      OR json_type(other.value, '$.title') IS NOT 'text'
      OR json_type(other.value, '$.kindText') IS NOT 'text'
      OR json_type(other.value, '$.start') IS NOT 'text'
      OR json_type(other.value, '$.end') IS NOT 'text'
      OR json_type(other.value, '$.createdOn') IS NOT 'text'
      OR json_type(other.value, '$.categoryIds') IS NOT 'array'
      OR json_type(other.value, '$.keywords') IS NOT 'array'
      OR json_type(other.value, '$.knownSubscriptionIds') IS NOT 'array'
      OR json_type(other.value, '$.limit') NOT IN ('integer', 'null')
      OR json_type(other.value, '$.baseline') NOT IN ('integer', 'null')
      OR json_type(other.value, '$.stoppedOn') NOT IN ('text', 'null'))
ORDER BY item.key;

DELETE FROM settings
WHERE key = 'challenges.items'
  AND json_valid(value) AND json_type(value) = 'array'
  -- The table was empty before the step: as many rows as elements, or the text stays.
  AND (SELECT COUNT(*) FROM challenges) = json_array_length(value)
  AND NOT EXISTS (
    SELECT 1 FROM json_each(settings.value) AS other
    WHERE other.type IS NOT 'object'
      OR json_type(other.value, '$.id') IS NOT 'text'
      OR json_type(other.value, '$.title') IS NOT 'text'
      OR json_type(other.value, '$.kindText') IS NOT 'text'
      OR json_type(other.value, '$.start') IS NOT 'text'
      OR json_type(other.value, '$.end') IS NOT 'text'
      OR json_type(other.value, '$.createdOn') IS NOT 'text'
      OR json_type(other.value, '$.categoryIds') IS NOT 'array'
      OR json_type(other.value, '$.keywords') IS NOT 'array'
      OR json_type(other.value, '$.knownSubscriptionIds') IS NOT 'array'
      OR json_type(other.value, '$.limit') NOT IN ('integer', 'null')
      OR json_type(other.value, '$.baseline') NOT IN ('integer', 'null')
      OR json_type(other.value, '$.stoppedOn') NOT IN ('text', 'null'));
