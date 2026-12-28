#import "audio_tap.h"
#import "core_audio.h"

#include <stdlib.h>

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
        gc_set_error(error, error_len, @"Couldn't watch the default output device", status);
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
    dispatch_sync(w->queue, ^{});
    w->listener = nil;
    w->queue = nil;
    free(w);
}
