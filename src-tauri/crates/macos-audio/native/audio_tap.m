#import "audio_tap.h"
#import "core_audio.h"

#import <CoreAudio/AudioHardwareTapping.h>
#import <CoreAudio/CATapDescription.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef struct {
    AudioObjectID tap;
    AudioObjectID aggregate;
    AudioDeviceIOProcID proc;
    dispatch_queue_t queue;
    gc_audio_callback callback;
    void *context;
    uint32_t channels;
    double sample_rate;
    AudioObjectPropertyListenerBlock rate_listener;
    float *scratch;
    uint32_t scratch_frames;
} gc_tap;

static const AudioObjectPropertyAddress kNominalRateAddress = {
    kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyElementMain};

static void destroy(gc_tap *t) {
    if (t->rate_listener) {
        AudioObjectRemovePropertyListenerBlock(t->aggregate, &kNominalRateAddress, t->queue,
                                               t->rate_listener);
    }
    if (t->proc) AudioDeviceStop(t->aggregate, t->proc);
    if (t->queue) dispatch_sync(t->queue, ^{});
    if (t->proc) AudioDeviceDestroyIOProcID(t->aggregate, t->proc);
    if (t->aggregate != kAudioObjectUnknown) AudioHardwareDestroyAggregateDevice(t->aggregate);
    if (t->tap != kAudioObjectUnknown) AudioHardwareDestroyProcessTap(t->tap);
    free(t->scratch);
    t->rate_listener = nil;
    t->queue = nil;
    free(t);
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
    if (status != noErr || process == kAudioObjectUnknown) return @[];
    return @[ @(process) ];
}

static BOOL create_tap(gc_tap *t, NSUUID *tap_uuid, char *error, size_t error_len) {
    CATapDescription *description =
        [[CATapDescription alloc] initStereoGlobalTapButExcludeProcesses:own_process()];
    description.UUID = tap_uuid;
    description.name = @"Earshot Notes system audio";
    description.privateTap = YES;
    description.muteBehavior = CATapUnmuted;

    OSStatus status = AudioHardwareCreateProcessTap(description, &t->tap);
    if (status != noErr) {
        gc_set_error(error, error_len, @"Couldn't create the system audio tap", status);
        return NO;
    }
    return YES;
}

static BOOL read_tap_format(gc_tap *t, Float64 *tap_rate, char *error, size_t error_len) {
    AudioStreamBasicDescription asbd = {0};
    OSStatus status = gc_get_property(t->tap, kAudioTapPropertyFormat, sizeof(asbd), &asbd);
    if (status != noErr) {
        gc_set_error(error, error_len, @"Couldn't read the system audio format", status);
        return NO;
    }
    if (asbd.mFormatID != kAudioFormatLinearPCM || !(asbd.mFormatFlags & kAudioFormatFlagIsFloat) ||
        asbd.mBitsPerChannel != 32 || asbd.mChannelsPerFrame == 0) {
        gc_set_error(error, error_len, @"The system audio format isn't 32-bit float PCM", 0);
        return NO;
    }
    t->channels = asbd.mChannelsPerFrame;
    *tap_rate = asbd.mSampleRate;
    return YES;
}

static NSString *find_output_device_uid(char *name, size_t name_len, char *error, size_t error_len) {
    AudioObjectID output = kAudioObjectUnknown;
    OSStatus status = gc_get_property(kAudioObjectSystemObject,
                                      kAudioHardwarePropertyDefaultOutputDevice, sizeof(output),
                                      &output);
    CFStringRef uid = NULL;
    if (status == noErr) {
        status = gc_get_property(output, kAudioDevicePropertyDeviceUID, sizeof(uid), &uid);
    }
    if (status != noErr || !uid) {
        gc_set_error(error, error_len, @"Couldn't find the default output device", status);
        return nil;
    }
    CFStringRef output_name = NULL;
    if (gc_get_property(output, kAudioObjectPropertyName, sizeof(output_name), &output_name) == noErr &&
        output_name) {
        NSString *found = CFBridgingRelease(output_name);
        strlcpy(name, found.UTF8String ?: "", name_len);
    }
    return CFBridgingRelease(uid);
}

static BOOL create_capture_device(gc_tap *t, NSUUID *tap_uuid, NSString *output_uid, char *error,
                                  size_t error_len) {
    NSDictionary *aggregate = @{
        @kAudioAggregateDeviceNameKey : @"Earshot Notes capture",
        @kAudioAggregateDeviceUIDKey : [NSUUID UUID].UUIDString,
        @kAudioAggregateDeviceMainSubDeviceKey : output_uid,
        @kAudioAggregateDeviceIsPrivateKey : @YES,
        @kAudioAggregateDeviceIsStackedKey : @NO,
        @kAudioAggregateDeviceTapAutoStartKey : @YES,
        @kAudioAggregateDeviceSubDeviceListKey : @[ @{@kAudioSubDeviceUIDKey : output_uid} ],
        @kAudioAggregateDeviceTapListKey : @[ @{
            @kAudioSubTapDriftCompensationKey : @YES,
            @kAudioSubTapUIDKey : tap_uuid.UUIDString,
        } ],
    };
    OSStatus status =
        AudioHardwareCreateAggregateDevice((__bridge CFDictionaryRef)aggregate, &t->aggregate);
    if (status != noErr) {
        gc_set_error(error, error_len, @"Couldn't create the capture device", status);
        return NO;
    }
    return YES;
}

