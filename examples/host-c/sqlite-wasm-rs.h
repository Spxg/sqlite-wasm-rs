#ifndef SQLITE_WASM_RS_H
#define SQLITE_WASM_RS_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Define each hook once, or supply Wasm imports from module "env".
 * For imports, explicitly allow these undefined symbols at link time.
 * Calls are single-threaded; hooks must not reenter SQLite or retain pointers.
 * Fallible hooks return 0 on success and non-zero on failure.
 */

/* Sleep for up to `us` microseconds; may return early without busy-waiting. */
void sqlite_wasm_sleep(uint32_t us);

/* Write UTC Unix milliseconds to `*out`. */
int32_t sqlite_wasm_now_ms(int64_t *out);

/* Fill `buf[..len]` with cryptographically secure random bytes. */
int32_t sqlite_wasm_random(uint8_t *buf, size_t len);

/* Write the local timezone offset from UTC in seconds at `unix_s` to `*out_s`. */
int32_t sqlite_wasm_tz_offset(int64_t unix_s, int32_t *out_s);

#ifdef __cplusplus
}
#endif

#endif
