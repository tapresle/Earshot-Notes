#import "audio_tap.h"

#import <Foundation/Foundation.h>
#import <UserNotifications/UserNotifications.h>
#include <stdatomic.h>
#include <string.h>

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
- (void)userNotificationCenter:(UNUserNotificationCenter *)center
       willPresentNotification:(UNNotification *)notification
         withCompletionHandler:(void (^)(UNNotificationPresentationOptions))completionHandler {
    (void)center; (void)notification;
    completionHandler(UNNotificationPresentationOptionBanner | UNNotificationPresentationOptionList);
}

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
