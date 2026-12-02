// System audio capture through a Core Audio process tap, and microphone permission.
//
// A global tap mixes the output of every process except this one. Taps can only
// be read through an aggregate device, so the tap is attached to a private
// aggregate device built on the default output device, and an IO proc reads it.
//
// Samples arrive at the aggregate device's rate, not the rate in the tap's
// format. The device's rate can change while capturing (a Bluetooth headset
// drops from 48 kHz to 16 or 24 kHz when its microphone opens), so a listener
// tracks it and every buffer is reported with the rate it was captured at.

#import "audio_tap.h"

#import <AVFoundation/AVFoundation.h>
#import <AppKit/AppKit.h>
#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#import <CoreAudio/CoreAudio.h>
#import <Foundation/Foundation.h>
#import <ServiceManagement/ServiceManagement.h>
#import <UserNotifications/UserNotifications.h>
#include <libproc.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dlfcn.h>
#include <unistd.h>

typedef struct {
    AudioObjectID tap;
    AudioObjectID aggregate;
    AudioDeviceIOProcID proc;
    dispatch_queue_t queue;
    gc_audio_callback callback;
    void *context;
    uint32_t channels;
    // Written by rate_listener and read by the IO block. Both run on `queue`,
    // which is serial, so they never race.
    double sample_rate;
    AudioObjectPropertyListenerBlock rate_listener;
    float *scratch;  // interleaving buffer for non-interleaved input
    uint32_t scratch_frames;
} gc_tap;

static const AudioObjectPropertyAddress kNominalRateAddress = {
    kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyElementMain};

static void set_error(char *error, size_t len, NSString *message, OSStatus status) {
    if (!error || len == 0) return;
    snprintf(error, len, "%s (OSStatus %d)", message.UTF8String, (int)status);
}

static void destroy(gc_tap *t) {
    if (t->rate_listener) {
        AudioObjectRemovePropertyListenerBlock(t->aggregate, &kNominalRateAddress, t->queue,
                                               t->rate_listener);
    }
    if (t->proc) AudioDeviceStop(t->aggregate, t->proc);
    // Wait for any IO or rate block already queued so the callback never runs after stop.
    if (t->queue) dispatch_sync(t->queue, ^{});
    if (t->proc) AudioDeviceDestroyIOProcID(t->aggregate, t->proc);
    if (t->aggregate != kAudioObjectUnknown) AudioHardwareDestroyAggregateDevice(t->aggregate);
    if (t->tap != kAudioObjectUnknown) AudioHardwareDestroyProcessTap(t->tap);
    free(t->scratch);
    t->rate_listener = nil;
    t->queue = nil;
    free(t);
}

static OSStatus get_property(AudioObjectID object, AudioObjectPropertySelector selector, UInt32 size,
                             void *out) {
    AudioObjectPropertyAddress address = {selector, kAudioObjectPropertyScopeGlobal,
                                          kAudioObjectPropertyElementMain};
    return AudioObjectGetPropertyData(object, &address, 0, NULL, &size, out);
}

static NSArray<NSNumber *> *own_process(void) {
    pid_t pid = getpid();
    AudioObjectPropertyAddress address = {kAudioHardwarePropertyTranslatePIDToProcessObject,
                                          kAudioObjectPropertyScopeGlobal,
                                          kAudioObjectPropertyElementMain};
    AudioObjectID process = kAudioObjectUnknown;
    UInt32 size = sizeof(process);
    OSStatus status = AudioObjectGetPropertyData(kAudioObjectSystemObject, &address, sizeof(pid),
                                                 &pid, &size, &process);
    // A process that has never produced audio has no object yet; nothing to exclude.
    if (status != noErr || process == kAudioObjectUnknown) return @[];
    return @[ @(process) ];
}

