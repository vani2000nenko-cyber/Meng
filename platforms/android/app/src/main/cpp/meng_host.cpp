#include <jni.h>

#include "meng_android.h"

extern "C" JNIEXPORT jstring JNICALL
Java_com_meng_app_MainActivity_nativeCoreApiVersion(JNIEnv* env, jobject) {
    char* value = meng_android_core_api_version();
    if (value == nullptr) {
        return nullptr;
    }
    jstring result = env->NewStringUTF(value);
    meng_android_string_free(value);
    return result;
}

extern "C" JNIEXPORT jint JNICALL
Java_com_meng_app_MainActivity_nativeCheckDemoManifest(JNIEnv*, jobject) {
    return static_cast<jint>(meng_android_check_demo_manifest());
}