static Float64 capture_rate(gc_tap *t, Float64 tap_rate) {
    Float64 device_rate = 0;
    if (gc_get_property(t->aggregate, kAudioDevicePropertyNominalSampleRate, sizeof(device_rate),
                        &device_rate) != noErr ||
        device_rate <= 0) {
        return tap_rate;
    }
    return device_rate;
}

static BOOL grow_scratch(gc_tap *t, uint32_t frames) {
    if (frames <= t->scratch_frames) return YES;
    free(t->scratch);
    t->scratch = malloc(sizeof(float) * frames * t->channels);
    t->scratch_frames = t->scratch ? frames : 0;
    return t->scratch != NULL;
}

static void deliver(gc_tap *t, const AudioBufferList *input) {
    if (!input || input->mNumberBuffers == 0) return;
    uint32_t channels = t->channels;
    if (input->mNumberBuffers == 1) {
        const AudioBuffer *buffer = &input->mBuffers[0];
        uint32_t frames = buffer->mDataByteSize / (sizeof(float) * channels);
        t->callback(t->context, buffer->mData, frames, channels, t->sample_rate);
        return;
    }
    uint32_t frames = input->mBuffers[0].mDataByteSize / sizeof(float);
    if (!grow_scratch(t, frames)) return;
    uint32_t buffers = input->mNumberBuffers < channels ? input->mNumberBuffers : channels;
    for (uint32_t c = 0; c < buffers; c++) {
        const float *src = input->mBuffers[c].mData;
        for (uint32_t f = 0; f < frames; f++) t->scratch[f * channels + c] = src[f];
    }
    t->callback(t->context, t->scratch, frames, channels, t->sample_rate);
}

static BOOL attach_to_capture_device(gc_tap *t, char *error, size_t error_len) {
    OSStatus status = AudioDeviceCreateIOProcIDWithBlock(
        &t->proc, t->aggregate, t->queue,
        ^(const AudioTimeStamp *now, const AudioBufferList *input, const AudioTimeStamp *input_time,
          AudioBufferList *output_data, const AudioTimeStamp *output_time) {
            (void)now; (void)input_time; (void)output_data; (void)output_time;
            deliver(t, input);
        });
    if (status != noErr) {
        t->proc = NULL;
        gc_set_error(error, error_len, @"Couldn't attach to the capture device", status);
        return NO;
    }
    return YES;
}

static BOOL watch_capture_rate(gc_tap *t, char *error, size_t error_len) {
    t->rate_listener = ^(UInt32 count, const AudioObjectPropertyAddress *addresses) {
        (void)count; (void)addresses;
        Float64 rate = 0;
        if (gc_get_property(t->aggregate, kAudioDevicePropertyNominalSampleRate, sizeof(rate),
                            &rate) == noErr &&
            rate > 0) {
            t->sample_rate = rate;
        }
    };
    OSStatus status = AudioObjectAddPropertyListenerBlock(t->aggregate, &kNominalRateAddress, t->queue,
                                                          t->rate_listener);
    if (status != noErr) {
        t->rate_listener = nil;
        gc_set_error(error, error_len, @"Couldn't watch the capture device's sample rate", status);
        return NO;
    }
    return YES;
}

static BOOL start_capture(gc_tap *t, gc_audio_format *format, char *error, size_t error_len) {
    NSUUID *tap_uuid = [NSUUID UUID];
    Float64 tap_rate = 0;
    if (!create_tap(t, tap_uuid, error, error_len)) return NO;
    if (!read_tap_format(t, &tap_rate, error, error_len)) return NO;
    NSString *output_uid =
        find_output_device_uid(format->device_name, sizeof(format->device_name), error, error_len);
    if (!output_uid) return NO;
    if (!create_capture_device(t, tap_uuid, output_uid, error, error_len)) return NO;

    Float64 device_rate = capture_rate(t, tap_rate);
    t->sample_rate = device_rate;
    t->queue = dispatch_queue_create("earshot.system-audio", DISPATCH_QUEUE_SERIAL);
    if (!attach_to_capture_device(t, error, error_len)) return NO;
    if (!watch_capture_rate(t, error, error_len)) return NO;

    OSStatus status = AudioDeviceStart(t->aggregate, t->proc);
    if (status != noErr) {
        gc_set_error(error, error_len, @"Couldn't start system audio capture", status);
        return NO;
    }
    format->sample_rate = device_rate;
    format->tap_sample_rate = tap_rate;
    format->channels = t->channels;
    return YES;
}

void *gc_system_audio_start(gc_audio_callback callback, void *context, gc_audio_format *format,
                            char *error, size_t error_len) {
    gc_tap *t = calloc(1, sizeof(gc_tap));
    t->tap = kAudioObjectUnknown;
    t->aggregate = kAudioObjectUnknown;
    t->callback = callback;
    t->context = context;
    @autoreleasepool {
        if (!start_capture(t, format, error, error_len)) {
            destroy(t);
            return NULL;
        }
    }
    return t;
}

void gc_system_audio_stop(void *handle) {
    if (handle) destroy((gc_tap *)handle);
}
