mod cases;
mod db;

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn backend() -> String {
    #[cfg(feature = "sqlite3mc")]
    let name = "sqlite3mc";
    #[cfg(all(feature = "sqlcipher", not(feature = "sqlite3mc")))]
    let name = "sqlcipher";
    #[cfg(not(any(feature = "sqlite3mc", feature = "sqlcipher")))]
    let name = "sqlite3";
    name.to_owned()
}

#[wasm_bindgen]
pub async fn run_main_case(
    name: String,
    input: Option<Vec<u8>>,
) -> Result<Option<Vec<u8>>, JsValue> {
    cases::run_main(&name, input)
        .await
        .map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub async fn run_worker_case(
    name: String,
    input: Option<Vec<u8>>,
) -> Result<Option<Vec<u8>>, JsValue> {
    cases::run_worker(&name, input)
        .await
        .map_err(|e| JsValue::from_str(&e))
}