void *gc_system_audio_start(gc_audio_callback callback, void *context, gc_audio_format *format,
                            char *error, size_t error_len) {
    gc_tap *t = calloc(1, sizeof(gc_tap));
    t->tap = kAudioObjectUnknown;
    t->aggregate = kAudioObjectUnknown;
    t->callback = callback;
    t->context = context;

    @autoreleasepool {
        CATapDescription *description =
            [[CATapDescription alloc] initStereoGlobalTapButExcludeProcesses:own_process()];
        description.UUID = [NSUUID UUID];
        description.name = @"Earshot Notes system audio";
        description.privateTap = YES;
        description.muteBehavior = CATapUnmuted;

        OSStatus status = AudioHardwareCreateProcessTap(description, &t->tap);
        if (status != noErr) {
            set_error(error, error_len, @"Couldn't create the system audio tap", status);
            destroy(t);
            return NULL;
        }

        AudioStreamBasicDescription asbd = {0};
        status = get_property(t->tap, kAudioTapPropertyFormat, sizeof(asbd), &asbd);
        if (status != noErr) {
            set_error(error, error_len, @"Couldn't read the system audio format", status);
            destroy(t);
            return NULL;
        }
        if (asbd.mFormatID != kAudioFormatLinearPCM || !(asbd.mFormatFlags & kAudioFormatFlagIsFloat) ||
            asbd.mBitsPerChannel != 32 || asbd.mChannelsPerFrame == 0) {
            set_error(error, error_len, @"The system audio format isn't 32-bit float PCM", 0);
            destroy(t);
            return NULL;
        }
        t->channels = asbd.mChannelsPerFrame;

        // The default output device is where calls play. The default system output
        // device is only where alert sounds play, and can be a different device.
        AudioObjectID output = kAudioObjectUnknown;
        status = get_property(kAudioObjectSystemObject, kAudioHardwarePropertyDefaultOutputDevice,
                              sizeof(output), &output);
        CFStringRef output_uid = NULL;
        if (status == noErr) {
            status = get_property(output, kAudioDevicePropertyDeviceUID, sizeof(output_uid), &output_uid);
        }
        if (status != noErr || !output_uid) {
            set_error(error, error_len, @"Couldn't find the default output device", status);
            destroy(t);
            return NULL;
        }
        NSString *outputUID = CFBridgingRelease(output_uid);
        CFStringRef output_name = NULL;
        if (get_property(output, kAudioObjectPropertyName, sizeof(output_name), &output_name) == noErr &&
            output_name) {
            NSString *name = CFBridgingRelease(output_name);
            strlcpy(format->device_name, name.UTF8String ?: "", sizeof(format->device_name));
        }

        NSDictionary *aggregate = @{
            @kAudioAggregateDeviceNameKey : @"Earshot Notes capture",
            @kAudioAggregateDeviceUIDKey : [NSUUID UUID].UUIDString,
            @kAudioAggregateDeviceMainSubDeviceKey : outputUID,
            @kAudioAggregateDeviceIsPrivateKey : @YES,
            @kAudioAggregateDeviceIsStackedKey : @NO,
            @kAudioAggregateDeviceTapAutoStartKey : @YES,
            @kAudioAggregateDeviceSubDeviceListKey : @[ @{@kAudioSubDeviceUIDKey : outputUID} ],
            @kAudioAggregateDeviceTapListKey : @[ @{
                @kAudioSubTapDriftCompensationKey : @YES,
                @kAudioSubTapUIDKey : description.UUID.UUIDString,
            } ],
        };
        status = AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)aggregate, &t->aggregate);
        if (status != noErr) {
            set_error(error, error_len, @"Couldn't create the capture device", status);
            destroy(t);
            return NULL;
        }

        // Fall back to the tap's rate only if the device won't report its own.
        Float64 device_rate = 0;
        if (get_property(t->aggregate, kAudioDevicePropertyNominalSampleRate, sizeof(device_rate),
                         &device_rate) != noErr ||
            device_rate <= 0) {
            device_rate = asbd.mSampleRate;
        }
        t->sample_rate = device_rate;

        t->queue = dispatch_queue_create("earshot.system-audio", DISPATCH_QUEUE_SERIAL);
        gc_tap *captured = t;
        status = AudioDeviceCreateIOProcIDWithBlock(
            &t->proc, t->aggregate, t->queue,
            ^(const AudioTimeStamp *now, const AudioBufferList *input, const AudioTimeStamp *input_time,
              AudioBufferList *output_data, const AudioTimeStamp *output_time) {
                (void)now; (void)input_time; (void)output_data; (void)output_time;
                if (!input || input->mNumberBuffers == 0) return;
                uint32_t channels = captured->channels;
                if (input->mNumberBuffers == 1) {
                    const AudioBuffer *buffer = &input->mBuffers[0];
                    uint32_t frames = buffer->mDataByteSize / (sizeof(float) * channels);
                    captured->callback(captured->context, buffer->mData, frames, channels,
                                       captured->sample_rate);
                    return;
                }
                // Non-interleaved: one buffer per channel.
                uint32_t frames = input->mBuffers[0].mDataByteSize / sizeof(float);
                if (frames > captured->scratch_frames) {
                    free(captured->scratch);
                    captured->scratch = malloc(sizeof(float) * frames * channels);
                    captured->scratch_frames = captured->scratch ? frames : 0;
                    if (!captured->scratch) return;
                }
                uint32_t buffers = input->mNumberBuffers < channels ? input->mNumberBuffers : channels;
                for (uint32_t c = 0; c < buffers; c++) {
                    const float *src = input->mBuffers[c].mData;
                    for (uint32_t f = 0; f < frames; f++) captured->scratch[f * channels + c] = src[f];
                }
                captured->callback(captured->context, captured->scratch, frames, channels,
                                   captured->sample_rate);
            });
        if (status != noErr) {
            t->proc = NULL;
            set_error(error, error_len, @"Couldn't attach to the capture device", status);
            destroy(t);
            return NULL;
        }

        t->rate_listener = ^(UInt32 count, const AudioObjectPropertyAddress *addresses) {
            (void)count; (void)addresses;
            Float64 rate = 0;
            if (get_property(captured->aggregate, kAudioDevicePropertyNominalSampleRate, sizeof(rate),
                             &rate) == noErr &&
                rate > 0) {
                captured->sample_rate = rate;
            }
        };
        status = AudioObjectAddPropertyListenerBlock(t->aggregate, &kNominalRateAddress, t->queue,
                                                     t->rate_listener);
        if (status != noErr) {
            t->rate_listener = nil;
            set_error(error, error_len, @"Couldn't watch the capture device's sample rate", status);
            destroy(t);
            return NULL;
        }

        status = AudioDeviceStart(t->aggregate, t->proc);
        if (status != noErr) {
            set_error(error, error_len, @"Couldn't start system audio capture", status);
            destroy(t);
            return NULL;
        }

        format->sample_rate = device_rate;
        format->tap_sample_rate = asbd.mSampleRate;
        format->channels = t->channels;
    }
    return t;
}

