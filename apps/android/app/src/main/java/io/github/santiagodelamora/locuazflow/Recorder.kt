// SPDX-License-Identifier: GPL-3.0-or-later
package io.github.santiagodelamora.locuazflow

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.util.Log
import java.io.ByteArrayOutputStream
import kotlin.math.sqrt

/**
 * Records the microphone as 16 kHz mono 16-bit PCM, in memory only.
 *
 * [onLevel] gets a loudness between 0 and 1 about ten times a second, on the
 * recording thread.
 */
class Recorder(private val onLevel: (Float) -> Unit) {
    private var record: AudioRecord? = null
    private var thread: Thread? = null
    private val pcm = ByteArrayOutputStream()

    @Volatile
    private var running = false

    @Volatile
    private var heardAnything = false

    /**
     * Starts recording. Returns false if the microphone cannot be opened
     * (no permission, or another app holds it). The caller checks the
     * RECORD_AUDIO permission first.
     */
    @SuppressLint("MissingPermission")
    fun start(): Boolean {
        if (running) return true
        val minBuffer = AudioRecord.getMinBufferSize(SAMPLE_RATE, CHANNEL, ENCODING)
        if (minBuffer <= 0) return false
        val r = try {
            AudioRecord(
                MediaRecorder.AudioSource.VOICE_RECOGNITION,
                SAMPLE_RATE,
                CHANNEL,
                ENCODING,
                maxOf(minBuffer, SAMPLE_RATE), // at least half a second
            )
        } catch (e: Exception) {
            Log.w(TAG, "cannot create AudioRecord", e)
            return false
        }
        if (r.state != AudioRecord.STATE_INITIALIZED) {
            r.release()
            return false
        }
        try {
            r.startRecording()
        } catch (e: IllegalStateException) {
            Log.w(TAG, "cannot start recording", e)
            r.release()
            return false
        }
        if (r.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
            r.release()
            return false
        }
        synchronized(pcm) { pcm.reset() }
        heardAnything = false
        record = r
        running = true
        thread = Thread({ loop(r) }, "locuazflow-mic").apply { start() }
        return true
    }

    private fun loop(r: AudioRecord) {
        val buffer = ByteArray(SAMPLE_RATE / 10 * 2) // 100 ms
        while (running) {
            val n = r.read(buffer, 0, buffer.size)
            if (n < 0) {
                Log.w(TAG, "AudioRecord.read failed: $n")
                break
            }
            if (n == 0) continue
            synchronized(pcm) {
                if (pcm.size() < MAX_BYTES) pcm.write(buffer, 0, n)
            }
            val level = rms(buffer, n)
            if (level > 0f) heardAnything = true
            onLevel(minOf(1f, sqrt(level) * 3f))
        }
    }

    /** Stops recording and returns everything recorded since [start]. */
    fun stop(): ByteArray {
        val r = record ?: return ByteArray(0)
        running = false
        try {
            r.stop()
        } catch (_: IllegalStateException) {
        }
        thread?.join(1_000)
        r.release()
        record = null
        thread = null
        return synchronized(pcm) { pcm.toByteArray() }
    }

    /**
     * True if the last recording held only exact zeros: Android silences
     * the microphone that way when an app may not use it right now.
     */
    val wasSilenced: Boolean
        get() = !heardAnything

    val isRecording: Boolean
        get() = running

    companion object {
        const val SAMPLE_RATE = 16_000
        private const val CHANNEL = AudioFormat.CHANNEL_IN_MONO
        private const val ENCODING = AudioFormat.ENCODING_PCM_16BIT

        /** Five minutes; the core cuts long audio at pauses. */
        private const val MAX_BYTES = SAMPLE_RATE * 2 * 300

        /** Root-mean-square of 16-bit little-endian samples, 0..1. */
        fun rms(bytes: ByteArray, length: Int): Float {
            var sum = 0.0
            var count = 0
            var i = 0
            while (i + 1 < length) {
                val s = ((bytes[i + 1].toInt() shl 8) or (bytes[i].toInt() and 0xff)).toShort()
                val x = s / 32768.0
                sum += x * x
                count++
                i += 2
            }
            return if (count == 0) 0f else sqrt(sum / count).toFloat()
        }
    }
}
