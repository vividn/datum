-- da-oklbf: every state a `spec` row lists in `allowed_states`, by that
-- row, so a state's word, a command's first word, is looked up by name
-- (`Db::state_word`) and not by reading every spec (da-ulu8f). LOCAL and
-- derived, like an index: every `spec` row, live or not (the reader keeps
-- to the live ones), kept true by the triggers below whichever path writes a
-- row. Laid down after `schema.sql` at every open, and filled by the v83→v84
-- migration; a later migration that rebuilds `entries` fills it again
-- (`fill_spec_states`); `datum check aliases` finds one that did not.
CREATE TABLE IF NOT EXISTS spec_states (
    name TEXT NOT NULL,
    spec INTEGER NOT NULL, -- the `spec` row's rowid
    PRIMARY KEY (name, spec)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS spec_states_spec ON spec_states (spec);

CREATE TRIGGER IF NOT EXISTS spec_states_insert AFTER INSERT ON entries
WHEN new.field = 'spec' BEGIN
    INSERT OR IGNORE INTO spec_states
        SELECT value, new.rowid
          FROM json_each(CASE WHEN json_valid(new.data) THEN new.data END, '$.allowed_states')
         WHERE type = 'text';
END;

CREATE TRIGGER IF NOT EXISTS spec_states_update AFTER UPDATE ON entries
WHEN old.field = 'spec' OR new.field = 'spec' BEGIN
    DELETE FROM spec_states WHERE spec = old.rowid;
    INSERT OR IGNORE INTO spec_states
        SELECT value, new.rowid
          FROM json_each(CASE WHEN new.field = 'spec' AND json_valid(new.data) THEN new.data END,
                         '$.allowed_states')
         WHERE type = 'text';
END;

CREATE TRIGGER IF NOT EXISTS spec_states_delete AFTER DELETE ON entries
WHEN old.field = 'spec' BEGIN
    DELETE FROM spec_states WHERE spec = old.rowid;
END;
