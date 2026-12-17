// SPDX-License-Identifier: GPL-3.0-or-later
package io.github.santiagodelamora.locuazflow

import android.Manifest
import android.annotation.SuppressLint
import android.content.Intent
import android.content.pm.PackageManager
import android.inputmethodservice.InputMethodService
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.ImageView
import android.widget.TextView

/**
 * The LocuazFlow keyboard: one big microphone button plus the few keys
 * needed around dictation (comma, space, period, delete, enter, switch).
 *
 * Tap the microphone to start, tap again to stop; the audio is transcribed
 * on the phone by the Rust core and typed into the focused field.
 */
class DictationKeyboard : InputMethodService() {
    private enum class State { LOADING, NO_MODEL, NO_PERMISSION, READY, RECORDING, TRANSCRIBING }

    private val main = Handler(Looper.getMainLooper())
    private var state = State.LOADING
    private var recorder: Recorder? = null
    private var recordingSince = 0L

    private lateinit var status: TextView
    private lateinit var mic: ImageView
    private lateinit var cancel: TextView

    override fun onCreateInputView(): View {
        val view = layoutInflater.inflate(R.layout.keyboard, null)
        status = view.findViewById(R.id.status)
        mic = view.findViewById(R.id.mic)
        cancel = view.findViewById(R.id.cancel)

        mic.setOnClickListener { onMicTapped(it) }
        cancel.setOnClickListener { cancelRecording() }

        view.findViewById<View>(R.id.key_comma).setOnClickListener { type(",") }
        view.findViewById<View>(R.id.key_period).setOnClickListener { type(".") }
        view.findViewById<View>(R.id.key_space).setOnClickListener { type(" ") }
        view.findViewById<View>(R.id.key_enter).setOnClickListener { enter() }
        setUpBackspace(view.findViewById(R.id.key_backspace))

        val switch = view.findViewById<View>(R.id.key_switch)
        switch.setOnClickListener { switchKeyboard() }
        switch.setOnLongClickListener {
            showPicker()
            true
        }
        show(state)
        return view
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        refresh()
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        // Never keep listening once the keyboard is gone.
        if (state == State.RECORDING) cancelRecording()
        super.onFinishInputView(finishingInput)
    }

    override fun onDestroy() {
        recorder?.stop()
        recorder = null
        main.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    // ---- State ----------------------------------------------------------

    /** Works out what the keyboard can do now and loads the model if needed. */
    private fun refresh() {
        if (state == State.RECORDING || state == State.TRANSCRIBING) return
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            show(State.NO_PERMISSION)
            return
        }
        val core = Core.get(this)
        val id = Core.modelId(this)
        if (!core.isInstalled(id)) {
            show(State.NO_MODEL)
            return
        }
        if (core.loadedModel() == id) {
            show(State.READY)
            return
        }
        show(State.LOADING)
        Core.work.execute {
            val started = SystemClock.elapsedRealtime()
            try {
                core.loadModel(id)
                Log.i(TAG, "model loaded in ${SystemClock.elapsedRealtime() - started} ms")
                main.post { if (state == State.LOADING) show(State.READY) }
            } catch (e: Exception) {
                Log.e(TAG, "cannot load model", e)
                main.post { show(State.READY, getString(R.string.kb_error)) }
            }
        }
    }

    private fun show(newState: State, message: String? = null) {
        if (newState != state || message != null) Log.i(TAG, "keyboard: $newState ${message.orEmpty()}")
        state = newState
        if (!::status.isInitialized) return
        status.text = message ?: when (newState) {
            State.LOADING -> getString(R.string.kb_loading)
            State.NO_MODEL -> getString(R.string.kb_no_model)
            State.NO_PERMISSION -> getString(R.string.kb_no_permission)
            State.READY -> getString(R.string.kb_tap_to_talk)
            State.RECORDING -> getString(R.string.kb_listening, elapsed())
            State.TRANSCRIBING -> getString(R.string.kb_transcribing)
        }
        mic.setBackgroundResource(
            when (newState) {
                State.RECORDING -> R.drawable.mic_recording
                State.READY -> R.drawable.mic_idle
                else -> R.drawable.mic_disabled
            },
        )
        mic.setImageResource(if (newState == State.RECORDING) R.drawable.ic_stop else R.drawable.ic_mic)
        mic.alpha = if (newState == State.LOADING || newState == State.TRANSCRIBING) 0.5f else 1f
        if (newState != State.RECORDING) {
            mic.scaleX = 1f
            mic.scaleY = 1f
        }
        cancel.visibility = if (newState == State.RECORDING) View.VISIBLE else View.GONE
    }

