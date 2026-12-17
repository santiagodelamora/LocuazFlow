// SPDX-License-Identifier: GPL-3.0-or-later
package io.github.santiagodelamora.locuazflow

import android.app.Activity
import android.os.Bundle
import android.os.SystemClock
import android.text.InputType
import android.util.Log
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import io.github.santiagodelamora.locuazflow.core.InstallListener
import io.github.santiagodelamora.locuazflow.core.InstallProgress
import io.github.santiagodelamora.locuazflow.core.coreVersion
import io.github.santiagodelamora.locuazflow.core.nativeVersions
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * End-to-end check run by CI in the emulator (`am start -n
 * io.github.santiagodelamora.locuazflow/.SelfTestActivity`):
 *
 * 1. loads the native libraries;
 * 2. downloads the default model through the core, as the app does;
 * 3. loads it and transcribes its sample recording `test_wavs/es.wav`, both
 *    from the file and as raw PCM like the keyboard sends;
 * 4. focuses a text field so the keyboard opens for a screenshot.
 *
 * Results go to logcat with the tag `LocuazFlow`; the last line starts with
 * `SELFTEST PASS` or `SELFTEST FAIL`. Only the shell and the system can
 * start this activity (it requires the DUMP permission).
 */
class SelfTestActivity : Activity() {
    private lateinit var output: TextView
    private lateinit var field: EditText

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        output = TextView(this).apply { setPadding(32, 32, 32, 32) }
        field = EditText(this).apply {
            hint = getString(R.string.step_try_hint)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            minLines = 2
        }
        setContentView(
            LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                addView(output)
                addView(field)
            },
        )
        Thread({ run() }, "locuazflow-selftest").start()
    }

    private fun log(line: String) {
        Log.i(TAG, line)
        runOnUiThread { output.append(line + "\n") }
    }

    private fun run() {
        try {
            log("SELFTEST native: core ${coreVersion()}, ${nativeVersions()}")
            val core = Core.get(this)
            val id = core.defaultModelId()

            var started = SystemClock.elapsedRealtime()
            var lastTenth = -1
            core.installModel(
                id,
                object : InstallListener {
                    override fun onProgress(progress: InstallProgress) {
                        val tenth = ((progress.fraction ?: 0f) * 10).toInt()
                        if (tenth != lastTenth && !progress.unpacking) {
                            lastTenth = tenth
                            log("SELFTEST download ${tenth * 10} % (${progress.downloadedBytes / 1_000_000uL} MB)")
                        }
                    }
                },
            )
            log("SELFTEST model installed in ${seconds(started)} s")

            started = SystemClock.elapsedRealtime()
            core.loadModel(id)
            log("SELFTEST model loaded in ${seconds(started)} s")

            val wav = File(core.modelPath(id), "test_wavs/es.wav")
            val fromFile = core.transcribeWav(wav.absolutePath)
            log("SELFTEST wav: \"${fromFile.text}\" (${fromFile.audioSeconds} s in ${fromFile.processingSeconds} s)")

            val (pcm, rate) = readPcm16(wav)
            val fromPcm = core.transcribePcm16(pcm, rate.toUInt())
            log("SELFTEST pcm: \"${fromPcm.text}\" (${fromPcm.audioSeconds} s in ${fromPcm.processingSeconds} s)")

            val ok = fromFile.text.contains("país", ignoreCase = true) && fromPcm.text == fromFile.text
            log(if (ok) "SELFTEST PASS" else "SELFTEST FAIL: unexpected transcript")
        } catch (e: Throwable) {
            Log.e(TAG, "self-test crashed", e)
            log("SELFTEST FAIL: $e")
        }
        runOnUiThread {
            field.requestFocus()
            getSystemService(InputMethodManager::class.java).showSoftInput(field, InputMethodManager.SHOW_IMPLICIT)
        }
    }

    private fun seconds(since: Long) = "%.1f".format((SystemClock.elapsedRealtime() - since) / 1000.0)

    /** Reads a mono 16-bit PCM WAV file: returns its samples as bytes and its rate. */
    private fun readPcm16(file: File): Pair<ByteArray, Int> {
        val bytes = file.readBytes()
        val buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
        require(String(bytes, 0, 4) == "RIFF" && String(bytes, 8, 4) == "WAVE") { "not a WAV file" }
        var pos = 12
        var rate = 0
        while (pos + 8 <= bytes.size) {
            val id = String(bytes, pos, 4)
            val size = buf.getInt(pos + 4)
            val body = pos + 8
            when (id) {
                "fmt " -> {
                    val channels = buf.getShort(body + 2).toInt()
                    rate = buf.getInt(body + 4)
                    val bits = buf.getShort(body + 14).toInt()
                    require(channels == 1 && bits == 16) { "need mono 16-bit, got $channels ch $bits bit" }
                }
                "data" -> return bytes.copyOfRange(body, minOf(body + size, bytes.size)) to rate
            }
            pos = body + size + (size and 1)
        }
        error("no data chunk")
    }
}