void gc_system_audio_stop(void *handle) {
    if (handle) destroy((gc_tap *)handle);
}

typedef struct {
    dispatch_queue_t queue;
    AudioObjectPropertyListenerBlock listener;
} gc_watch;

static const AudioObjectPropertyAddress kDefaultOutputAddress = {
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyElementMain};

void *gc_output_device_watch(gc_device_change_callback callback, void *context, char *error,
                             size_t error_len) {
    gc_watch *w = calloc(1, sizeof(gc_watch));
    w->queue = dispatch_queue_create("earshot.output-device", DISPATCH_QUEUE_SERIAL);
    w->listener = ^(UInt32 count, const AudioObjectPropertyAddress *addresses) {
        (void)count; (void)addresses;
        callback(context);
    };
    OSStatus status = AudioObjectAddPropertyListenerBlock(kAudioObjectSystemObject,
                                                          &kDefaultOutputAddress, w->queue, w->listener);
    if (status != noErr) {
        set_error(error, error_len, @"Couldn't watch the default output device", status);
        w->listener = nil;
        w->queue = nil;
        free(w);
        return NULL;
    }
    return w;
}

void gc_output_device_unwatch(void *handle) {
    if (!handle) return;
    gc_watch *w = (gc_watch *)handle;
    AudioObjectRemovePropertyListenerBlock(kAudioObjectSystemObject, &kDefaultOutputAddress, w->queue,
                                           w->listener);
    // Wait for a notification already queued so the callback never runs after this returns.
    dispatch_sync(w->queue, ^{});
    w->listener = nil;
    w->queue = nil;
    free(w);
}

// Which processes use microphone input. Core Audio keeps an object for every
// process that uses audio; kAudioProcessPropertyIsRunningInput says whether it
// is capturing now.

