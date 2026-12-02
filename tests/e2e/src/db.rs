use std::ffi::{CStr, CString};
use std::ptr;

use sqlite_wasm_rs::*;

pub struct Db(*mut sqlite3);

impl Db {
    pub fn open(name: &str) -> Result<Self, String> {
        let cname = CString::new(name).map_err(|e| format!("invalid db name: {e}"))?;
        let mut raw = ptr::null_mut();
        let code = unsafe {
            sqlite3_open_v2(
                cname.as_ptr(),
                &mut raw,
                SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE,
                ptr::null(),
            )
        };
        let db = Self(raw);
        if code != SQLITE_OK {
            return Err(format!(
                "sqlite3_open_v2({name}) failed ({code}): {}",
                db.errmsg()
            ));
        }
        Ok(db)
    }

    #[cfg(any(feature = "sqlite3mc", feature = "sqlcipher"))]
    pub fn set_key(&self, key: &[u8]) -> Result<(), String> {
        let code = unsafe { sqlite3_key(self.0, key.as_ptr().cast(), key.len() as i32) };
        if code != SQLITE_OK {
            return Err(format!("sqlite3_key failed ({code}): {}", self.errmsg()));
        }
        Ok(())
    }

    pub fn exec(&self, sql: &CStr) -> Result<(), String> {
        let code =
            unsafe { sqlite3_exec(self.0, sql.as_ptr(), None, ptr::null_mut(), ptr::null_mut()) };
        if code != SQLITE_OK {
            return Err(format!("sqlite3_exec failed ({code}): {}", self.errmsg()));
        }
        Ok(())
    }

    pub fn query_text(&self, sql: &CStr) -> Result<Vec<String>, String> {
        let mut stmt = ptr::null_mut();
        let code =
            unsafe { sqlite3_prepare_v2(self.0, sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) };
        if code != SQLITE_OK {
            return Err(format!(
                "sqlite3_prepare_v2 failed ({code}): {}",
                self.errmsg()
            ));
        }

        let mut rows = Vec::new();
        let result = loop {
            match unsafe { sqlite3_step(stmt) } {
                SQLITE_ROW => {
                    let ptr = unsafe { sqlite3_column_text(stmt, 0) };
                    if ptr.is_null() {
                        break Err("unexpected NULL column".into());
                    }
                    let text = unsafe { CStr::from_ptr(ptr.cast()) }
                        .to_str()
                        .map_err(|e| format!("invalid UTF-8: {e}"))?;
                    rows.push(text.to_owned());
                }
                SQLITE_DONE => break Ok(rows),
                other => {
                    break Err(format!("sqlite3_step failed ({other}): {}", self.errmsg()));
                }
            }
        };

        let finalize = unsafe { sqlite3_finalize(stmt) };
        if finalize != SQLITE_OK {
            return Err(format!(
                "sqlite3_finalize failed ({finalize}): {}",
                self.errmsg()
            ));
        }
        result
    }

    pub fn errmsg(&self) -> String {
        if self.0.is_null() {
            return String::from("null db handle");
        }
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.0)) }
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for Db {
    fn drop(&mut self) {
        if !self.0.is_null() {
            assert_eq!(unsafe { sqlite3_close(self.0) }, SQLITE_OK);
        }
    }
}
