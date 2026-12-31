package com.example.kotovox.ime

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Color
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodService
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

class KotoVoxImeService : InputMethodService() {
    private val mainHandler = Handler(Looper.getMainLooper())
    private var statusView: TextView? = null
    private var toggleButton: Button? = null
    private var recording = false
    private var transcribing = false
    private var stopRequested = false
    private var audioRecord: AudioRecord? = null
    private var captureThread: Thread? = null
    private val chunks = mutableListOf<FloatArray>()

    override fun onCreate() {
        super.onCreate()
        val dir = File(filesDir, "kotovox").apply { mkdirs() }
        VoiceCoreBridge.setDataDir(dir.absolutePath)
    }

    override fun onCreateInputView(): View {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Color.rgb(18, 18, 20))
            setPadding(24, 16, 24, 16)
        }

        statusView = TextView(this).apply {
            text = "KotoVox offline dictation"
            setTextColor(Color.rgb(161, 161, 170))
            textSize = 13f
        }

        toggleButton = Button(this).apply {
            text = "Dictate"
            setOnClickListener { onTogglePressed() }
        }

        root.addView(
            statusView,
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        )
        root.addView(
            toggleButton,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
        )
        return root
    }

    override fun onStartInput(attribute: EditorInfo?, restarting: Boolean) {
        super.onStartInput(attribute, restarting)
        cancelCapture()
    }

    override fun onFinishInput() {
        cancelCapture()
        super.onFinishInput()
    }

    override fun onDestroy() {
        cancelCapture()
        super.onDestroy()
    }

    private fun onTogglePressed() {
        if (transcribing) return
        if (recording) {
            stopCaptureAndTranscribe()
        } else {
            startCapture()
        }
    }

    private fun startCapture() {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            setStatus("Grant microphone access to KotoVox in system settings first.")
            return
        }
        val minBuffer = AudioRecord.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT
        )
        if (minBuffer <= 0) {
            setStatus("Audio capture is unavailable on this device.")
            return
        }
        val record = AudioRecord(
            MediaRecorder.AudioSource.VOICE_RECOGNITION,
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
            maxOf(minBuffer, 3200)
        )
        if (record.state != AudioRecord.STATE_INITIALIZED) {
            record.release()
            setStatus("Microphone is busy or unavailable.")
            return
        }

        synchronized(chunks) { chunks.clear() }
        stopRequested = false
        audioRecord = record
        record.startRecording()
        recording = true
        setStatus("Listening…")
        toggleButton?.text = "Stop"

        captureThread = thread(name = "kotovox-capture") {
            val pcm16 = ShortArray(1600)
            while (!stopRequested) {
                val read = record.read(pcm16, 0, pcm16.size)
                if (read > 0) {
                    val floats = FloatArray(read) { pcm16[it] / 32768f }
                    synchronized(chunks) { chunks.add(floats) }
                } else if (read < 0) {
                    break
                }
            }
            runCatching { record.stop() }
            runCatching { record.release() }
        }
    }

    private fun stopCaptureAndTranscribe() {
        if (!recording) return
        recording = false
        stopRequested = true
        setStatus("Transcribing…")
        toggleButton?.text = "Transcribing…"
        toggleButton?.isEnabled = false

        val threadToJoin = captureThread
        captureThread = null
        audioRecord = null
        transcribing = true

        thread(name = "kotovox-transcribe") {
            runCatching { threadToJoin?.join(1500) }
            val samples = synchronized(chunks) {
                val total = chunks.sumOf { it.size }
                val merged = FloatArray(total)
                var offset = 0
                for (chunk in chunks) {
                    chunk.copyInto(merged, offset)
                    offset += chunk.size
                }
                chunks.clear()
                merged
            }
            val response = if (samples.isEmpty()) {
                """{"ok":false,"error":{"code":"EMPTY_AUDIO","message":"No audio captured."}}"""
            } else {
                VoiceCoreBridge.transcribePcm(samples)
            }
            handleTranscriptionResult(response)
        }
    }

    private fun handleTranscriptionResult(response: String) {
        val parsed = parseResult(response)
        mainHandler.post {
            transcribing = false
            toggleButton?.isEnabled = true
            toggleButton?.text = "Dictate"
            if (!parsed.first) {
                setStatus(parsed.third ?: "Transcription failed.")
                return@post
            }
            val text = parsed.second.orEmpty().trim()
            if (text.isEmpty()) {
                setStatus("No speech recognized. Try again.")
                return@post
            }
            currentInputConnection?.commitText(text, 1)
            setStatus("Inserted offline transcription.")
        }
    }

    private fun cancelCapture() {
        if (!recording && !transcribing) return
        recording = false
        stopRequested = true
        runCatching { audioRecord?.stop() }
        runCatching { audioRecord?.release() }
        audioRecord = null
        synchronized(chunks) { chunks.clear() }
        transcribing = false
        setStatus("KotoVox offline dictation")
        toggleButton?.text = "Dictate"
        toggleButton?.isEnabled = true
    }

    private fun setStatus(message: String) {
        mainHandler.post { statusView?.text = message }
    }

    /** Returns (ok, text, errorMessage). */
    private fun parseResult(response: String): Triple<Boolean, String?, String?> {
        return try {
            val root = JSONObject(response)
            if (root.optBoolean("ok", false)) {
                val data = root.optJSONObject("data")
                Triple(true, data?.optString("text").orEmpty(), null)
            } else {
                val err = root.optJSONObject("error")
                Triple(false, null, err?.optString("message") ?: "voice-core error")
            }
        } catch (e: Exception) {
            Triple(false, null, "Invalid response from voice-core: ${e.message}")
        }
    }

    companion object {
        private const val SAMPLE_RATE = 16_000
    }
}
