#ifndef LIUP_IPC_H
#define LIUP_IPC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/** Returns default IPC endpoint path (`\\.\pipe\lightitup` on Windows, Unix socket on POSIX). */
int64_t liup_ipc_default_pipe(uint8_t *out, size_t out_cap);

/** Binds a local owner-only IPC server (Named Pipe or AF_UNIX socket chmod 0600). Returns fd/handle >= 0 or < 0. */
int64_t liup_ipc_listen(const uint8_t *path, size_t path_len);

/** Accepts one client with timeout_ms. Returns client handle >= 0, 0 on timeout, < 0 on error. */
int64_t liup_ipc_accept(int64_t server, uint64_t timeout_ms);

/** Reads a single newline-delimited frame from client handle (up to out_cap). Returns bytes >= 0 or < 0. */
int64_t liup_ipc_read_line(int64_t conn, uint8_t *out, size_t out_cap, uint64_t timeout_ms);

/** Writes raw bytes to client handle. Returns bytes written >= 0 or < 0. */
int64_t liup_ipc_write_all(int64_t conn, const uint8_t *data, size_t data_len);

/** Closes a client or server handle (and unlinks socket on POSIX if `path_len > 0`). */
void liup_ipc_close(int64_t handle, const uint8_t *unlink_path, size_t unlink_len);

/** Sends one newline-delimited JSON-RPC request and reads one line reply. Returns bytes >= 0 or < 0. */
int64_t liup_ipc_client_call(
    const uint8_t *path,
    size_t path_len,
    const uint8_t *req_line,
    size_t req_len,
    uint8_t *out,
    size_t out_cap,
    uint64_t timeout_ms
);

/** Binds a loopback-only TCP listener (refuses non-127.0.0.1/::1). Returns fd >= 0 or < 0. */
int64_t liup_ipc_tcp_listen_loopback(uint16_t port);

#ifdef __cplusplus
}
#endif

#endif
