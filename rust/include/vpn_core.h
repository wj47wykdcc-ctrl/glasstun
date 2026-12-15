/* Hand-maintained to match rust/vpn-core/src/ffi.rs exactly.
 * If you add/change an #[no_mangle] fn there, update this header too
 * (or wire up `cbindgen` in CI to generate it automatically — see
 * rust/cbindgen.toml). */
#ifndef VPN_CORE_H
#define VPN_CORE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef void (*vpn_core_log_fn)(int32_t level, const char *message);

/* Call once at process startup, before vpn_core_start. */
void vpn_core_set_logger(vpn_core_log_fn callback);

/* Returns the bound local SOCKS5 port (>0) on success, or:
 *   -1 already running
 *   -2 bad JSON / unsupported or invalid config
 *   -3 other I/O error
 */
int32_t vpn_core_start(const char *config_json);

/* 0 on success, -3 if nothing was running. */
int32_t vpn_core_stop(void);

/* Caller must free the result with vpn_core_free_string. */
char *vpn_core_stats_json(void);

void vpn_core_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* VPN_CORE_H */
