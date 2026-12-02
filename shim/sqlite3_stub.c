#include <stddef.h>

#ifdef SQLITE_OMIT_LOAD_EXTENSION
int sqlite3_load_extension(
    void *db,
    const char *zFile,
    const char *zProc,
    char **pzErrMsg
) {
    (void)db;
    (void)zFile;
    (void)zProc;
    if (pzErrMsg != NULL) {
        *pzErrMsg = NULL;
    }
    return 1; /* SQLITE_ERROR */
}

int sqlite3_enable_load_extension(void *db, int onoff) {
    (void)db;
    (void)onoff;
    return 1; /* SQLITE_ERROR */
}
#endif
