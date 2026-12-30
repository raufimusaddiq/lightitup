#define _POSIX_C_SOURCE 200809L
#include "win_ipc.h"

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

int64_t liup_ipc_default_pipe(uint8_t *out, size_t out_cap) {
    const char *xdg = getenv("XDG_RUNTIME_DIR");
    char buf[256];
    int n = 0;
    if (xdg && xdg[0] != '\0') {
        n = snprintf(buf, sizeof(buf), "%s/lightitup.sock", xdg);
    } else {
        n = snprintf(buf, sizeof(buf), "/tmp/lightitup-%u.sock", (unsigned)getuid());
    }
    if (n <= 0 || (size_t)n >= out_cap) return -1;
    memcpy(out, buf, (size_t)n);
    return (int64_t)n;
}

static int fill_sun(struct sockaddr_un *sa, const uint8_t *path, size_t path_len) {
    memset(sa, 0, sizeof(*sa));
    sa->sun_family = AF_UNIX;
    if (!path || path_len == 0 || path_len >= sizeof(sa->sun_path)) return -1;
    memcpy(sa->sun_path, path, path_len);
    sa->sun_path[path_len] = '\0';
    return 0;
}

int64_t liup_ipc_listen(const uint8_t *path, size_t path_len) {
    struct sockaddr_un sa;
    if (fill_sun(&sa, path, path_len) != 0) return -1;
    unlink(sa.sun_path);
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return -2;
    if (bind(fd, (struct sockaddr *)&sa, sizeof(sa)) != 0) {
        close(fd);
        return -3;
    }
    chmod(sa.sun_path, 0600);
    if (listen(fd, 16) != 0) {
        close(fd);
        unlink(sa.sun_path);
        return -4;
    }
    return (int64_t)fd;
}

int64_t liup_ipc_accept(int64_t server, uint64_t timeout_ms) {
    if (server < 0) return -1;
    struct pollfd pfd;
    pfd.fd = (int)server;
    pfd.events = POLLIN;
    pfd.revents = 0;
    int t = timeout_ms > 60000ULL ? 60000 : (int)timeout_ms;
    int pr = poll(&pfd, 1, t);
    if (pr == 0) return 0;
    if (pr < 0) return (errno == EINTR) ? 0 : -2;
    int cfd = accept((int)server, NULL, NULL);
    if (cfd < 0) return -3;
    /* Shift by +1 so fd==0 is never confused with timeout */
    return (int64_t)cfd + 1;
}

int64_t liup_ipc_read_line(int64_t conn, uint8_t *out, size_t out_cap, uint64_t timeout_ms) {
    if (conn <= 0 || !out || out_cap == 0) return -1;
    int fd = (int)(conn - 1);
    size_t got = 0;
    int t = timeout_ms > 60000ULL ? 60000 : (int)timeout_ms;
    while (got < out_cap) {
        struct pollfd pfd;
        pfd.fd = fd;
        pfd.events = POLLIN;
        pfd.revents = 0;
        int pr = poll(&pfd, 1, t);
        if (pr <= 0) break;
        uint8_t ch = 0;
        ssize_t n = read(fd, &ch, 1);
        if (n <= 0) break;
        if (ch == '\n') break;
        if (ch != '\r') out[got++] = ch;
    }
    return (int64_t)got;
}

int64_t liup_ipc_write_all(int64_t conn, const uint8_t *data, size_t data_len) {
    if (conn <= 0) return -1;
    int fd = (int)(conn - 1);
    size_t sent = 0;
    while (sent < data_len) {
        ssize_t w = write(fd, data + sent, data_len - sent);
        if (w < 0) {
            if (errno == EINTR) continue;
            return -2;
        }
        sent += (size_t)w;
    }
    return (int64_t)sent;
}

void liup_ipc_close(int64_t handle, const uint8_t *unlink_path, size_t unlink_len) {
    if (handle > 0 && (!unlink_path || unlink_len == 0)) {
        close((int)(handle - 1));
    } else if (handle >= 0 && unlink_path && unlink_len > 0) {
        close((int)handle);
        char buf[256];
        if (unlink_len < sizeof(buf)) {
            memcpy(buf, unlink_path, unlink_len);
            buf[unlink_len] = '\0';
            unlink(buf);
        }
    }
}

int64_t liup_ipc_client_call(
    const uint8_t *path,
    size_t path_len,
    const uint8_t *req_line,
    size_t req_len,
    uint8_t *out,
    size_t out_cap,
    uint64_t timeout_ms
) {
    struct sockaddr_un sa;
    if (fill_sun(&sa, path, path_len) != 0 || !out || out_cap == 0) return -1;
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return -2;
    if (connect(fd, (struct sockaddr *)&sa, sizeof(sa)) != 0) {
        close(fd);
        return -3;
    }
    size_t sent = 0;
    while (sent < req_len) {
        ssize_t w = write(fd, req_line + sent, req_len - sent);
        if (w <= 0) {
            if (w < 0 && errno == EINTR) continue;
            close(fd);
            return -4;
        }
        sent += (size_t)w;
    }
    if (req_len == 0 || req_line[req_len - 1] != '\n') {
        ssize_t w = write(fd, "\n", 1);
        (void)w;
    }
    size_t got = 0;
    int t = timeout_ms > 60000ULL ? 60000 : (int)timeout_ms;
    while (got < out_cap) {
        struct pollfd pfd;
        pfd.fd = fd;
        pfd.events = POLLIN;
        pfd.revents = 0;
        int pr = poll(&pfd, 1, t);
        if (pr <= 0) break;
        uint8_t ch = 0;
        ssize_t n = read(fd, &ch, 1);
        if (n <= 0) break;
        if (ch == '\n') break;
        if (ch != '\r') out[got++] = ch;
    }
    close(fd);
    return (int64_t)got;
}

int64_t liup_ipc_tcp_listen_loopback(uint16_t port) {
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    int one = 1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
    struct sockaddr_in sa;
    memset(&sa, 0, sizeof(sa));
    sa.sin_family = AF_INET;
    sa.sin_port = htons(port);
    sa.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (bind(fd, (struct sockaddr *)&sa, sizeof(sa)) != 0) {
        close(fd);
        return -2;
    }
    if (listen(fd, 16) != 0) {
        close(fd);
        return -3;
    }
    return (int64_t)fd;
}
