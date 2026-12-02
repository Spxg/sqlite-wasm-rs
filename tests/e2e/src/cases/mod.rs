#[cfg(any(feature = "sqlite3mc", feature = "sqlcipher"))]
mod cipher;
mod memvfs;
mod sahpool;

pub async fn run_main(name: &str, input: Option<Vec<u8>>) -> Result<Option<Vec<u8>>, String> {
    match name {
        "memvfs::basic" => memvfs::basic().map(|()| None),
        "memvfs::import_and_verify" => memvfs::import_and_verify(input).map(|()| None),
        "sahpool::main_thread_rejected" => sahpool::main_thread_rejected().await.map(|()| None),
        _ => Err(format!("unknown main-thread case: {name}")),
    }
}

pub async fn run_worker(name: &str, _input: Option<Vec<u8>>) -> Result<Option<Vec<u8>>, String> {
    match name {
        "sahpool::persist_write" => sahpool::persist_write().await.map(|()| None),
        "sahpool::persist_verify" => sahpool::persist_verify().await.map(|()| None),
        "sahpool::crash_prepare" => sahpool::crash_prepare().await.map(|()| None),
        "sahpool::crash_verify" => sahpool::crash_verify().await.map(|()| None),
        "sahpool::handoff_open_and_write" => sahpool::handoff_open_and_write().await.map(|()| None),
        "sahpool::handoff_expect_locked" => sahpool::handoff_expect_locked().await.map(|()| None),
        "sahpool::handoff_pause" => sahpool::handoff_pause().map(|()| None),
        "sahpool::handoff_takeover" => sahpool::handoff_takeover().await.map(|()| None),
        "sahpool::handoff_resume_and_verify" => {
            sahpool::handoff_resume_and_verify().await.map(|()| None)
        }
        "sahpool::lifecycle_setup" => sahpool::lifecycle_setup().await.map(|()| None),
        "sahpool::lifecycle_verify" => sahpool::lifecycle_verify().await.map(|()| None),
        "sahpool::lifecycle_clear" => sahpool::lifecycle_clear().await.map(|()| None),
        "sahpool::export_for_main" => sahpool::export_for_main().await.map(Some),
        #[cfg(any(feature = "sqlite3mc", feature = "sqlcipher"))]
        "cipher::persist_write" => cipher::persist_write().await.map(|()| None),
        #[cfg(any(feature = "sqlite3mc", feature = "sqlcipher"))]
        "cipher::persist_verify" => cipher::persist_verify().await.map(|()| None),
        _ => Err(format!("unknown worker case: {name}")),
    }
}
