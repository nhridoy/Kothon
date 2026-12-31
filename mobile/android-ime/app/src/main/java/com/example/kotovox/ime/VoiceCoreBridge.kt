package com.example.kotovox.ime

/**
 * JNI bindings to ext/voice-core/voice_core.h via the C shim in src/main/cpp/voice_core_jni.c.
 * Every function returns the raw JSON envelope: {"ok":true,"data":...} or {"ok":false,"error":{...}}.
 */
object VoiceCoreBridge {
    init {
        System.loadLibrary("kotovox-ime")
    }

    @JvmStatic external fun setDataDir(path: String): String
    @JvmStatic external fun listModels(): String
    @JvmStatic external fun downloadModel(id: String): String
    @JvmStatic external fun deleteModel(id: String): String
    @JvmStatic external fun setActiveModel(id: String): String
    @JvmStatic external fun getEntitlement(): String
    @JvmStatic external fun activateLicense(token: String): String
    @JvmStatic external fun transcribePcm(samples: FloatArray): String
}