static const AudioObjectPropertyAddress kProcessListAddress = {
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyElementMain};
static const AudioObjectPropertyAddress kRunningInputAddress = {
    kAudioProcessPropertyIsRunningInput, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyElementMain};

static NSArray<NSNumber *> *process_objects(OSStatus *status) {
    UInt32 size = 0;
    *status = AudioObjectGetPropertyDataSize(kAudioObjectSystemObject, &kProcessListAddress, 0,
                                             NULL, &size);
    if (*status != noErr) return nil;
    NSMutableData *data = [NSMutableData dataWithLength:size];
    *status = AudioObjectGetPropertyData(kAudioObjectSystemObject, &kProcessListAddress, 0, NULL,
                                         &size, data.mutableBytes);
    if (*status != noErr) return nil;
    const AudioObjectID *ids = data.bytes;
    UInt32 count = size / sizeof(AudioObjectID);
    NSMutableArray<NSNumber *> *objects = [NSMutableArray arrayWithCapacity:count];
    for (UInt32 i = 0; i < count; i++) [objects addObject:@(ids[i])];
    return objects;
}

// The process's executable path, from the kernel, or nil once it has exited.
static NSString *process_path(pid_t pid) {
    char path[PROC_PIDPATHINFO_MAXSIZE];
    int length = proc_pidpath(pid, path, sizeof(path));
    if (length <= 0) return nil;
    return [[NSString alloc] initWithBytes:path length:(NSUInteger)length encoding:NSUTF8StringEncoding];
}

// The app a process belongs to. Browsers and Electron apps capture audio in a
// helper bundled inside the app and started directly, which Launch Services
// doesn't know as an app. So the name comes from the executable's path: the
// outermost .app in it, else the app Launch Services knows, else the
// executable's own name.
static NSString *app_name(pid_t pid) {
    NSString *path = process_path(pid);
    NSMutableArray<NSString *> *outer = [NSMutableArray array];
    for (NSString *component in path.pathComponents) {
        [outer addObject:component];
        if ([component.pathExtension isEqualToString:@"app"]) {
            return [[NSFileManager defaultManager]
                       displayNameAtPath:[NSString pathWithComponents:outer]]
                .stringByDeletingPathExtension;
        }
    }
    NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
    if (app.localizedName.length > 0) return app.localizedName;
    return path.lastPathComponent ?: @"";
}

void gc_process_app_name(int32_t pid, char *name, size_t name_len) {
    @autoreleasepool {
        strlcpy(name, app_name(pid).UTF8String ?: "", name_len);
    }
}

int32_t gc_mic_users(gc_mic_user *users, size_t max, char *error, size_t error_len) {
    @autoreleasepool {
        OSStatus status = noErr;
        NSArray<NSNumber *> *objects = process_objects(&status);
        if (!objects) {
            set_error(error, error_len, @"Couldn't list the processes using audio", status);
            return -1;
        }
        size_t written = 0;
        for (NSNumber *object in objects) {
            if (written == max) break;
            AudioObjectID id = object.unsignedIntValue;
            UInt32 running = 0;
            UInt32 size = sizeof(running);
            // A process can exit between listing and reading; skip it.
            if (AudioObjectGetPropertyData(id, &kRunningInputAddress, 0, NULL, &size, &running) !=
                    noErr ||
                !running) {
                continue;
            }
            AudioObjectPropertyAddress pidAddress = {kAudioProcessPropertyPID,
                                                     kAudioObjectPropertyScopeGlobal,
                                                     kAudioObjectPropertyElementMain};
            pid_t pid = 0;
            size = sizeof(pid);
            if (AudioObjectGetPropertyData(id, &pidAddress, 0, NULL, &size, &pid) != noErr) {
                continue;
            }
            AudioObjectPropertyAddress bundleAddress = {kAudioProcessPropertyBundleID,
                                                        kAudioObjectPropertyScopeGlobal,
                                                        kAudioObjectPropertyElementMain};
            CFStringRef bundle = NULL;
            size = sizeof(bundle);
            if (AudioObjectGetPropertyData(id, &bundleAddress, 0, NULL, &size, &bundle) != noErr) {
                bundle = NULL;
            }
            NSString *bundleId = (__bridge_transfer NSString *)bundle;
            gc_mic_user *user = &users[written++];
            user->pid = pid;
            strlcpy(user->bundle_id, bundleId.UTF8String ?: "", sizeof(user->bundle_id));
            strlcpy(user->name, app_name(pid).UTF8String ?: "", sizeof(user->name));
        }
        return (int32_t)written;
    }
}

