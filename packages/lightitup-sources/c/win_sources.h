#ifndef LIGHTITUP_WIN_SOURCES_H
#define LIGHTITUP_WIN_SOURCES_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Returns local unix epoch in milliseconds. */
int64_t liup_src_now_unix_ms(void);
/* Formats local clock JSON into out buffer. Returns bytes written or negative error. */
int64_t liup_src_local_time_json(uint8_t *out_ptr, size_t out_cap);
/* Reads OS sensor JSON by topic name (cpu, memory, disk, network, battery, gpu, etc.). */
int64_t liup_src_read_sensor_json(const uint8_t *topic_ptr, size_t topic_len, uint8_t *out_ptr, size_t out_cap);
/* Executes a builtin action (audio, display, media, os.*). Returns 0 on success with JSON in out_ptr. */
int64_t liup_src_exec_builtin_action(const uint8_t *op_ptr, size_t op_len, const uint8_t *args_ptr, size_t args_len, uint8_t *out_ptr, size_t out_cap);
/* Secret protection (DPAPI on Windows, keyed local vault envelope on POSIX). */
int64_t liup_src_protect_secret(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr, size_t out_cap);
int64_t liup_src_unprotect_secret(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr, size_t out_cap);
/* Named shared memory read. Returns bytes copied or negative error. */
int64_t liup_src_read_shm(const uint8_t *name_ptr, size_t name_len, uint8_t *out_ptr, size_t out_cap);
/* Structured argv runner with hard timeout + SIGKILL/TerminateProcess cleanup.
   argv_nl_ptr is NUL-delimited argument list of length argv_nl_len.
   Outputs JSON {"exitCode":N,"stdout":"...","stderr":"..."} or returns -10 on timeout. */
int64_t liup_src_run_argv(const uint8_t *argv_nl_ptr, size_t argv_nl_len, const uint8_t *cwd_ptr, size_t cwd_len, uint64_t timeout_ms, uint8_t *out_ptr, size_t out_cap);
/* Chmod 0600 on POSIX (no-op returning 0 on Windows). */
int32_t liup_src_restrict_file_mode(const uint8_t *path_ptr, size_t path_len);

#ifdef __cplusplus
}
#endif

#endif
