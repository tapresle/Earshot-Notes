#import "audio_tap.h"

#import <AppKit/AppKit.h>
#import <objc/runtime.h>

@interface GCHoverTracker : NSObject
@property(nonatomic) gc_hover_callback callback;
@property(nonatomic) void *context;
@property(nonatomic, weak) NSWindow *window;
@property(nonatomic) BOOL checking;
@end

@implementation GCHoverTracker
- (void)checkPointer {
    NSWindow *window = self.window;
    BOOL inside = window.isVisible && NSPointInRect(window.mouseLocationOutsideOfEventStream,
                                                   window.contentView.bounds);
    self.callback(self.context, inside);
    if (inside && window.ignoresMouseEvents && !self.checking) {
        self.checking = YES;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC / 60), dispatch_get_main_queue(), ^{
            self.checking = NO;
            if (self.window.ignoresMouseEvents) {
                [self checkPointer];
            }
        });
    }
}

- (void)mouseEntered:(NSEvent *)event {
    (void)event;
    [self checkPointer];
}

- (void)mouseExited:(NSEvent *)event {
    (void)event;
    [self checkPointer];
}
@end

static char tracker_key;

static NSWindow *open_window(void *pointer) {
    for (NSWindow *window in NSApplication.sharedApplication.windows) {
        if ((__bridge void *)window == pointer) {
            return window;
        }
    }
    return nil;
}

int32_t gc_track_hover(void *window, gc_hover_callback callback, void *context) {
    if (!NSThread.isMainThread || callback == NULL) {
        return 0;
    }
    NSView *view = open_window(window).contentView;
    if (view == nil || objc_getAssociatedObject(view, &tracker_key) != nil) {
        return 0;
    }
    GCHoverTracker *tracker = [GCHoverTracker new];
    tracker.window = view.window;
    tracker.callback = callback;
    tracker.context = context;
    NSTrackingAreaOptions options = NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways |
                                    NSTrackingInVisibleRect;
    NSTrackingArea *area = [[NSTrackingArea alloc] initWithRect:NSZeroRect
                                                        options:options
                                                          owner:tracker
                                                       userInfo:nil];
    objc_setAssociatedObject(view, &tracker_key, tracker, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    [view addTrackingArea:area];
    return 1;
}
