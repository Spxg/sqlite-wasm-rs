use sqlite_wasm_rs::vfs::transfer::DbTransfer;
use sqlite_wasm_rs::vfs::VfsFilesManager;
use sqlite_wasm_rs::WasmOsCallback;
use sqlite_wasm_vfs::sahpool::{install, OpfsSAHPoolCfg, OpfsSAHPoolUtil};

use crate::db::Db;

const SECRET_DB: &str = "secret.db";
const KEY: &[u8] = b"e2e-secret-passphrase";
const WRONG_KEY: &[u8] = b"wrong-passphrase";

async fn install_encrypted_vfs() -> Result<OpfsSAHPoolUtil, String> {
    // SQLite3MC encrypts through a VFS wrapper, whereas SQLCipher hooks the pager directly.
    let make_default = !cfg!(feature = "sqlite3mc");
    let util = install::<WasmOsCallback>(&OpfsSAHPoolCfg::default(), make_default)
        .await
        .map_err(|e| e.to_string())?;

    #[cfg(feature = "sqlite3mc")]
    {
        let code = unsafe { sqlite_wasm_rs::sqlite3mc_vfs_create(c"opfs-sahpool".as_ptr(), 1) };
        if code != sqlite_wasm_rs::SQLITE_OK {
            return Err(format!("sqlite3mc_vfs_create failed ({code})"));
        }
    }

    Ok(util)
}

/// Session 1: write an encrypted database into OPFS and confirm raw bytes are ciphertext.
pub async fn persist_write() -> Result<(), String> {
    let util = install_encrypted_vfs().await?;

    {
        let db = Db::open(SECRET_DB)?;
        db.set_key(KEY)?;
        db.exec(c"CREATE TABLE secrets(val TEXT NOT NULL);")?;
        db.exec(c"INSERT INTO secrets(val) VALUES ('classified-1'), ('classified-2');")?;
    }

    let raw = util.export_db(SECRET_DB).map_err(|e| e.to_string())?;
    if raw.windows(16).any(|w| w == b"SQLite format 3\0") {
        return Err("exported database still contains plaintext SQLite header".into());
    }
    if raw.windows(12).any(|w| w == b"classified-1") {
        return Err("exported database still contains plaintext row data".into());
    }

    Ok(())
}

/// Session 2: after browser restart, reject missing/wrong keys and decrypt with the right key.
pub async fn persist_verify() -> Result<(), String> {
    let util = install_encrypted_vfs().await?;

    if !util.contains(SECRET_DB).map_err(|e| e.to_string())? {
        return Err(format!("{SECRET_DB} did not persist across restart"));
    }

    for bad_key in [None, Some(WRONG_KEY)] {
        let db = Db::open(SECRET_DB)?;
        if let Some(key) = bad_key {
            db.set_key(key)?;
        }
        if db.query_text(c"SELECT val FROM secrets;").is_ok() {
            return Err("encrypted database was readable without the correct key".into());
        }
    }

    let db = Db::open(SECRET_DB)?;
    db.set_key(KEY)?;
    let integrity = db.query_text(c"PRAGMA integrity_check;")?;
    if integrity != ["ok"] {
        return Err(format!("encrypted integrity_check failed: {integrity:?}"));
    }
    let rows = db.query_text(c"SELECT val FROM secrets ORDER BY rowid;")?;
    if rows != ["classified-1", "classified-2"] {
        return Err(format!("unexpected decrypted rows: {rows:?}"));
    }

    Ok(())
}
