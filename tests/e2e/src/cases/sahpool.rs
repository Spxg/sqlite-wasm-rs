use std::cell::RefCell;
use std::ffi::CString;
use std::mem;

use sqlite_wasm_rs::vfs::transfer::DbTransfer;
use sqlite_wasm_rs::vfs::VfsFilesManager;
use sqlite_wasm_rs::{sqlite3_sleep, WasmOsCallback};
use sqlite_wasm_vfs::sahpool::{install, OpfsSAHPoolCfg, OpfsSAHPoolCfgBuilder, OpfsSAHPoolUtil};

use crate::db::Db;

const PERSIST_DB: &str = "e2e.db";
const CRASH_DB: &str = "crash.db";
const HANDOFF_DIR: &str = "handoff-dir";
const HANDOFF_DB: &str = "shared.db";

thread_local! {
    static HANDOFF_UTIL: RefCell<Option<OpfsSAHPoolUtil>> = const { RefCell::new(None) };
}

fn handoff_cfg() -> OpfsSAHPoolCfg {
    OpfsSAHPoolCfgBuilder::new()
        .directory(HANDOFF_DIR)
        .vfs_name("handoff-sahpool")
        .build()
}

/// Session 1: install OPFS SAH pool in a Dedicated Worker, create and populate a database.
pub async fn persist_write() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    {
        let db = Db::open(PERSIST_DB)?;
        db.exec(c"CREATE TABLE items(id INTEGER PRIMARY KEY, label TEXT NOT NULL);")?;
        db.exec(c"BEGIN; INSERT INTO items(label) VALUES ('alpha'), ('beta'); COMMIT;")?;

        let labels = db.query_text(c"SELECT label FROM items ORDER BY id;")?;
        if labels != ["alpha", "beta"] {
            return Err(format!("unexpected initial rows: {labels:?}"));
        }

        if unsafe { sqlite3_sleep(1) } != 1 {
            return Err("worker sqlite3_sleep returned unexpected value".into());
        }
    }

    if !util.contains(PERSIST_DB).map_err(|e| e.to_string())? {
        return Err(format!("{PERSIST_DB} not present in SAH pool"));
    }

    Ok(())
}

/// Session 2: in a fresh browser process, verify OPFS persistence and export/import round-trip.
pub async fn persist_verify() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    if !util.contains(PERSIST_DB).map_err(|e| e.to_string())? {
        return Err(format!(
            "{PERSIST_DB} did not persist across browser restart"
        ));
    }

    {
        let db = Db::open(PERSIST_DB)?;
        let labels = db.query_text(c"SELECT label FROM items ORDER BY id;")?;
        if labels != ["alpha", "beta"] {
            return Err(format!("unexpected persisted rows: {labels:?}"));
        }

        db.exec(c"INSERT INTO items(label) VALUES ('gamma');")?;
        let updated = db.query_text(c"SELECT label FROM items ORDER BY id;")?;
        if updated != ["alpha", "beta", "gamma"] {
            return Err(format!("unexpected updated rows: {updated:?}"));
        }
    }

    let bytes = util.export_db(PERSIST_DB).map_err(|e| e.to_string())?;
    util.import_db("clone.db", &bytes)
        .map_err(|e| e.to_string())?;
    {
        let clone = Db::open("clone.db")?;
        let labels = clone.query_text(c"SELECT label FROM items ORDER BY id;")?;
        if labels != ["alpha", "beta", "gamma"] {
            return Err(format!("unexpected cloned rows: {labels:?}"));
        }
    }
    util.remove("clone.db").map_err(|e| e.to_string())?;

    Ok(())
}

