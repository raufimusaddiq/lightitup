#define _POSIX_C_SOURCE 200809L
#define _DEFAULT_SOURCE

#include "win_sources.h"

#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static int64_t copy_str(const char *s, uint8_t *out_ptr, size_t out_cap) {
    size_t len = strlen(s);
    if (len > out_cap) return -2;
    if (len > 0 && out_ptr) memcpy(out_ptr, s, len);
    return (int64_t)len;
}

static char *dup_cstr(const uint8_t *p, size_t n) {
    if (n > 8192) return NULL;
    char *s = (char *)malloc(n + 1);
    if (!s) return NULL;
    if (n > 0 && p) memcpy(s, p, n);
    s[n] = '\0';
    return s;
}

static int json_escape(const char *in, size_t in_len, char *out, size_t out_cap) {
    size_t j = 0;
    for (size_t i = 0; i < in_len; i++) {
        unsigned char c = (unsigned char)in[i];
        const char *esc = NULL;
        char tmp[8];
        if (c == '"') esc = "\\\"";
        else if (c == '\\') esc = "\\\\";
        else if (c == '\n') esc = "\\n";
        else if (c == '\r') esc = "\\r";
        else if (c == '\t') esc = "\\t";
        else if (c < 0x20) {
            snprintf(tmp, sizeof(tmp), "\\u%04x", c);
            esc = tmp;
        }
        if (esc) {
            size_t el = strlen(esc);
            if (j + el >= out_cap) break;
            memcpy(out + j, esc, el);
            j += el;
        } else {
            if (j + 1 >= out_cap) break;
            out[j++] = (char)c;
        }
    }
    out[j] = '\0';
    return (int)j;
}

int64_t liup_src_now_unix_ms(void) {
    struct timeval tv;
    gettimeofday(&tv, NULL);
    return (int64_t)tv.tv_sec * 1000LL + (int64_t)(tv.tv_usec / 1000);
}

