#ifndef LIUP_PROC_H
#define LIUP_PROC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * Runs argv (NUL-separated bytes in `argv_nul`) with optional `cwd`, feeds `stdin_bytes`
 * to child stdin and closes it (EOF), then captures stdout up to `out_cap` bytes within
 * `timeout_ms`. Kills and reaps child on timeout or exit.
 * Returns stdout byte count (>= 0), -10 on timeout, or negative error code on spawn failure.
 */
int64_t liup_proc_run_ndjson(
    const uint8_t *argv_nul,
    size_t argv_len,
    const uint8_t *cwd,
    size_t cwd_len,
    const uint8_t *stdin_bytes,
    size_t stdin_len,
    uint64_t timeout_ms,
    uint8_t *out,
    size_t out_cap
);

#ifdef __cplusplus
}
#endif

#endif