/// Crash session 1: commit baseline rows, spill an uncommitted transaction to a hot journal,
/// and intentionally leak the handle so the caller can hard-terminate the worker.
pub async fn crash_prepare() -> Result<(), String> {
    install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    let db = Db::open(CRASH_DB)?;
    db.exec(c"PRAGMA cache_size = 1;")?;
    db.exec(c"CREATE TABLE records(id INTEGER PRIMARY KEY, val TEXT NOT NULL);")?;
    db.exec(c"BEGIN; INSERT INTO records(val) VALUES ('committed-1'), ('committed-2'); COMMIT;")?;

    // Spill enough data under a tiny cache so SQLite flushes dirty pages + hot rollback journal.
    db.exec(c"BEGIN IMMEDIATE;")?;
    for i in 0..80 {
        let sql = CString::new(format!(
            "INSERT INTO records(val) VALUES ('uncommitted-{i}-{}');",
            "x".repeat(512)
        ))
        .unwrap();
        db.exec(&sql)?;
    }

    // Leave connection open and transaction uncommitted; JS will call worker.terminate().
    mem::forget(db);
    Ok(())
}

/// Crash session 2: after hard worker kill and browser restart, verify hot-journal rollback.
pub async fn crash_verify() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    if !util.contains(CRASH_DB).map_err(|e| e.to_string())? {
        return Err(format!("{CRASH_DB} missing after crash restart"));
    }

    let db = Db::open(CRASH_DB)?;
    let integrity = db.query_text(c"PRAGMA integrity_check;")?;
    if integrity != ["ok"] {
        return Err(format!("integrity_check failed: {integrity:?}"));
    }

    let rows = db.query_text(c"SELECT val FROM records ORDER BY id;")?;
    if rows != ["committed-1", "committed-2"] {
        return Err(format!("uncommitted rows were not rolled back: {rows:?}"));
    }

    db.exec(c"INSERT INTO records(val) VALUES ('after-recovery');")?;
    let updated = db.query_text(c"SELECT val FROM records ORDER BY id;")?;
    if updated != ["committed-1", "committed-2", "after-recovery"] {
        return Err(format!("post-recovery write failed: {updated:?}"));
    }

    Ok(())
}

/// Worker A: install SAH pool, write a row, and keep the pool active (holding OPFS locks).
pub async fn handoff_open_and_write() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&handoff_cfg(), true)
        .await
        .map_err(|e| e.to_string())?;

    {
        let db = Db::open(HANDOFF_DB)?;
        db.exec(c"CREATE TABLE msg(v TEXT NOT NULL);")?;
        db.exec(c"INSERT INTO msg(v) VALUES ('from-worker-a');")?;
    }

    HANDOFF_UTIL.with(|slot| *slot.borrow_mut() = Some(util));
    Ok(())
}

/// Worker B: while Worker A still holds OPFS locks, installing on the same directory must fail.
pub async fn handoff_expect_locked() -> Result<(), String> {
    match install::<WasmOsCallback>(&handoff_cfg(), true).await {
        Ok(_) => Err("expected OPFS lock conflict while Worker A holds the pool".into()),
        Err(_) => Ok(()),
    }
}

/// Worker A: pause the pool to release OPFS sync access handles.
pub fn handoff_pause() -> Result<(), String> {
    HANDOFF_UTIL.with(|slot| {
        let borrow = slot.borrow();
        let util = borrow
            .as_ref()
            .ok_or_else(|| "Worker A pool not initialized".to_owned())?;
        util.pause().map_err(|e| e.to_string())
    })
}

/// Worker B: take over the directory, verify Worker A's write, append a row, then uninstall.
pub async fn handoff_takeover() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&handoff_cfg(), true)
        .await
        .map_err(|e| e.to_string())?;

    {
        let db = Db::open(HANDOFF_DB)?;
        let rows = db.query_text(c"SELECT v FROM msg ORDER BY rowid;")?;
        if rows != ["from-worker-a"] {
            return Err(format!("Worker B saw unexpected rows: {rows:?}"));
        }
        db.exec(c"INSERT INTO msg(v) VALUES ('from-worker-b');")?;
    }

    unsafe { util.uninstall() }.map_err(|e| e.to_string())
}

/// Worker A: resume after Worker B uninstalls and observe Worker B's committed write.
pub async fn handoff_resume_and_verify() -> Result<(), String> {
    let util = HANDOFF_UTIL.with(|slot| slot.borrow_mut().take());
    let util = util.ok_or_else(|| "Worker A pool not initialized".to_owned())?;
    util.resume().await.map_err(|e| e.to_string())?;

    {
        let db = Db::open(HANDOFF_DB)?;
        let rows = db.query_text(c"SELECT v FROM msg ORDER BY rowid;")?;
        if rows != ["from-worker-a", "from-worker-b"] {
            return Err(format!(
                "Worker A saw unexpected rows after resume: {rows:?}"
            ));
        }
    }

    unsafe { util.uninstall() }.map_err(|e| e.to_string())
}