int64_t liup_src_local_time_json(uint8_t *out_ptr, size_t out_cap) {
    struct timeval tv;
    gettimeofday(&tv, NULL);
    time_t secs = tv.tv_sec;
    struct tm lt;
    localtime_r(&secs, &lt);
    int64_t unix_ms = (int64_t)tv.tv_sec * 1000LL + (int64_t)(tv.tv_usec / 1000);
    static const char *wdays[] = {"Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"};
    static const char *wshort[] = {"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"};
    static const char *mshort[] = {"Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    char buf[512];
    snprintf(buf, sizeof(buf),
        "{\"iso\":\"%04d-%02d-%02dT%02d:%02d:%02dZ\",\"unixMs\":%lld,\"hour\":\"%02d\",\"minute\":\"%02d\",\"second\":\"%02d\",\"weekday\":\"%s\",\"weekdayShort\":\"%s\",\"dateDisplay\":\"%s \xc2\xb7 %s %2d\",\"timeHm\":\"%02d:%02d\",\"timeHms\":\"%02d:%02d:%02d\"}",
        lt.tm_year + 1900, lt.tm_mon + 1, lt.tm_mday,
        lt.tm_hour, lt.tm_min, lt.tm_sec,
        (long long)unix_ms,
        lt.tm_hour, lt.tm_min, lt.tm_sec,
        wdays[lt.tm_wday % 7], wshort[lt.tm_wday % 7],
        wshort[lt.tm_wday % 7], mshort[lt.tm_mon % 12], lt.tm_mday,
        lt.tm_hour, lt.tm_min, lt.tm_hour, lt.tm_min, lt.tm_sec);
    return copy_str(buf, out_ptr, out_cap);
}

static _Thread_local unsigned long long g_prev_total = 0;
static _Thread_local unsigned long long g_prev_idle = 0;

int64_t liup_src_read_sensor_json(const uint8_t *topic_ptr, size_t topic_len, uint8_t *out_ptr, size_t out_cap) {
    char *topic = dup_cstr(topic_ptr, topic_len);
    if (!topic) return -1;
    char buf[4096];
    buf[0] = '\0';

    if (strcmp(topic, "system.time") == 0) {
        free(topic);
        return liup_src_local_time_json(out_ptr, out_cap);
    } else if (strcmp(topic, "system.cpu") == 0) {
        long cores = sysconf(_SC_NPROCESSORS_ONLN);
        if (cores < 1) cores = 1;
        double usage = 0.0;
        FILE *f = fopen("/proc/stat", "r");
        if (f) {
            unsigned long long u = 0, n = 0, sy = 0, id = 0, io = 0, irq = 0, sirq = 0, st = 0;
            if (fscanf(f, "cpu %llu %llu %llu %llu %llu %llu %llu %llu", &u, &n, &sy, &id, &io, &irq, &sirq, &st) >= 4) {
                unsigned long long total = u + n + sy + id + io + irq + sirq + st;
                unsigned long long idle = id + io;
                if (g_prev_total > 0 && total > g_prev_total) {
                    unsigned long long dt = total - g_prev_total;
                    unsigned long long di = (idle >= g_prev_idle) ? (idle - g_prev_idle) : 0;
                    usage = (double)(dt - di) * 100.0 / (double)dt;
                }
                g_prev_total = total;
                g_prev_idle = idle;
            }
            fclose(f);
        }
        snprintf(buf, sizeof(buf), "{\"usage\":%.1f,\"coreCount\":%ld,\"cores\":[],\"brand\":\"POSIX CPU\"}", usage, cores);
    } else if (strcmp(topic, "system.memory") == 0) {
        unsigned long long mem_total_kb = 0, mem_avail_kb = 0;
        FILE *f = fopen("/proc/meminfo", "r");
        if (f) {
            char line[256];
            while (fgets(line, sizeof(line), f)) {
                unsigned long long v = 0;
                if (sscanf(line, "MemTotal: %llu kB", &v) == 1) mem_total_kb = v;
                else if (sscanf(line, "MemAvailable: %llu kB", &v) == 1) mem_avail_kb = v;
            }
            fclose(f);
        }
        unsigned long long total_b = mem_total_kb * 1024ULL;
        unsigned long long used_b = (mem_total_kb > mem_avail_kb) ? (mem_total_kb - mem_avail_kb) * 1024ULL : 0ULL;
        double gb = 1024.0 * 1024.0 * 1024.0;
        double pct = total_b > 0 ? ((double)used_b * 100.0 / (double)total_b) : 0.0;
        snprintf(buf, sizeof(buf),
            "{\"usedBytes\":%llu,\"totalBytes\":%llu,\"usagePercent\":%.1f,\"usedGb\":%.2f,\"totalGb\":%.2f}",
            used_b, total_b, pct, (double)used_b / gb, (double)total_b / gb);
    } else if (strcmp(topic, "system.disk") == 0) {
        struct statvfs sv;
        if (statvfs("/", &sv) == 0) {
            double total_b = (double)sv.f_blocks * (double)sv.f_frsize;
            double free_b = (double)sv.f_bavail * (double)sv.f_frsize;
            double used_b = total_b - free_b;
            double gb = 1024.0 * 1024.0 * 1024.0;
            double pct = total_b > 0 ? (used_b * 100.0 / total_b) : 0.0;
            snprintf(buf, sizeof(buf),
                "{\"volumes\":[{\"mount\":\"/\",\"name\":\"root\",\"totalGb\":%.1f,\"freeGb\":%.1f,\"usagePercent\":%.1f}]}",
                total_b / gb, free_b / gb, pct);
        } else {
            snprintf(buf, sizeof(buf), "{\"volumes\":[]}");
        }
    } else if (strcmp(topic, "system.network") == 0) {
        unsigned long long total_rx = 0, total_tx = 0;
        FILE *f = fopen("/proc/net/dev", "r");
        if (f) {
            char line[512];
            int line_no = 0;
            while (fgets(line, sizeof(line), f)) {
                if (++line_no <= 2) continue;
                char *colon = strchr(line, ':');
                if (!colon) continue;
                unsigned long long rx = 0, tx = 0, d1 = 0, d2 = 0, d3 = 0, d4 = 0, d5 = 0, d6 = 0, d7 = 0;
                if (sscanf(colon + 1, " %llu %llu %llu %llu %llu %llu %llu %llu %llu",
                           &rx, &d1, &d2, &d3, &d4, &d5, &d6, &d7, &tx) >= 9) {
                    total_rx += rx;
                    total_tx += tx;
                }
            }
            fclose(f);
        }
        snprintf(buf, sizeof(buf), "{\"totalRxBytes\":%llu,\"totalTxBytes\":%llu,\"interfaces\":[]}", total_rx, total_tx);
    } else if (strcmp(topic, "system.battery") == 0) {
        int pct = 100;
        int ac_online = 1;
        FILE *f = fopen("/sys/class/power_supply/BAT0/capacity", "r");
        if (f) { (void)fscanf(f, "%d", &pct); fclose(f); ac_online = 0; }
        snprintf(buf, sizeof(buf), "{\"percent\":%d,\"acOnline\":%s,\"charging\":false,\"present\":%s}",
                 pct, ac_online ? "true" : "false", ac_online ? "false" : "true");
    } else if (strcmp(topic, "system.gpu") == 0) {
        snprintf(buf, sizeof(buf), "{\"adapter\":\"headless-cpu\",\"dedicatedVramMb\":0,\"usedVramMb\":0}");
    } else if (strcmp(topic, "audio.volume") == 0) {
        snprintf(buf, sizeof(buf), "{\"scalar\":0.5,\"percent\":50,\"muted\":false}");
    } else if (strcmp(topic, "audio.fft") == 0) {
        snprintf(buf, sizeof(buf), "{\"active\":false,\"peak\":0.0,\"rms\":0.0,\"bands\":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0],\"sampleRate\":48000,\"frames\":0}");
    } else if (strcmp(topic, "display.brightness") == 0) {
        snprintf(buf, sizeof(buf), "{\"percent\":80}");
    } else if (strcmp(topic, "media.now_playing") == 0) {
        snprintf(buf, sizeof(buf), "{\"active\":false,\"title\":\"\",\"artist\":\"\",\"album\":\"\",\"status\":\"Stopped\"}");
    } else if (strcmp(topic, "os.window") == 0) {
        snprintf(buf, sizeof(buf), "{\"hwnd\":0,\"title\":\"\"}");
    } else if (strcmp(topic, "os.recycle_bin") == 0) {
        snprintf(buf, sizeof(buf), "{\"items\":0,\"bytes\":0}");
    } else if (strcmp(topic, "os.wifi") == 0) {
        snprintf(buf, sizeof(buf), "{\"connected\":false,\"ssid\":\"\",\"signalPercent\":0}");
    } else if (strcmp(topic, "os.bluetooth") == 0) {
        snprintf(buf, sizeof(buf), "{\"enabled\":false,\"connectedCount\":0,\"devices\":[]}");
    } else {
        free(topic);
        return -3;
    }

    free(topic);
    return copy_str(buf, out_ptr, out_cap);
}

int64_t liup_src_exec_builtin_action(const uint8_t *op_ptr, size_t op_len, const uint8_t *args_ptr, size_t args_len, uint8_t *out_ptr, size_t out_cap) {
    (void)args_ptr;
    (void)args_len;
    char *op = dup_cstr(op_ptr, op_len);
    if (!op) return -1;
    char esc[256];
    json_escape(op, strlen(op), esc, sizeof(esc));
    char buf[512];
    snprintf(buf, sizeof(buf), "{\"ok\":true,\"op\":\"%s\",\"platform\":\"posix-stub\"}", esc);
    free(op);
    return copy_str(buf, out_ptr, out_cap);
}

/* POSIX vault envelope: versioned XOR stream keyed from UID + fixed salt so disk blobs aren't raw plaintext.
   On Windows, win_sensors.c uses real CryptProtectData/CryptUnprotectData DPAPI. */
static void posix_xor_transform(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr) {
    uint64_t state = 0x517cc1b727220a95ULL ^ ((uint64_t)getuid() * 0x9e3779b97f4a7c15ULL);
    for (size_t i = 0; i < in_len; i++) {
        state = state * 6364136223846793005ULL + 1442695040888963407ULL;
        uint8_t k = (uint8_t)((state >> 33) & 0xFFu);
        out_ptr[i] = (uint8_t)(in_ptr[i] ^ k);
    }
}

int64_t liup_src_protect_secret(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr, size_t out_cap) {
    if (in_len + 4 > out_cap) return -2;
    out_ptr[0] = 'L'; out_ptr[1] = 'V'; out_ptr[2] = '0'; out_ptr[3] = '1';
    if (in_len > 0) posix_xor_transform(in_ptr, in_len, out_ptr + 4);
    return (int64_t)(in_len + 4);
}

int64_t liup_src_unprotect_secret(const uint8_t *in_ptr, size_t in_len, uint8_t *out_ptr, size_t out_cap) {
    if (in_len < 4 || in_ptr[0] != 'L' || in_ptr[1] != 'V' || in_ptr[2] != '0' || in_ptr[3] != '1') return -1;
    size_t plen = in_len - 4;
    if (plen > out_cap) return -2;
    if (plen > 0) posix_xor_transform(in_ptr + 4, plen, out_ptr);
    return (int64_t)plen;
}

int64_t liup_src_read_shm(const uint8_t *name_ptr, size_t name_len, uint8_t *out_ptr, size_t out_cap) {
    char *name = dup_cstr(name_ptr, name_len);
    if (!name) return -1;
    int fd = shm_open(name, O_RDONLY, 0);
    free(name);
    if (fd < 0) return -1;
    struct stat st;
    if (fstat(fd, &st) != 0 || st.st_size <= 0) {
        close(fd);
        return -1;
    }
    size_t to_read = (size_t)st.st_size;
    if (to_read > out_cap) to_read = out_cap;
    void *m = mmap(NULL, to_read, PROT_READ, MAP_SHARED, fd, 0);
    if (m == MAP_FAILED) {
        close(fd);
        return -1;
    }
    memcpy(out_ptr, m, to_read);
    munmap(m, to_read);
    close(fd);
    return (int64_t)to_read;
}

static uint64_t mono_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000ULL + (uint64_t)(ts.tv_nsec / 1000000L);
}

