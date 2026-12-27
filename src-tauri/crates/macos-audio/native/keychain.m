#import "keychain.h"

#import <Foundation/Foundation.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <Security/Security.h>

static NSMutableDictionary *item(const char *group, const char *service, const char *account) {
    return [@{
        (id)kSecClass : (id)kSecClassGenericPassword,
        (id)kSecUseDataProtectionKeychain : @YES,
        (id)kSecAttrAccessGroup : @(group),
        (id)kSecAttrService : @(service),
        (id)kSecAttrAccount : @(account),
    } mutableCopy];
}

int32_t gc_keychain_group(char *group, size_t group_len) {
    @autoreleasepool {
        SecTaskRef task = SecTaskCreateFromSelf(kCFAllocatorDefault);
        if (task == NULL) return 0;
        id groups = CFBridgingRelease(
            SecTaskCopyValueForEntitlement(task, CFSTR("keychain-access-groups"), NULL));
        CFRelease(task);
        if (![groups isKindOfClass:NSArray.class]) return 0;
        id first = [groups firstObject];
        if (![first isKindOfClass:NSString.class]) return 0;
        return strlcpy(group, [first UTF8String], group_len) < group_len;
    }
}

int32_t gc_keychain_read(const char *group, const char *service, const char *account, uint8_t *key,
                         size_t key_len) {
    @autoreleasepool {
        NSMutableDictionary *query = item(group, service, account);
        query[(id)kSecReturnData] = @YES;
        CFTypeRef found = NULL;
        OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &found);
        if (status != errSecSuccess) return status;
        NSData *data = CFBridgingRelease(found);
        if (data.length != key_len) return errSecDecode;
        [data getBytes:key length:key_len];
        return errSecSuccess;
    }
}

int32_t gc_keychain_save(const char *group, const char *service, const char *account,
                         const uint8_t *key, size_t key_len) {
    @autoreleasepool {
        NSDictionary *value = @{
            (id)kSecValueData : [NSData dataWithBytes:key length:key_len],
            (id)kSecAttrAccessible : (id)kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        };
        NSMutableDictionary *query = item(group, service, account);
        OSStatus status =
            SecItemUpdate((__bridge CFDictionaryRef)query, (__bridge CFDictionaryRef)value);
        if (status != errSecItemNotFound) return status;
        [query addEntriesFromDictionary:value];
        return SecItemAdd((__bridge CFDictionaryRef)query, NULL);
    }
}

int32_t gc_keychain_delete(const char *group, const char *service, const char *account) {
    @autoreleasepool {
        return SecItemDelete((__bridge CFDictionaryRef)item(group, service, account));
    }
}

int32_t gc_confirm_owner(const char *reason) {
    @autoreleasepool {
        LAContext *context = [LAContext new];
        if (![context canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:nil]) return -1;
        dispatch_semaphore_t answered = dispatch_semaphore_create(0);
        __block int32_t confirmed = 0;
        [context evaluatePolicy:LAPolicyDeviceOwnerAuthentication
                localizedReason:@(reason)
                          reply:^(BOOL success, NSError *error) {
                              (void)error;
                              confirmed = success ? 1 : 0;
                              dispatch_semaphore_signal(answered);
                          }];
        dispatch_semaphore_wait(answered, DISPATCH_TIME_FOREVER);
        return confirmed;
    }
}