/// Lifecycle session 1: write multiple pages, delete most rows, VACUUM, and remove a second DB.
pub async fn lifecycle_setup() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    {
        let db = Db::open("main.db")?;
        db.exec(c"CREATE TABLE blobs(id INTEGER PRIMARY KEY, body TEXT NOT NULL);")?;
        db.exec(c"BEGIN;")?;
        for i in 0..200 {
            let sql = CString::new(format!(
                "INSERT INTO blobs(id, body) VALUES ({i}, '{}');",
                "a".repeat(1024)
            ))
            .unwrap();
            db.exec(&sql)?;
        }
        db.exec(c"COMMIT;")?;
        db.exec(c"DELETE FROM blobs WHERE id >= 50;")?;
        db.exec(c"VACUUM;")?;
    }

    {
        let ephemeral = Db::open("ephemeral.db")?;
        ephemeral.exec(c"CREATE TABLE tmp(x INT); INSERT INTO tmp VALUES (1);")?;
    }
    util.remove("ephemeral.db").map_err(|e| e.to_string())?;

    Ok(())
}

/// Lifecycle session 2: verify VACUUMed DB integrity and absence of removed DB after restart.
pub async fn lifecycle_verify() -> Result<(), String> {
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    if !util.contains("main.db").map_err(|e| e.to_string())? {
        return Err("main.db missing after restart".into());
    }
    if util.contains("ephemeral.db").map_err(|e| e.to_string())? {
        return Err("ephemeral.db reappeared after remove + restart".into());
    }

    let db = Db::open("main.db")?;
    let integrity = db.query_text(c"PRAGMA integrity_check;")?;
    if integrity != ["ok"] {
        return Err(format!(
            "integrity_check after VACUUM failed: {integrity:?}"
        ));
    }
    let count = db.query_text(c"SELECT count(*) FROM blobs;")?;
    if count != ["50"] {
        return Err(format!("unexpected row count after VACUUM: {count:?}"));
    }

    Ok(())
}

/// Lifecycle session 3: verify `clear_on_init(true)` wipes persisted files cleanly.
pub async fn lifecycle_clear() -> Result<(), String> {
    let cfg = OpfsSAHPoolCfgBuilder::new().clear_on_init(true).build();
    let util = install::<WasmOsCallback>(&cfg, true)
        .await
        .map_err(|e| e.to_string())?;

    if !util.is_empty().map_err(|e| e.to_string())? {
        return Err("pool was not cleared by clear_on_init(true)".into());
    }
    if util.contains("main.db").map_err(|e| e.to_string())? {
        return Err("main.db survived clear_on_init(true)".into());
    }

    Ok(())
}

/// Main thread: installing SAH pool outside a Dedicated Worker must return an error cleanly
/// without disturbing the default in-memory VFS.
pub async fn main_thread_rejected() -> Result<(), String> {
    if install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .is_ok()
    {
        return Err("expected sahpool::install to fail on the main thread".into());
    }

    let db = Db::open(":memory:")?;
    let rows = db.query_text(c"SELECT 1 + 1;")?;
    if rows != ["2"] {
        return Err(format!(
            "default memvfs broken after rejected install: {rows:?}"
        ));
    }
    Ok(())
}

/// Worker side of cross-thread transfer: write a DB in OPFS and export raw SQLite bytes.
pub async fn export_for_main() -> Result<Vec<u8>, String> {
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), true)
        .await
        .map_err(|e| e.to_string())?;

    {
        let db = Db::open("export.db")?;
        db.exec(c"CREATE TABLE notes(body TEXT NOT NULL);")?;
        db.exec(c"INSERT INTO notes(body) VALUES ('written-in-worker'), ('transferred-to-main');")?;
    }

    util.export_db("export.db").map_err(|e| e.to_string())
}
