#import "core_audio.h"

#include <stdio.h>

void gc_set_error(char *error, size_t len, NSString *message, OSStatus status) {
    if (!error || len == 0) return;
    snprintf(error, len, "%s (OSStatus %d)", message.UTF8String, (int)status);
}

OSStatus gc_get_property(AudioObjectID object, AudioObjectPropertySelector selector, UInt32 size,
                         void *out) {
    AudioObjectPropertyAddress address = {selector, kAudioObjectPropertyScopeGlobal,
                                          kAudioObjectPropertyElementMain};
    return AudioObjectGetPropertyData(object, &address, 0, NULL, &size, out);
}