    // ---- Dictation ------------------------------------------------------

    private fun onMicTapped(view: View) {
        view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
        when (state) {
            State.READY -> startRecording()
            State.RECORDING -> stopAndTranscribe()
            State.NO_MODEL, State.NO_PERMISSION -> openApp()
            State.LOADING, State.TRANSCRIBING -> Unit
        }
    }

    private fun startRecording() {
        val r = Recorder { level ->
            main.post {
                if (state == State.RECORDING) {
                    val scale = 1f + level * 0.25f
                    mic.animate().scaleX(scale).scaleY(scale).setDuration(90).start()
                }
            }
        }
        if (!r.start()) {
            show(State.READY, getString(R.string.kb_mic_busy))
            return
        }
        recorder = r
        recordingSince = SystemClock.elapsedRealtime()
        show(State.RECORDING)
        main.postDelayed(tick, 1_000)
    }

    private val tick = object : Runnable {
        override fun run() {
            if (state != State.RECORDING) return
            status.text = getString(R.string.kb_listening, elapsed())
            main.postDelayed(this, 1_000)
        }
    }

    private fun elapsed(): String {
        val seconds = (SystemClock.elapsedRealtime() - recordingSince) / 1_000
        return "%d:%02d".format(seconds / 60, seconds % 60)
    }

    private fun cancelRecording() {
        main.removeCallbacks(tick)
        recorder?.stop()
        recorder = null
        show(State.READY)
    }

    private fun stopAndTranscribe() {
        main.removeCallbacks(tick)
        val r = recorder ?: return
        recorder = null
        val pcm = r.stop()
        if (r.wasSilenced) {
            Log.w(TAG, "microphone delivered only silence (${pcm.size} bytes)")
            show(State.READY, getString(R.string.kb_silent_mic))
            return
        }
        show(State.TRANSCRIBING)
        val core = Core.get(this)
        val id = Core.modelId(this)
        Core.work.execute {
            try {
                // Normally already loaded; this covers a failed first load.
                if (core.loadedModel() != id) core.loadModel(id)
                val t = core.transcribePcm16(pcm, Recorder.SAMPLE_RATE.toUInt())
                Log.i(TAG, "transcribed %.1f s of audio in %.2f s".format(t.audioSeconds, t.processingSeconds))
                main.post {
                    if (t.text.isEmpty()) {
                        show(State.READY, getString(R.string.kb_nothing_heard))
                    } else {
                        insert(t.text)
                        show(State.READY)
                    }
                }
            } catch (e: Exception) {
                Log.e(TAG, "transcription failed", e)
                main.post { show(State.READY, getString(R.string.kb_error)) }
            }
        }
    }

    /** Types [text], adding a space if it would otherwise stick to a word. */
    private fun insert(text: String) {
        val ic = currentInputConnection ?: return
        val before = ic.getTextBeforeCursor(1, 0)
        val needsSpace = !before.isNullOrEmpty() &&
            !before.last().isWhitespace() &&
            text.first() !in ",.;:!?)]}"
        ic.commitText(if (needsSpace) " $text" else text, 1)
    }

    private fun openApp() {
        startActivity(
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }

    // ---- Keys -----------------------------------------------------------

    private fun type(text: String) {
        currentInputConnection?.commitText(text, 1)
    }

    private fun enter() {
        val ic = currentInputConnection ?: return
        val options = currentInputEditorInfo?.imeOptions ?: 0
        val action = options and EditorInfo.IME_MASK_ACTION
        val noAction = options and EditorInfo.IME_FLAG_NO_ENTER_ACTION != 0
        if (!noAction && action != EditorInfo.IME_ACTION_NONE && action != EditorInfo.IME_ACTION_UNSPECIFIED) {
            ic.performEditorAction(action)
        } else {
            sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER)
        }
    }

    /** Delete key that repeats while held. */
    @SuppressLint("ClickableViewAccessibility")
    private fun setUpBackspace(key: View) {
        val repeat = object : Runnable {
            override fun run() {
                sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
                main.postDelayed(this, 60)
            }
        }
        key.setOnTouchListener { v, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    v.isPressed = true
                    v.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                    sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
                    main.postDelayed(repeat, 400)
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    v.isPressed = false
                    main.removeCallbacks(repeat)
                }
            }
            true
        }
    }

    private fun switchKeyboard() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P && switchToPreviousInputMethod()) return
        showPicker()
    }

    private fun showPicker() {
        getSystemService(InputMethodManager::class.java).showInputMethodPicker()
    }
}
