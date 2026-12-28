#import "audio_tap.h"
#import "core_audio.h"

#import <AppKit/AppKit.h>
#include <libproc.h>
#include <string.h>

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

static NSString *process_path(pid_t pid) {
    char path[PROC_PIDPATHINFO_MAXSIZE];
    int length = proc_pidpath(pid, path, sizeof(path));
    if (length <= 0) return nil;
    return [[NSString alloc] initWithBytes:path length:(NSUInteger)length encoding:NSUTF8StringEncoding];
}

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
            gc_set_error(error, error_len, @"Couldn't list the processes using audio", status);
            return -1;
        }
        size_t written = 0;
        for (NSNumber *object in objects) {
            if (written == max) break;
            AudioObjectID id = object.unsignedIntValue;
            UInt32 running = 0;
            UInt32 size = sizeof(running);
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
