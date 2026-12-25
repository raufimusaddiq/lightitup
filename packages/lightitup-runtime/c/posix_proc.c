#define _POSIX_C_SOURCE 200809L
#include "win_proc.h"

#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static uint64_t mono_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000ULL + (uint64_t)ts.tv_nsec / 1000000ULL;
}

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
) {
    if (!argv_nul || argv_len == 0 || !out || out_cap == 0) {
        return -1;
    }

    char *argv_copy = (char *)malloc(argv_len + 1);
    if (!argv_copy) return -2;
    memcpy(argv_copy, argv_nul, argv_len);
    argv_copy[argv_len] = '\0';

    size_t argc = 0;
    for (size_t i = 0; i < argv_len; i++) {
        if (i == 0 || argv_copy[i - 1] == '\0') {
            if (argv_copy[i] != '\0') argc++;
        }
    }
    if (argc == 0) {
        free(argv_copy);
        return -1;
    }
    char **argv = (char **)calloc(argc + 1, sizeof(char *));
    if (!argv) {
        free(argv_copy);
        return -2;
    }
    size_t idx = 0;
    for (size_t i = 0; i < argv_len && idx < argc; i++) {
        if (i == 0 || argv_copy[i - 1] == '\0') {
            if (argv_copy[i] != '\0') argv[idx++] = argv_copy + i;
        }
    }
    argv[idx] = NULL;

    char *cwd_c = NULL;
    if (cwd && cwd_len > 0) {
        cwd_c = (char *)malloc(cwd_len + 1);
        if (cwd_c) {
            memcpy(cwd_c, cwd, cwd_len);
            cwd_c[cwd_len] = '\0';
        }
    }

    int in_pipe[2] = { -1, -1 };
    int out_pipe[2] = { -1, -1 };
    if (pipe(in_pipe) != 0 || pipe(out_pipe) != 0) {
        if (in_pipe[0] >= 0) close(in_pipe[0]);
        if (in_pipe[1] >= 0) close(in_pipe[1]);
        if (out_pipe[0] >= 0) close(out_pipe[0]);
        if (out_pipe[1] >= 0) close(out_pipe[1]);
        free(cwd_c);
        free(argv);
        free(argv_copy);
        return -3;
    }

    pid_t pid = fork();
    if (pid < 0) {
        close(in_pipe[0]); close(in_pipe[1]);
        close(out_pipe[0]); close(out_pipe[1]);
        free(cwd_c); free(argv); free(argv_copy);
        return -4;
    }
    if (pid == 0) {
        dup2(in_pipe[0], STDIN_FILENO);
        dup2(out_pipe[1], STDOUT_FILENO);
        int devnull = open("/dev/null", O_WRONLY);
        if (devnull >= 0) {
            dup2(devnull, STDERR_FILENO);
            close(devnull);
        }
        close(in_pipe[0]); close(in_pipe[1]);
        close(out_pipe[0]); close(out_pipe[1]);
        if (cwd_c) {
            if (chdir(cwd_c) != 0) _exit(126);
        }
        execvp(argv[0], argv);
        _exit(127);
    }

    close(in_pipe[0]);
    close(out_pipe[1]);
    free(cwd_c);
    free(argv);
    free(argv_copy);

    /* Write stdin payload then close to signal EOF */
    if (stdin_bytes && stdin_len > 0) {
        size_t written = 0;
        while (written < stdin_len) {
            ssize_t w = write(in_pipe[1], stdin_bytes + written, stdin_len - written);
            if (w < 0) {
                if (errno == EINTR) continue;
                break;
            }
            written += (size_t)w;
        }
    }
    close(in_pipe[1]);

    int fl = fcntl(out_pipe[0], F_GETFL, 0);
    if (fl >= 0) fcntl(out_pipe[0], F_SETFL, fl | O_NONBLOCK);

    uint64_t deadline = mono_ms() + (timeout_ms < 250ULL ? 250ULL : timeout_ms);
    size_t got = 0;
    int timed_out = 0;
    for (;;) {
        uint64_t now = mono_ms();
        if (now >= deadline) {
            timed_out = 1;
            break;
        }
        uint64_t rem = deadline - now;
        if (rem > 50ULL) rem = 50ULL;
        struct pollfd pfd;
        pfd.fd = out_pipe[0];
        pfd.events = POLLIN | POLLHUP;
        pfd.revents = 0;
        int pr = poll(&pfd, 1, (int)rem);
        if (pr > 0) {
            if (got < out_cap) {
                ssize_t n = read(out_pipe[0], out + got, out_cap - got);
                if (n > 0) {
                    got += (size_t)n;
                    continue;
                }
                if (n == 0) break;
                if (errno != EAGAIN && errno != EWOULDBLOCK && errno != EINTR) break;
            } else {
                break;
            }
        }
        if (pfd.revents & (POLLHUP | POLLERR)) {
            while (got < out_cap) {
                ssize_t n = read(out_pipe[0], out + got, out_cap - got);
                if (n <= 0) break;
                got += (size_t)n;
            }
            break;
        }
    }
    close(out_pipe[0]);

    int status = 0;
    if (timed_out) {
        kill(pid, SIGKILL);
        waitpid(pid, &status, 0);
        return -10;
    }
    kill(pid, SIGKILL);
    waitpid(pid, &status, 0);
    return (int64_t)got;
}
