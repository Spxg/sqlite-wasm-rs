use sqlite_wasm_rs::sqlite3_sleep;
use sqlite_wasm_rs::vfs::memvfs::MemVfsUtil;
use sqlite_wasm_rs::vfs::transfer::DbTransfer;
use sqlite_wasm_rs::vfs::VfsFilesManager;

use crate::db::Db;

/// Verifies in-memory CRUD, localtime conversion, and graceful sleep fallback on the main thread.
pub fn basic() -> Result<(), String> {
    let db = Db::open(":memory:")?;
    db.exec(c"CREATE TABLE kv(k INTEGER PRIMARY KEY, v TEXT NOT NULL);")?;
    db.exec(c"INSERT INTO kv VALUES (1, 'hello'), (2, 'SQLite 中文');")?;

    let values = db.query_text(c"SELECT v FROM kv ORDER BY k;")?;
    if values != ["hello", "SQLite 中文"] {
        return Err(format!("unexpected main-thread rows: {values:?}"));
    }

    let now = db.query_text(c"SELECT datetime('now', 'localtime');")?;
    if now.len() != 1 || now[0].len() != 19 {
        return Err(format!("unexpected localtime: {now:?}"));
    }

    // Main threads cannot block on Atomics.wait; sleep must degrade gracefully.
    if unsafe { sqlite3_sleep(1) } != 1 {
        return Err("sqlite3_sleep returned unexpected value".into());
    }

    Ok(())
}

/// Imports a database image transferred from a worker into `memvfs` and queries it.
pub fn import_and_verify(bytes: Option<Vec<u8>>) -> Result<(), String> {
    let bytes = bytes.ok_or_else(|| "missing database bytes".to_owned())?;
    let util = unsafe { MemVfsUtil::get() }.map_err(|e| format!("{e:?}"))?;
    util.import_db("transferred.db", &bytes)
        .map_err(|e| format!("{e:?}"))?;

    let result = (|| {
        let db = Db::open("transferred.db")?;
        let rows = db.query_text(c"SELECT body FROM notes ORDER BY rowid;")?;
        if rows != ["written-in-worker", "transferred-to-main"] {
            return Err(format!("unexpected transferred rows: {rows:?}"));
        }
        Ok(())
    })();

    let remove = util.remove("transferred.db").map_err(|e| format!("{e:?}"));
    result?;
    remove?;
    Ok(())
}