@interface GCMicUsersWatch : NSObject
@property(nonatomic, strong) dispatch_queue_t queue;
@property(nonatomic, copy) AudioObjectPropertyListenerBlock listListener;
@property(nonatomic, copy) AudioObjectPropertyListenerBlock inputListener;
// The process objects that have `inputListener` attached. Touched only on `queue`.
@property(nonatomic, strong) NSMutableSet<NSNumber *> *watched;
@end

@implementation GCMicUsersWatch
@end

// Attaches the input listener to processes that appeared and detaches it from
// ones that left. Runs on the watch's queue.
static void follow_processes(GCMicUsersWatch *w) {
    OSStatus status = noErr;
    NSArray<NSNumber *> *objects = process_objects(&status);
    if (!objects) return;
    NSSet<NSNumber *> *current = [NSSet setWithArray:objects];
    for (NSNumber *gone in [w.watched copy]) {
        if ([current containsObject:gone]) continue;
        // The object may already be gone, which removes its listeners anyway.
        AudioObjectRemovePropertyListenerBlock(gone.unsignedIntValue, &kRunningInputAddress,
                                               w.queue, w.inputListener);
        [w.watched removeObject:gone];
    }
    for (NSNumber *object in current) {
        if ([w.watched containsObject:object]) continue;
        if (AudioObjectAddPropertyListenerBlock(object.unsignedIntValue, &kRunningInputAddress,
                                                w.queue, w.inputListener) == noErr) {
            [w.watched addObject:object];
        }
    }
}

void *gc_mic_users_watch(gc_device_change_callback callback, void *context, char *error,
                         size_t error_len) {
    GCMicUsersWatch *w = [GCMicUsersWatch new];
    w.queue = dispatch_queue_create("earshot.mic-users", DISPATCH_QUEUE_SERIAL);
    w.watched = [NSMutableSet set];
    w.inputListener = ^(UInt32 count, const AudioObjectPropertyAddress *addresses) {
        (void)count; (void)addresses;
        callback(context);
    };
    __weak GCMicUsersWatch *weak = w;
    w.listListener = ^(UInt32 count, const AudioObjectPropertyAddress *addresses) {
        (void)count; (void)addresses;
        GCMicUsersWatch *strong = weak;
        if (strong) follow_processes(strong);
        callback(context);
    };
    OSStatus status = AudioObjectAddPropertyListenerBlock(
        kAudioObjectSystemObject, &kProcessListAddress, w.queue, w.listListener);
    if (status != noErr) {
        set_error(error, error_len, @"Couldn't watch the processes using audio", status);
        return NULL;
    }
    dispatch_sync(w.queue, ^{ follow_processes(w); });
    return (__bridge_retained void *)w;
}

void gc_mic_users_unwatch(void *handle) {
    if (!handle) return;
    GCMicUsersWatch *w = (__bridge_transfer GCMicUsersWatch *)handle;
    AudioObjectRemovePropertyListenerBlock(kAudioObjectSystemObject, &kProcessListAddress, w.queue,
                                           w.listListener);
    dispatch_sync(w.queue, ^{
        for (NSNumber *object in w.watched) {
            AudioObjectRemovePropertyListenerBlock(object.unsignedIntValue, &kRunningInputAddress,
                                                   w.queue, w.inputListener);
        }
        [w.watched removeAllObjects];
    });
    // Wait for a notification already queued so the callback never runs after this returns.
    dispatch_sync(w.queue, ^{});
}

// Notifications. UNUserNotificationCenter aborts the process when it isn't an
// app bundle, as in tests and unbundled development builds, so every call
// checks first.

static NSString *const kAskCategory = @"earshot.ask";
static NSString *const kRecordAction = @"earshot.record";
static NSString *const kNotNowAction = @"earshot.not-now";

static _Atomic(gc_notification_answer_callback) answer_callback;

void gc_notifications_on_answer(gc_notification_answer_callback callback) {
    atomic_store(&answer_callback, callback);
}