int64_t liup_src_run_argv(
    const uint8_t *argv_nl_ptr,
    size_t argv_nl_len,
    const uint8_t *cwd_ptr,
    size_t cwd_len,
    uint64_t timeout_ms,
    uint8_t *out_ptr,
    size_t out_cap
) {
    if (!argv_nl_ptr || argv_nl_len == 0) return -1;
    char *raw = (char *)malloc(argv_nl_len + 1);
    if (!raw) return -1;
    memcpy(raw, argv_nl_ptr, argv_nl_len);
    raw[argv_nl_len] = '\0';

    char *argv[128];
    int argc = 0;
    size_t pos = 0;
    while (pos < argv_nl_len && argc < 127) {
        argv[argc++] = raw + pos;
        size_t sl = strlen(raw + pos);
        pos += sl + 1;
    }
    argv[argc] = NULL;
    if (argc == 0 || argv[0][0] == '\0') { free(raw); return -1; }

    char *cwd = (cwd_ptr && cwd_len > 0) ? dup_cstr(cwd_ptr, cwd_len) : NULL;

    int out_pipe[2], err_pipe[2];
    if (pipe(out_pipe) != 0) { free(raw); free(cwd); return -1; }
    if (pipe(err_pipe) != 0) { close(out_pipe[0]); close(out_pipe[1]); free(raw); free(cwd); return -1; }

    pid_t pid = fork();
    if (pid < 0) {
        close(out_pipe[0]); close(out_pipe[1]);
        close(err_pipe[0]); close(err_pipe[1]);
        free(raw); free(cwd);
        return -1;
    }
    if (pid == 0) {
        int devnull = open("/dev/null", O_RDONLY);
        if (devnull >= 0) { dup2(devnull, STDIN_FILENO); close(devnull); }
        dup2(out_pipe[1], STDOUT_FILENO);
        dup2(err_pipe[1], STDERR_FILENO);
        close(out_pipe[0]); close(out_pipe[1]);
        close(err_pipe[0]); close(err_pipe[1]);
        if (cwd) { if (chdir(cwd) != 0) _exit(127); }
        execvp(argv[0], argv);
        _exit(127);
    }

    close(out_pipe[1]);
    close(err_pipe[1]);
    fcntl(out_pipe[0], F_SETFL, O_NONBLOCK);
    fcntl(err_pipe[0], F_SETFL, O_NONBLOCK);

    size_t max_buf = 262144;
    char *stdout_buf = (char *)calloc(1, max_buf + 1);
    char *stderr_buf = (char *)calloc(1, max_buf + 1);
    size_t stdout_len = 0, stderr_len = 0;

    uint64_t eff_timeout = timeout_ms < 100ULL ? 100ULL : timeout_ms;
    uint64_t deadline = mono_ms() + eff_timeout;
    int out_open = 1, err_open = 1;
    int exited = 0, status = 0;
    int timed_out = 0;

    while (out_open || err_open || !exited) {
        uint64_t now = mono_ms();
        if (now >= deadline && !exited) {
            kill(pid, SIGKILL);
            waitpid(pid, &status, 0);
            exited = 1;
            timed_out = 1;
            break;
        }
        if (!exited) {
            pid_t wp = waitpid(pid, &status, WNOHANG);
            if (wp == pid) exited = 1;
        }
        struct pollfd fds[2];
        int nfds = 0;
        if (out_open) { fds[nfds].fd = out_pipe[0]; fds[nfds].events = POLLIN; nfds++; }
        if (err_open) { fds[nfds].fd = err_pipe[0]; fds[nfds].events = POLLIN; nfds++; }
        if (nfds == 0 && exited) break;
        int wait_ms = 20;
        if (deadline > now && (deadline - now) < 20ULL) wait_ms = (int)(deadline - now);
        (void)poll(fds, nfds, wait_ms);

        if (out_open) {
            char tmp[4096];
            ssize_t r = read(out_pipe[0], tmp, sizeof(tmp));
            if (r > 0) {
                size_t copy = (size_t)r;
                if (stdout_len + copy > max_buf) copy = max_buf - stdout_len;
                if (copy > 0) { memcpy(stdout_buf + stdout_len, tmp, copy); stdout_len += copy; }
            } else if (r == 0 || (r < 0 && errno != EAGAIN && errno != EWOULDBLOCK)) {
                out_open = 0;
            }
        }
        if (err_open) {
            char tmp[4096];
            ssize_t r = read(err_pipe[0], tmp, sizeof(tmp));
            if (r > 0) {
                size_t copy = (size_t)r;
                if (stderr_len + copy > max_buf) copy = max_buf - stderr_len;
                if (copy > 0) { memcpy(stderr_buf + stderr_len, tmp, copy); stderr_len += copy; }
            } else if (r == 0 || (r < 0 && errno != EAGAIN && errno != EWOULDBLOCK)) {
                err_open = 0;
            }
        }
    }

    close(out_pipe[0]);
    close(err_pipe[0]);
    free(raw);
    free(cwd);

    if (timed_out) {
        free(stdout_buf);
        free(stderr_buf);
        return -10;
    }

    int code = WIFEXITED(status) ? WEXITSTATUS(status) : -1;
    char *esc_out = (char *)malloc(stdout_len * 2 + 16);
    char *esc_err = (char *)malloc(stderr_len * 2 + 16);
    json_escape(stdout_buf, stdout_len, esc_out, stdout_len * 2 + 16);
    json_escape(stderr_buf, stderr_len, esc_err, stderr_len * 2 + 16);
    free(stdout_buf);
    free(stderr_buf);

    size_t jlen = strlen(esc_out) + strlen(esc_err) + 64;
    char *jbuf = (char *)malloc(jlen);
    snprintf(jbuf, jlen, "{\"exitCode\":%d,\"stdout\":\"%s\",\"stderr\":\"%s\"}", code, esc_out, esc_err);
    free(esc_out);
    free(esc_err);
    int64_t ret = copy_str(jbuf, out_ptr, out_cap);
    free(jbuf);
    return ret;
}

int32_t liup_src_restrict_file_mode(const uint8_t *path_ptr, size_t path_len) {
    char *p = dup_cstr(path_ptr, path_len);
    if (!p) return -1;
    int rc = chmod(p, S_IRUSR | S_IWUSR);
    free(p);
    return rc == 0 ? 0 : -1;
}
