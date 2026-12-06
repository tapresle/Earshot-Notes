// C interface to the macOS Accessibility API, for reading another app's
// windows, such as who is speaking in a Zoom meeting.
#ifndef GC_ACCESSIBILITY_H
#define GC_ACCESSIBILITY_H

#include <stddef.h>
#include <stdint.h>

// Returns 1 if this process may read other apps through Accessibility.
// Never prompts.
int32_t gc_ax_trusted(void);

// Returns 1 if this process may read other apps through Accessibility. When it
// may not, macOS shows its prompt, which points to System Settings, and this
// returns 0 without waiting for an answer.
int32_t gc_ax_request(void);

// Returns the process ID of the first running app with this UTF-8 bundle
// identifier, or 0 when none is running.
int32_t gc_running_app_pid(const char *bundle_id);

// Writes the short version of the app running as `pid`, such as "7.1.9", into
// `version` as UTF-8, or an empty string when it's unknown.
void gc_app_version(int32_t pid, char *version, size_t version_len);

// Reads the windows of the app running as `pid` and returns them as UTF-8 text
// that the caller frees with `gc_ax_free`. Each element is one line of nine
// fields separated by tabs: its depth (0 for a window), role, subrole,
// identifier, title, description, value, HTML element ID (AXDOMIdentifier),
// and HTML classes (AXDOMClassList) separated by spaces. The last two are set
// only in web content, such as an Electron app. Tabs and line breaks inside a
// field are replaced by spaces, and a value that isn't text is empty. The read
// stops after `max_nodes` elements, below `max_depth`, or after
// `budget_seconds`, and waits at most `timeout_seconds` for each answer from
// the app. Returns NULL with a message in `error` when the app can't be read,
// for example without Accessibility permission.
char *gc_ax_windows(int32_t pid, size_t max_nodes, size_t max_depth, double timeout_seconds,
                    double budget_seconds, char *error, size_t error_len);

// Whether the Electron app running as `pid` builds its accessibility tree
// (AXManualAccessibility): 1 on, 0 off, or -1 when the app doesn't say.
int32_t gc_ax_manual_accessibility(int32_t pid);

// Asks the Electron app running as `pid` to build its accessibility tree, or
// to stop. Returns 1 when the app accepted it.
int32_t gc_ax_set_manual_accessibility(int32_t pid, int32_t enabled);

// Frees text returned by `gc_ax_windows`.
void gc_ax_free(char *text);

#endif
