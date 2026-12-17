// SPDX-License-Identifier: GPL-3.0-or-later
package io.github.santiagodelamora.locuazflow

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import io.github.santiagodelamora.locuazflow.core.Dictation
import io.github.santiagodelamora.locuazflow.core.DictationException
import io.github.santiagodelamora.locuazflow.core.InstallListener
import io.github.santiagodelamora.locuazflow.core.InstallProgress
import java.io.File
import java.util.concurrent.CopyOnWriteArraySet
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/** Log tag for the whole app. */
const val TAG = "LocuazFlow"

/**
 * The Rust core, shared by the setup screen and the keyboard, which run in
 * the same process. Every call into [Dictation] blocks, so it goes through
 * [work] (loading and transcribing take turns) or the download thread.
 */
object Core {
    /** Runs model loading and transcription, one job at a time. */
    val work: ExecutorService = Executors.newSingleThreadExecutor { Thread(it, "locuazflow-core") }

    private val downloads: ExecutorService =
        Executors.newSingleThreadExecutor { Thread(it, "locuazflow-download") }
    private val main = Handler(Looper.getMainLooper())

    @Volatile
    private var instance: Dictation? = null

    /** The core, created on first use. Models live in the app's private files. */
    fun get(context: Context): Dictation =
        instance ?: synchronized(this) {
            instance ?: create(context.applicationContext).also { instance = it }
        }

    private fun create(context: Context): Dictation {
        // liblocuazflow_ffi.so links against these; load them first so the
        // dynamic linker finds them whatever JNA does.
        System.loadLibrary("onnxruntime")
        System.loadLibrary("sherpa-onnx-c-api")
        val models = File(context.filesDir, "models")
        // Parakeet gains little past 4 threads, and phones have big and
        // little cores: more threads can be slower.
        val threads = Runtime.getRuntime().availableProcessors().coerceIn(1, 4)
        Log.i(TAG, "core: models in $models, $threads threads")
        return Dictation(models.absolutePath, threads.toUShort(), null)
    }

    /** Model the app uses. A model picker comes later. */
    fun modelId(context: Context): String = get(context).defaultModelId()

    // ---- Model download -------------------------------------------------

    /** State of the model download, observed by the setup screen. */
    sealed interface Download {
        /** Nothing running. */
        data object Idle : Download

        /** Downloading or unpacking; [progress] is null until the first bytes. */
        data class Running(val progress: InstallProgress?) : Download

        /** Finished and verified. */
        data object Done : Download

        /** Failed; the message is for the log. */
        data class Failed(val message: String) : Download
    }

    @Volatile
    var download: Download = Download.Idle
        private set

    private val observers = CopyOnWriteArraySet<(Download) -> Unit>()

    /** Calls [observer] on the main thread whenever [download] changes. */
    fun observeDownload(observer: (Download) -> Unit) {
        observers.add(observer)
    }

    fun stopObservingDownload(observer: (Download) -> Unit) {
        observers.remove(observer)
    }

    private fun publish(state: Download) {
        download = state
        main.post { observers.forEach { it(state) } }
    }

    /** Starts downloading [id] unless a download is already running. */
    fun startDownload(context: Context, id: String) {
        if (download is Download.Running) return
        val dictation = get(context)
        publish(Download.Running(null))
        downloads.execute {
            var lastPermille = -1
            var unpacking = false
            val listener = object : InstallListener {
                override fun onProgress(progress: InstallProgress) {
                    // Called for every chunk; only wake the UI when it shows.
                    val permille = ((progress.fraction ?: 0f) * 1000).toInt()
                    if (permille != lastPermille || progress.unpacking != unpacking) {
                        lastPermille = permille
                        unpacking = progress.unpacking
                        publish(Download.Running(progress))
                    }
                }
            }
            try {
                dictation.installModel(id, listener)
                Log.i(TAG, "model $id installed")
                publish(Download.Done)
            } catch (e: DictationException.Cancelled) {
                Log.i(TAG, "model download cancelled")
                publish(Download.Idle)
            } catch (e: Exception) {
                Log.e(TAG, "model download failed", e)
                publish(Download.Failed(e.message ?: e.toString()))
            }
        }
    }

    /** Stops a running download; it ends as [Download.Idle]. */
    fun cancelDownload(context: Context) {
        get(context).cancelInstall()
    }
}
