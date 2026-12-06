#import "accessibility.h"

#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <Foundation/Foundation.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int32_t gc_ax_trusted(void) {
    return AXIsProcessTrusted() ? 1 : 0;
}

int32_t gc_ax_request(void) {
    @autoreleasepool {
        NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt : @YES};
        return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options) ? 1 : 0;
    }
}

int32_t gc_running_app_pid(const char *bundle_id) {
    @autoreleasepool {
        NSString *identifier = [NSString stringWithUTF8String:bundle_id ?: ""];
        if (identifier.length == 0) return 0;
        NSArray<NSRunningApplication *> *apps =
            [NSRunningApplication runningApplicationsWithBundleIdentifier:identifier];
        for (NSRunningApplication *app in apps) {
            if (!app.terminated) return app.processIdentifier;
        }
        return 0;
    }
}

void gc_app_version(int32_t pid, char *version, size_t version_len) {
    if (!version || version_len == 0) return;
    version[0] = '\0';
    @autoreleasepool {
        NSRunningApplication *app = [NSRunningApplication runningApplicationWithProcessIdentifier:pid];
        NSURL *url = app.bundleURL;
        if (!url) return;
        NSString *value = [NSBundle bundleWithURL:url].infoDictionary[@"CFBundleShortVersionString"];
        if ([value isKindOfClass:[NSString class]]) {
            strlcpy(version, value.UTF8String ?: "", version_len);
        }
    }
}

static NSString *text_attribute(AXUIElementRef element, CFStringRef attribute) {
    CFTypeRef value = NULL;
    if (AXUIElementCopyAttributeValue(element, attribute, &value) != kAXErrorSuccess || !value) {
        return @"";
    }
    NSString *text = @"";
    if (CFGetTypeID(value) == CFStringGetTypeID()) {
        text = [(__bridge NSString *)value copy];
    }
    CFRelease(value);
    return text;
}

static NSString *field(NSString *text) {
    NSCharacterSet *breaks = [NSCharacterSet characterSetWithCharactersInString:@"\t\r\n"];
    return [[text componentsSeparatedByCharactersInSet:breaks] componentsJoinedByString:@" "];
}

static NSString *classes_of(AXUIElementRef element) {
    CFTypeRef value = NULL;
    if (AXUIElementCopyAttributeValue(element, CFSTR("AXDOMClassList"), &value) != kAXErrorSuccess ||
        !value) {
        return @"";
    }
    NSString *joined = @"";
    if (CFGetTypeID(value) == CFArrayGetTypeID()) {
        NSMutableArray<NSString *> *names = [NSMutableArray array];
        for (id name in (__bridge NSArray *)value) {
            if ([name isKindOfClass:[NSString class]]) [names addObject:name];
        }
        joined = [names componentsJoinedByString:@" "];
    }
    CFRelease(value);
    return joined;
}

static NSArray *children_of(AXUIElementRef element) {
    CFTypeRef value = NULL;
    if (AXUIElementCopyAttributeValue(element, kAXChildrenAttribute, &value) != kAXErrorSuccess ||
        !value) {
        return @[];
    }
    if (CFGetTypeID(value) != CFArrayGetTypeID()) {
        CFRelease(value);
        return @[];
    }
    return (__bridge_transfer NSArray *)value;
}

static void set_message(char *error, size_t len, NSString *message) {
    if (!error || len == 0) return;
    strlcpy(error, message.UTF8String ?: "", len);
}

char *gc_ax_windows(int32_t pid, size_t max_nodes, size_t max_depth, double timeout_seconds,
                    double budget_seconds, char *error, size_t error_len) {
    @autoreleasepool {
        if (!AXIsProcessTrusted()) {
            set_message(error, error_len, @"Accessibility access isn't allowed");
            return NULL;
        }
        AXUIElementRef app = AXUIElementCreateApplication(pid);
        if (!app) {
            set_message(error, error_len, @"the app isn't running");
            return NULL;
        }
        AXUIElementSetMessagingTimeout(app, (float)timeout_seconds);
        CFTypeRef windows = NULL;
        AXError status = AXUIElementCopyAttributeValue(app, kAXWindowsAttribute, &windows);
        CFRelease(app);
        if (status != kAXErrorSuccess || !windows || CFGetTypeID(windows) != CFArrayGetTypeID()) {
            if (windows) CFRelease(windows);
            set_message(error, error_len,
                        [NSString stringWithFormat:@"couldn't list the app's windows (AXError %d)",
                                                   (int)status]);
            return NULL;
        }
        NSArray *roots = (__bridge_transfer NSArray *)windows;
        NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:budget_seconds];
        NSMutableString *out = [NSMutableString string];
        NSMutableArray *stack = [NSMutableArray array];
        for (id window in roots.reverseObjectEnumerator) {
            [stack addObject:@[ window, @0 ]];
        }
        size_t visited = 0;
        while (stack.count > 0 && visited < max_nodes && deadline.timeIntervalSinceNow > 0) {
            NSArray *entry = stack.lastObject;
            [stack removeLastObject];
            AXUIElementRef element = (__bridge AXUIElementRef)entry[0];
            size_t depth = [entry[1] unsignedIntegerValue];
            visited++;
            [out appendFormat:@"%zu\t%@\t%@\t%@\t%@\t%@\t%@\t%@\t%@\n", depth,
                              field(text_attribute(element, kAXRoleAttribute)),
                              field(text_attribute(element, kAXSubroleAttribute)),
                              field(text_attribute(element, kAXIdentifierAttribute)),
                              field(text_attribute(element, kAXTitleAttribute)),
                              field(text_attribute(element, kAXDescriptionAttribute)),
                              field(text_attribute(element, kAXValueAttribute)),
                              field(text_attribute(element, CFSTR("AXDOMIdentifier"))),
                              field(classes_of(element))];
            if (depth + 1 > max_depth) continue;
            NSArray *children = children_of(element);
            for (id child in children.reverseObjectEnumerator) {
                [stack addObject:@[ child, @(depth + 1) ]];
            }
        }
        return strdup(out.UTF8String ?: "");
    }
}

int32_t gc_ax_manual_accessibility(int32_t pid) {
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app) return -1;
    CFTypeRef value = NULL;
    AXError status = AXUIElementCopyAttributeValue(app, CFSTR("AXManualAccessibility"), &value);
    CFRelease(app);
    if (status != kAXErrorSuccess || !value) return -1;
    int32_t on = -1;
    if (CFGetTypeID(value) == CFBooleanGetTypeID()) on = CFBooleanGetValue(value) ? 1 : 0;
    CFRelease(value);
    return on;
}

int32_t gc_ax_set_manual_accessibility(int32_t pid, int32_t enabled) {
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    if (!app) return 0;
    AXUIElementSetMessagingTimeout(app, 0.5f);
    AXError status = AXUIElementSetAttributeValue(app, CFSTR("AXManualAccessibility"),
                                                  enabled ? kCFBooleanTrue : kCFBooleanFalse);
    CFRelease(app);
    return status == kAXErrorSuccess ? 1 : 0;
}

void gc_ax_free(char *text) {
    free(text);
}