@interface GCNotificationPresenter : NSObject <UNUserNotificationCenterDelegate>
@end

@implementation GCNotificationPresenter
// Shows notifications while Earshot Notes is the frontmost app too.
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))completionHandler {
    (void)center; (void)notification;
    completionHandler(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
}

// Passes Record and Not now on. Clicking the notification itself, or closing
// it, answers nothing.
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
    didReceiveNotificationResponse:(UNNotificationResponse *)response
             withCompletionHandler:(void (^)(void))completionHandler {
    (void)center;
    NSString *action = response.actionIdentifier;
    gc_notification_answer_callback callback = atomic_load(&answer_callback);
    BOOL record = [action isEqualToString:kRecordAction];
    if (callback && (record || [action isEqualToString:kNotNowAction])) {
        callback(response.notification.request.identifier.UTF8String, record ? 1 : 0);
    }
    completionHandler();
}
@end

static UNUserNotificationCenter *notification_center(void) {
    if (![[NSBundle mainBundle].bundlePath.pathExtension isEqualToString:@"app"]) return nil;
    static GCNotificationPresenter *presenter;
    static dispatch_once_t once;
    UNUserNotificationCenter *center = [UNUserNotificationCenter currentNotificationCenter];
    dispatch_once(&once, ^{
        presenter = [GCNotificationPresenter new];
        center.delegate = presenter;
        UNNotificationAction *record =
            [UNNotificationAction actionWithIdentifier:kRecordAction
                                                 title:@"Record"
                                               options:UNNotificationActionOptionNone];
        UNNotificationAction *notNow =
            [UNNotificationAction actionWithIdentifier:kNotNowAction
                                                 title:@"Not now"
                                               options:UNNotificationActionOptionNone];
        UNNotificationCategory *ask =
            [UNNotificationCategory categoryWithIdentifier:kAskCategory
                                                   actions:@[ record, notNow ]
                                         intentIdentifiers:@[]
                                                   options:UNNotificationCategoryOptionNone];
        [center setNotificationCategories:[NSSet setWithObject:ask]];
    });
    return center;
}

void gc_notifications_request(void) {
    [notification_center() requestAuthorizationWithOptions:UNAuthorizationOptionAlert
                                          completionHandler:^(BOOL granted, NSError *failure) {
                                              (void)granted; (void)failure;
                                          }];
}

// Hands a notification to macOS and waits up to 2 seconds for it to accept.
// Returns 1 once accepted, 0 outside an app bundle, or -1 with macOS's reason
// in `error`.
static int32_t post(NSString *identifier, const char *title, const char *body,
                    NSString *category, char *error, size_t error_len) {
    UNUserNotificationCenter *center = notification_center();
    if (!center) return 0;
    UNMutableNotificationContent *content = [UNMutableNotificationContent new];
    content.title = [NSString stringWithUTF8String:title] ?: @"";
    content.body = [NSString stringWithUTF8String:body] ?: @"";
    if (category) content.categoryIdentifier = category;
    UNNotificationRequest *request = [UNNotificationRequest requestWithIdentifier:identifier
                                                                          content:content
                                                                          trigger:nil];
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block NSString *failure = nil;
    [center addNotificationRequest:request
             withCompletionHandler:^(NSError *refused) {
                 if (refused) {
                     failure = [NSString stringWithFormat:@"%@ (%@ %ld)", refused.localizedDescription,
                                                          refused.domain, (long)refused.code];
                 }
                 dispatch_semaphore_signal(done);
             }];
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 2 * NSEC_PER_SEC)) != 0) {
        if (error && error_len) strlcpy(error, "macOS didn't accept it within 2 seconds", error_len);
        return -1;
    }
    if (failure) {
        if (error && error_len) strlcpy(error, failure.UTF8String ?: "", error_len);
        return -1;
    }
    return 1;
}

int32_t gc_notification_post(const char *title, const char *body, char *error, size_t error_len) {
    @autoreleasepool {
        return post([NSUUID UUID].UUIDString, title, body, nil, error, error_len);
    }
}

