/*
 * JNI shim over ext/voice-core/voice_core.h.
 * Build the Rust static library per Android ABI into prebuilt/<abi>/libvoice_core.a.
 */
#include <jni.h>
#include <stddef.h>
#include <stdint.h>
#include "voice_core.h"

static jstring take_json(JNIEnv *env, char *json) {
    if (json == NULL) {
        return (*env)->NewStringUTF(
            env,
            "{\"ok\":false,\"error\":{\"code\":\"NULL_RESPONSE\",\"message\":\"voice-core returned null\"}}"
        );
    }
    jstring result = (*env)->NewStringUTF(env, json);
    voice_core_string_free(json);
    return result;
}

static jstring call_with_string(JNIEnv *env, jstring arg, char *(*fn)(const char *)) {
    if (arg == NULL) {
        char *res = fn(NULL);
        return take_json(env, res);
    }
    const char *utf8 = (*env)->GetStringUTFChars(env, arg, NULL);
    if (utf8 == NULL) {
        return take_json(env, NULL);
    }
    char *res = fn(utf8);
    (*env)->ReleaseStringUTFChars(env, arg, utf8);
    return take_json(env, res);
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_setDataDir(JNIEnv *env, jclass cls, jstring path) {
    (void)cls;
    return call_with_string(env, path, voice_core_set_data_dir);
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_listModels(JNIEnv *env, jclass cls) {
    (void)cls;
    return take_json(env, voice_core_list_models());
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_downloadModel(JNIEnv *env, jclass cls, jstring id) {
    (void)cls;
    return call_with_string(env, id, voice_core_download_model);
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_deleteModel(JNIEnv *env, jclass cls, jstring id) {
    (void)cls;
    return call_with_string(env, id, voice_core_delete_model);
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_setActiveModel(JNIEnv *env, jclass cls, jstring id) {
    (void)cls;
    return call_with_string(env, id, voice_core_set_active_model);
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_getEntitlement(JNIEnv *env, jclass cls) {
    (void)cls;
    return take_json(env, voice_core_get_entitlement());
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_activateLicense(JNIEnv *env, jclass cls, jstring token) {
    (void)cls;
    return call_with_string(env, token, voice_core_activate_license);
}

JNIEXPORT jstring JNICALL
Java_com_binarytech_kothon_ime_VoiceCoreBridge_transcribePcm(
    JNIEnv *env,
    jclass cls,
    jfloatArray samples
) {
    (void)cls;
    if (samples == NULL) {
        return take_json(env, voice_core_transcribe_pcm(NULL, 0));
    }
    jsize len = (*env)->GetArrayLength(env, samples);
    jfloat *buf = (*env)->GetFloatArrayElements(env, samples, NULL);
    if (buf == NULL) {
        return take_json(env, NULL);
    }
    char *res = voice_core_transcribe_pcm((const float *)buf, (size_t)len);
    (*env)->ReleaseFloatArrayElements(env, samples, buf, JNI_ABORT);
    return take_json(env, res);
}
