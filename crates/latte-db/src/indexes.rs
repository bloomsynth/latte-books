// Indexes Latte adds to a company file so that its common lookups don't read whole tables.
// Books v0.36.0 makes no indexes but the primary keys, so loading a document's child rows
// (`where parent = ?`) reads every row of each child table, and gets slower as the file
// grows.
//
// They are made when a file is created and when it is opened for writing, never when it is
// opened read-only. Each is named `latte_<table>_<what>`. Books ignores them: it reads and
// writes the same tables, and when its migrate rebuilds a table to drop a column (knex)
// it makes them again; when it rebuilds a table to add a foreign key, they are dropped
// with the old table and made again here at the next open.

use latte_schema::FieldType;

use crate::Error;
use crate::core::{DatabaseCore, quote};

/// Indexes beyond the child tables' `parent`: (table, name suffix, what is indexed).
const OTHER_INDEXES: [(&str, &str, &str); 6] = [
    // The entries a document posted, read again to cancel it.
    ("AccountingLedgerEntry", "referenceName", "`referenceName`"),
    // `get_last_inserted`, which names each new entry.
    ("AccountingLedgerEntry", "num", "cast(`name` as int)"),
    // The payments made against an invoice.
    ("PaymentFor", "referenceName", "`referenceName`"),
    // A party's invoices, read to work out what it owes after each one.
    ("SalesInvoice", "party", "`party`"),
    ("PurchaseInvoice", "party", "`party`"),
    // Settings, read many times over as a document is made and saved.
    ("SingleValue", "parent", "`parent`, `fieldname`"),
];

impl DatabaseCore {
    /// The indexes Latte adds, as (table, index name, `create index` statement), for the
    /// tables the schemas have: each child table's `parent`, then [`OTHER_INDEXES`].
    pub(crate) fn latte_indexes(&self) -> Vec<(String, String, String)> {
        let mut child_tables: Vec<&str> = self
            .schema_map()
            .values()
            .flat_map(|schema| &schema.fields)
            .filter(|f| f.fieldtype == Some(FieldType::Table))
            .filter_map(|f| f.target.as_deref())
            .filter(|target| self.schema_map().get(*target).is_some_and(|s| !s.is_single))
            .collect();
        child_tables.sort_unstable();
        child_tables.dedup();

        let mut indexes: Vec<(&str, &str, &str)> = child_tables
            .into_iter()
            .map(|table| (table, "parent", "`parent`"))
            .collect();
        indexes.extend(
            OTHER_INDEXES
                .into_iter()
                .filter(|(table, _, _)| self.schema_map().contains_key(*table)),
        );
        indexes
            .into_iter()
            .map(|(table, what, on)| {
                let name = format!("latte_{table}_{what}");
                let sql = format!(
                    "create index if not exists {} on {} ({on})",
                    quote(&name),
                    quote(table)
                );
                (table.to_owned(), name, sql)
            })
            .collect()
    }

    /// Makes the [`latte_indexes`](Self::latte_indexes) the file doesn't have yet, all in
    /// one transaction; writes nothing when it has them all. An index whose table isn't in
    /// the file is skipped.
    pub fn add_indexes(&self) -> Result<(), Error> {
        let existing: Vec<(String, String)> = {
            let mut statement = self
                .conn
                .prepare("select type, name from sqlite_master where type in ('table', 'index')")?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        let has = |kind: &str, name: &str| existing.iter().any(|(k, n)| k == kind && n == name);
        let missing: Vec<String> = self
            .latte_indexes()
            .into_iter()
            .filter(|(table, name, _)| !has("index", name) && has("table", table))
            .map(|(_, _, sql)| sql)
            .collect();
        if missing.is_empty() {
            return Ok(());
        }

        self.begin_atomic()?;
        for sql in &missing {
            if let Err(e) = self.conn.execute(sql, []) {
                self.rollback_atomic();
                return Err(e.into());
            }
        }
        self.commit_atomic()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rusqlite::Connection;

    use crate::Database;

    /// A path in the temp folder, removed (with its journal) when dropped.
    struct TempFile(PathBuf);

    impl TempFile {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "latte-db-indexes-{name}-{}.books.db",
                std::process::id()
            ));
            let _ = std::fs::remove_file(&path);
            Self(path)
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// The file's `latte_` indexes, but the edit log's own.
    fn latte_indexes_in(conn: &Connection) -> Vec<String> {
        let mut statement = conn
            .prepare(
                "select name from sqlite_master where type = 'index' and name like 'latte!_%' \
                 escape '!' and tbl_name != 'latte_edit_log' order by name",
            )
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn expected(db: &Database) -> Vec<String> {
        let mut names: Vec<String> = db
            .core()
            .latte_indexes()
            .into_iter()
            .map(|(_, name, _)| name)
            .collect();
        names.sort();
        names
    }

    fn plan(conn: &Connection, sql: &str) -> String {
        let mut statement = conn.prepare(&format!("explain query plan {sql}")).unwrap();
        let rows: Vec<String> = statement
            .query_map([], |row| row.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        rows.join(" | ")
    }

    #[test]
    fn a_new_file_has_the_indexes_and_its_lookups_use_them() {
        let file = TempFile::new("new");
        let db = Database::create(&file.0, "in", "device-a").unwrap();
        let names = expected(&db);
        for name in [
            "latte_SalesInvoiceItem_parent",
            "latte_TaxSummary_parent",
            "latte_PaymentFor_parent",
            "latte_AccountingLedgerEntry_referenceName",
            "latte_AccountingLedgerEntry_num",
            "latte_SingleValue_parent",
        ] {
            assert!(names.iter().any(|n| n == name), "{name} missing");
        }
        let conn = db.core().connection();
        assert_eq!(latte_indexes_in(conn), names);

        let children = plan(
            conn,
            "select * from `SalesInvoiceItem` where `parent` = 'x' order by `idx` asc",
        );
        assert!(
            children.contains("latte_SalesInvoiceItem_parent"),
            "{children}"
        );
        let last = plan(
            conn,
            "select cast(name as int) as num from `AccountingLedgerEntry` \
             order by num desc limit 1",
        );
        assert!(last.contains("latte_AccountingLedgerEntry_num"), "{last}");
    }

    #[test]
    fn opening_for_writing_adds_them_and_a_read_only_open_changes_nothing() {
        let file = TempFile::new("open");
        drop(Database::create(&file.0, "in", "device-a").unwrap());
        // A file as Books leaves it: no indexes of Latte's.
        {
            let conn = Connection::open(&file.0).unwrap();
            for name in latte_indexes_in(&conn) {
                conn.execute(&format!("drop index `{name}`"), []).unwrap();
            }
            conn.execute_batch("vacuum").unwrap();
        }

        let before = std::fs::read(&file.0).unwrap();
        let db = Database::open_read_only(&file.0).unwrap();
        assert!(latte_indexes_in(db.core().connection()).is_empty());
        drop(db);
        assert!(
            std::fs::read(&file.0).unwrap() == before,
            "read-only open wrote"
        );

        let db = Database::open(&file.0, "device-b").unwrap();
        assert_eq!(latte_indexes_in(db.core().connection()), expected(&db));
        drop(db);

        // Opened again, it has them all and adds none.
        let db = Database::open(&file.0, "device-b").unwrap();
        assert_eq!(latte_indexes_in(db.core().connection()), expected(&db));
    }
}