int32_t gc_notification_ask(const char *identifier, const char *title, const char *body,
                            char *error, size_t error_len) {
    @autoreleasepool {
        NSString *ident = [NSString stringWithUTF8String:identifier];
        if (ident.length == 0) {
            if (error && error_len) strlcpy(error, "the question has no identifier", error_len);
            return -1;
        }
        return post(ident, title, body, kAskCategory, error, error_len);
    }
}

static NSString *setting_name(UNNotificationSetting setting) {
    switch (setting) {
        case UNNotificationSettingEnabled: return @"on";
        case UNNotificationSettingDisabled: return @"off";
        default: return @"unsupported";
    }
}

int32_t gc_notifications_describe(char *description, size_t description_len) {
    @autoreleasepool {
        UNUserNotificationCenter *center = notification_center();
        if (!center) return 0;
        dispatch_semaphore_t done = dispatch_semaphore_create(0);
        __block NSString *text = nil;
        [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *s) {
            NSString *authorization;
            switch (s.authorizationStatus) {
                case UNAuthorizationStatusNotDetermined: authorization = @"not asked"; break;
                case UNAuthorizationStatusDenied: authorization = @"denied"; break;
                case UNAuthorizationStatusAuthorized: authorization = @"allowed"; break;
                case UNAuthorizationStatusProvisional: authorization = @"provisional"; break;
                default: authorization = @"other"; break;
            }
            NSString *style;
            switch (s.alertStyle) {
                case UNAlertStyleBanner: style = @"banners"; break;
                case UNAlertStyleAlert: style = @"alerts"; break;
                default: style = @"none"; break;
            }
            text = [NSString stringWithFormat:@"permission %@, style %@, alerts %@, "
                                              @"Notification Center %@, lock screen %@",
                                              authorization, style, setting_name(s.alertSetting),
                                              setting_name(s.notificationCenterSetting),
                                              setting_name(s.lockScreenSetting)];
            dispatch_semaphore_signal(done);
        }];
        if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 2 * NSEC_PER_SEC)) != 0) {
            return 0;
        }
        strlcpy(description, text.UTF8String ?: "", description_len);
        return 1;
    }
}

void gc_notification_remove(const char *identifier) {
    UNUserNotificationCenter *center = notification_center();
    NSString *ident = [NSString stringWithUTF8String:identifier];
    if (!center || ident.length == 0) return;
    [center removePendingNotificationRequestsWithIdentifiers:@[ ident ]];
    [center removeDeliveredNotificationsWithIdentifiers:@[ ident ]];
}

int32_t gc_notifications_status(void) {
    UNUserNotificationCenter *center = notification_center();
    if (!center) return -1;
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block int32_t status = -1;
    [center getNotificationSettingsWithCompletionHandler:^(UNNotificationSettings *settings) {
        switch (settings.authorizationStatus) {
            case UNAuthorizationStatusNotDetermined: status = 0; break;
            case UNAuthorizationStatusDenied: status = 1; break;
            default: status = 2; break;
        }
        dispatch_semaphore_signal(done);
    }];
    if (dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 2 * NSEC_PER_SEC)) != 0) {
        return -1;
    }
    return status;
}

int32_t gc_mic_authorization_status(void) {
    return (int32_t)[AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
}

int32_t gc_mic_request_access(void) {
    if ([AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio] ==
        AVAuthorizationStatusAuthorized) {
        return 1;
    }
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block BOOL granted = NO;
    [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio
                             completionHandler:^(BOOL ok) {
                                 granted = ok;
                                 dispatch_semaphore_signal(done);
                             }];
    dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
    return granted ? 1 : 0;
}

// The private TCC framework has the only API that checks and requests system
// audio recording permission. It's resolved at runtime so a future macOS that
// changes it degrades to "unknown" instead of failing to launch.
static CFStringRef const kAudioCaptureService = CFSTR("kTCCServiceAudioCapture");
typedef long (*tcc_preflight_fn)(CFStringRef service, CFDictionaryRef options);
typedef void (*tcc_request_fn)(CFStringRef service, CFDictionaryRef options, void (^callback)(BOOL granted));

static void *tcc_symbol(const char *name) {
    static void *handle;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        handle = dlopen("/System/Library/PrivateFrameworks/TCC.framework/Versions/A/TCC", RTLD_NOW);
    });
    return handle ? dlsym(handle, name) : NULL;
}

