#ifndef CORE_AUDIO_H
#define CORE_AUDIO_H

#import <CoreAudio/CoreAudio.h>
#import <Foundation/Foundation.h>

void gc_set_error(char *error, size_t len, NSString *message, OSStatus status);
OSStatus gc_get_property(AudioObjectID object, AudioObjectPropertySelector selector, UInt32 size,
                         void *out);

#endif
