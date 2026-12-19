// C interface to macOS system audio capture, recording permissions, and the
// login item.
#ifndef GC_AUDIO_TAP_H
#define GC_AUDIO_TAP_H

#include <stddef.h>
#include <stdint.h>

// Receives interleaved float samples on a Core Audio thread, with the rate the
// capture device is running at now. The rate can change during a capture, for
// example when a Bluetooth headset switches profile. Must not block.
typedef void (*gc_audio_callback)(void *context, const float *interleaved, uint32_t frames,
                                  uint32_t channels, double sample_rate);

typedef struct {
    // The capture device's rate when capture started.
    double sample_rate;
    // The rate the tap's format reports, for diagnostics. It isn't the capture rate.
    double tap_sample_rate;
    uint32_t channels;
    // The output device being captured, as UTF-8, possibly truncated.
    char device_name[128];
} gc_audio_format;

// Starts capturing everything the system plays, except this process. Returns an
// opaque handle, or NULL with a message in `error` on failure.
void *gc_system_audio_start(gc_audio_callback callback, void *context, gc_audio_format *format,
                            char *error, size_t error_len);

// Stops capture. When this returns, the callback will not run again.
void gc_system_audio_stop(void *handle);

// Called on a private queue after the default output device changes, for
// example when AirPods connect. Must not block.
typedef void (*gc_device_change_callback)(void *context);

// Starts watching the default output device. Returns an opaque handle, or NULL
// with a message in `error` on failure.
void *gc_output_device_watch(gc_device_change_callback callback, void *context, char *error,
                             size_t error_len);

// Stops watching. When this returns, the callback will not run again.
void gc_output_device_unwatch(void *handle);

// A process using microphone input.
typedef struct {
    int32_t pid;
    // The process's bundle identifier as UTF-8, or empty.
    char bundle_id[256];
    // The app to name it by, as UTF-8, or empty. A helper inside another app,
    // such as a browser's audio service, is named after the outer app.
    char name[128];
} gc_mic_user;

// Writes the app to name this process by into `name` as UTF-8, or an empty
// string when there's none. A helper inside another app is named after the
// outer app.
void gc_process_app_name(int32_t pid, char *name, size_t name_len);

// Fills `users` with up to `max` processes using microphone input now, and
// returns how many it wrote, or -1 with a message in `error`.
int32_t gc_mic_users(gc_mic_user *users, size_t max, char *error, size_t error_len);

// Asks for permission to show notifications, if it hasn't been asked before,
// without waiting for the answer. Does nothing outside an app bundle.
void gc_notifications_request(void);

// Shows a notification with this UTF-8 title and body, and waits up to 2
// seconds for macOS to accept it. Returns 1 once accepted, 0 outside an app
// bundle, where notifications aren't available, or -1 with macOS's reason in
// `error`. Accepted isn't shown: settings or Focus can still hide it.
int32_t gc_notification_post(const char *title, const char *body, char *error, size_t error_len);

// Called with a question's UTF-8 identifier and 1 for Record or 0 for Not now.
// Clicking the notification itself or closing it calls nothing.
typedef void (*gc_notification_answer_callback)(const char *identifier, int32_t record);

// Sets the one function that receives answers to questions. It may run on any
// thread and must not block.
void gc_notifications_on_answer(gc_notification_answer_callback callback);

// Shows a notification with Record and Not now buttons, under this UTF-8
// identifier. Returns as `gc_notification_post` does.
int32_t gc_notification_ask(const char *identifier, const char *title, const char *body,
                            char *error, size_t error_len);

// Writes a one-line description of the app's notification settings, such as
// its permission and alert style, into `description`. Returns 1, or 0 outside
// an app bundle or when macOS didn't answer within 2 seconds.
int32_t gc_notifications_describe(char *description, size_t description_len);

// Removes the notification with this UTF-8 identifier, shown or not yet shown.
void gc_notification_remove(const char *identifier);

// Whether the app may show notifications: -1 unavailable (outside an app
// bundle, or macOS didn't answer in time), 0 not asked yet, 1 denied,
// 2 allowed. Waits up to 2 seconds; don't call on the main thread.
int32_t gc_notifications_status(void);

// Microphone permission, matching AVAuthorizationStatus:
// 0 not determined, 1 restricted, 2 denied, 3 authorized.
int32_t gc_mic_authorization_status(void);

// Shows the permission prompt if needed and blocks until it is answered.
// Returns 1 if access is granted. Do not call on the main thread.
int32_t gc_mic_request_access(void);

// System audio recording permission (kTCCServiceAudioCapture), through the
// private TCC framework loaded at runtime. Returns 0 not determined,
// 2 denied, 3 authorized, or -1 when the framework isn't available.
int32_t gc_system_audio_authorization_status(void);

// Shows the system audio prompt if needed and blocks until it is answered.
// Returns 1 if granted, 0 if denied, or -1 when the framework isn't
// available. Do not call on the main thread.
int32_t gc_system_audio_request_access(void);

// Sets the Dock icon from PNG or other image data. A bundled app gets its icon
// from the bundle; a development build, which isn't bundled, needs this.
// Returns 1 on success.
int32_t gc_set_app_icon(const uint8_t *image, size_t len);

// Hides the Dock icon the way menu bar apps do: hides the app first, so macOS
// hands focus to the next app with its usual app switch, then drops the Dock
// icon once the app is inactive. Dropping it while the app is frontmost, or
// within a second of showing it, makes macOS redraw the whole menu bar, so a
// hide that soon after a show waits. Call on the main thread.
void gc_hide_dock_icon(void);

// Shows the Dock icon again, cancelling a pending gc_hide_dock_icon. Call on
// the main thread.
void gc_show_dock_icon(void);

// Whether the app opens at login (SMAppService.mainAppService): 0 not
// registered, 1 enabled, 2 waiting for approval in System Settings, 3 not
// found (for example, an app that isn't bundled).
int32_t gc_login_item_status(void);

// Turns opening at login on or off. Returns 1 on success, or 0 with a message
// in `error`.
int32_t gc_login_item_set(int32_t enabled, char *error, size_t error_len);

// Returns 1 if macOS opened the app as a login item. Only meaningful while the
// app is finishing launching.
int32_t gc_launched_as_login_item(void);

// Returns 1 while the left mouse button is down, anywhere on the screen, else 0.
int gc_mouse_button_down(void);

typedef void (*gc_hover_callback)(void *context, int32_t inside);

// Calls `callback` with `context` on the main thread, with 1 when the mouse
// moves over the content view of `window` and 0 when it leaves, even while the
// window is not the key window. While the pointer is inside and the callback
// makes the window ignore mouse events, it repeats until the pointer leaves
// or the window accepts events again. `window` is the NSWindow pointer of an open
// window; for any other pointer it returns 0 and never uses the pointer. A
// window tracks one callback; a second call for the same window does nothing.
// Call on the main thread.
// Returns 1 when tracking started, else 0, and then never calls `callback`.
int32_t gc_track_hover(void *window, gc_hover_callback callback, void *context);

#endif