int32_t gc_system_audio_authorization_status(void) {
    tcc_preflight_fn preflight = (tcc_preflight_fn)tcc_symbol("TCCAccessPreflight");
    if (!preflight) return -1;
    switch (preflight(kAudioCaptureService, NULL)) {
        case 0: return 3;  // authorized
        case 1: return 2;  // denied
        default: return 0; // not determined
    }
}

int32_t gc_system_audio_request_access(void) {
    tcc_request_fn request = (tcc_request_fn)tcc_symbol("TCCAccessRequest");
    if (!request) return -1;
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    __block BOOL granted = NO;
    request(kAudioCaptureService, NULL, ^(BOOL ok) {
        granted = ok;
        dispatch_semaphore_signal(done);
    });
    dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
    return granted ? 1 : 0;
}

int32_t gc_login_item_status(void) {
    return (int32_t)SMAppService.mainAppService.status;
}

int32_t gc_login_item_set(int32_t enabled, char *error, size_t error_len) {
    NSError *failure = nil;
    SMAppService *service = SMAppService.mainAppService;
    BOOL ok = enabled ? [service registerAndReturnError:&failure]
                      : [service unregisterAndReturnError:&failure];
    if (!ok && error && error_len > 0) {
        snprintf(error, error_len, "%s",
                 failure.localizedDescription.UTF8String ?: "unknown error");
    }
    return ok ? 1 : 0;
}

int32_t gc_launched_as_login_item(void) {
    NSAppleEventDescriptor *event = [NSAppleEventManager sharedAppleEventManager].currentAppleEvent;
    if (!event || event.eventID != kAEOpenApplication) return 0;
    NSAppleEventDescriptor *data = [event paramDescriptorForKeyword:keyAEPropData];
    return data && data.enumCodeValue == keyAELaunchedAsLogInItem ? 1 : 0;
}

int32_t gc_set_app_icon(const uint8_t *image, size_t len) {
    NSImage *icon = [[NSImage alloc] initWithData:[NSData dataWithBytes:image length:len]];
    if (!icon) return 0;
    // AppKit must be used on the main thread.
    dispatch_block_t apply = ^{ NSApplication.sharedApplication.applicationIconImage = icon; };
    if (NSThread.isMainThread) {
        apply();
    } else {
        dispatch_async(dispatch_get_main_queue(), apply);
    }
    return 1;
}

// Showing the Dock icon finishes asynchronously, and hiding it again before
// that settles makes macOS redraw the whole menu bar. A hide this soon after a
// show waits until the interval has passed.
static const NSTimeInterval kSettleAfterShow = 1.0;

// The observer waiting for the app to become inactive, if a hide is pending.
static id pending_hide;
// Bumped by every show and hide, so a delayed hide that's been superseded does nothing.
static NSUInteger dock_generation;
static NSDate *last_show;

static void cancel_pending_hide(void) {
    if (pending_hide) {
        [NSNotificationCenter.defaultCenter removeObserver:pending_hide];
        pending_hide = nil;
    }
}

static void hide_now(void) {
    NSApplication *app = NSApplication.sharedApplication;
    if (!app.isActive) {
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        return;
    }
    pending_hide = [NSNotificationCenter.defaultCenter
        addObserverForName:NSApplicationDidResignActiveNotification
                    object:app
                     queue:NSOperationQueue.mainQueue
                usingBlock:^(NSNotification *note) {
                    (void)note;
                    cancel_pending_hide();
                    [NSApplication.sharedApplication
                        setActivationPolicy:NSApplicationActivationPolicyAccessory];
                }];
    [app hide:nil];
}

void gc_hide_dock_icon(void) {
    cancel_pending_hide();
    NSUInteger generation = ++dock_generation;
    NSTimeInterval wait = last_show ? kSettleAfterShow + last_show.timeIntervalSinceNow : 0;
    if (wait <= 0) {
        hide_now();
        return;
    }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(wait * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
                       if (generation == dock_generation) hide_now();
                   });
}

void gc_show_dock_icon(void) {
    cancel_pending_hide();
    ++dock_generation;
    last_show = [NSDate date];
    NSApplication *app = NSApplication.sharedApplication;
    [app setActivationPolicy:NSApplicationActivationPolicyRegular];
    [app unhide:nil];
}
