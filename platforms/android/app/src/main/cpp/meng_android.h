#ifndef MENG_ANDROID_H
#define MENG_ANDROID_H

#ifdef __cplusplus
extern "C" {
#endif

char* meng_android_core_api_version(void);
int meng_android_check_demo_manifest(void);
void meng_android_string_free(char* value);

#ifdef __cplusplus
}
#endif

#endif
