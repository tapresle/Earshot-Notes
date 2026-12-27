// C interface to the data protection keychain, which holds the key of the
// meeting database, and to the Touch ID or password check that protects it.
#ifndef GC_KEYCHAIN_H
#define GC_KEYCHAIN_H

#include <stddef.h>
#include <stdint.h>

// Writes the first keychain access group in this process's own entitlements
// into `group` as UTF-8 and returns 1. Returns 0 when the process has none,
// such as a development build, or when `group` is too small.
int32_t gc_keychain_group(char *group, size_t group_len);

// Reads the item saved for `account` in the access group `group` into `key`.
// Returns 0 when the item has exactly `key_len` bytes, or a Security framework
// error: -25300 means that the group has no such item.
int32_t gc_keychain_read(const char *group, const char *service, const char *account, uint8_t *key,
                         size_t key_len);

// Saves `key` for `account` in the access group `group`, and replaces an
// earlier one. It never leaves this Mac, and it can be read after the first
// unlock. Returns 0 or a Security framework error.
int32_t gc_keychain_save(const char *group, const char *service, const char *account,
                         const uint8_t *key, size_t key_len);

// Deletes the item saved for `account` in the access group `group`. Returns 0
// or a Security framework error: -25300 means that there was none.
int32_t gc_keychain_delete(const char *group, const char *service, const char *account);

// Asks for Touch ID or the Mac password, with `reason` in the prompt, and
// waits for the answer. Never call it on the main thread. Returns 1 when the
// person confirmed, 0 when they didn't, and -1 when this Mac can't ask, such
// as when the account has no password.
int32_t gc_confirm_owner(const char *reason);

#endif
