// SPDX-License-Identifier: GPL-3.0-or-later
package io.github.santiagodelamora.locuazflow

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.util.Log
import android.view.View
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.ProgressBar
import android.widget.TextView
import io.github.santiagodelamora.locuazflow.core.ModelInfo
import io.github.santiagodelamora.locuazflow.core.coreVersion
import io.github.santiagodelamora.locuazflow.core.nativeVersions

/**
 * Setup screen: allow the microphone, download the model, turn on and pick
 * the keyboard, and try it out.
 */
class MainActivity : Activity() {
    private lateinit var micStatus: TextView
    private lateinit var micButton: Button
    private lateinit var modelBody: TextView
    private lateinit var modelStatus: TextView
    private lateinit var modelProgress: ProgressBar
    private lateinit var modelButton: Button
    private lateinit var modelDelete: Button
    private lateinit var keyboardStatus: TextView
    private lateinit var keyboardEnable: Button
    private lateinit var keyboardPick: Button
    private lateinit var about: TextView

    private var model: ModelInfo? = null
    private val onDownload: (Core.Download) -> Unit = { showModel() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        micStatus = findViewById(R.id.mic_status)
        micButton = findViewById(R.id.mic_button)
        modelBody = findViewById(R.id.model_body)
        modelStatus = findViewById(R.id.model_status)
        modelProgress = findViewById(R.id.model_progress)
        modelButton = findViewById(R.id.model_button)
        modelDelete = findViewById(R.id.model_delete)
        keyboardStatus = findViewById(R.id.keyboard_status)
        keyboardEnable = findViewById(R.id.keyboard_enable)
        keyboardPick = findViewById(R.id.keyboard_pick)
        about = findViewById(R.id.about)

        micButton.setOnClickListener { askForMicrophone() }
        modelButton.setOnClickListener { onModelButton() }
        modelDelete.setOnClickListener { confirmDelete() }
        keyboardEnable.setOnClickListener {
            startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
        }
        keyboardPick.setOnClickListener {
            getSystemService(InputMethodManager::class.java).showInputMethodPicker()
        }

        val core = Core.get(this)
        val id = Core.modelId(this)
        model = core.models().firstOrNull { it.id == id }
        model?.let { modelBody.text = getString(R.string.step_model_body, it.name, it.sizeMb.toInt()) }
        showAbout()
    }

    override fun onResume() {
        super.onResume()
        Core.observeDownload(onDownload)
        refresh()
    }

    override fun onPause() {
        Core.stopObservingDownload(onDownload)
        super.onPause()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        // The keyboard picker is a dialog over this screen.
        if (hasFocus) showKeyboard()
    }

    private fun refresh() {
        showMicrophone()
        showModel()
        showKeyboard()
    }

    // ---- 1. Microphone --------------------------------------------------

    private fun hasMicrophone() =
        checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    private var micDenied = false

    private fun showMicrophone() {
        when {
            hasMicrophone() -> {
                status(micStatus, getString(R.string.step_mic_done), ok = true)
                micButton.visibility = View.GONE
            }
            micDenied -> {
                status(micStatus, getString(R.string.step_mic_denied), ok = false)
                micButton.text = getString(R.string.step_mic_settings)
                micButton.visibility = View.VISIBLE
            }
            else -> {
                micStatus.visibility = View.GONE
                micButton.text = getString(R.string.step_mic_button)
                micButton.visibility = View.VISIBLE
            }
        }
    }

    private fun askForMicrophone() {
        if (micDenied) {
            startActivity(
                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)),
            )
        } else {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQUEST_MIC)
        }
    }

    override fun onRequestPermissionsResult(code: Int, permissions: Array<out String>, results: IntArray) {
        super.onRequestPermissionsResult(code, permissions, results)
        if (code != REQUEST_MIC) return
        // Once the user says "don't ask again" the dialog no longer shows,
        // so send them to the app settings instead.
        micDenied = !hasMicrophone() && !shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO)
        showMicrophone()
    }

    // ---- 2. Model -------------------------------------------------------

    private fun showModel() {
        val m = model ?: return
        val download = Core.download
        val installed = Core.get(this).isInstalled(m.id)
        modelProgress.visibility = if (download is Core.Download.Running) View.VISIBLE else View.GONE
        window.apply {
            if (download is Core.Download.Running) {
                addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            } else {
                clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
        }
        when {
            download is Core.Download.Running -> {
                val p = download.progress
                val mb = ((p?.downloadedBytes ?: 0uL) / 1_000_000uL).toInt()
                val total = p?.totalBytes?.let { (it / 1_000_000uL).toInt() }
                val text = when {
                    p?.unpacking == true -> getString(R.string.step_model_unpacking)
                    p?.fraction != null && total != null ->
                        getString(R.string.step_model_progress, (p.fraction!! * 100).toInt(), mb, total)
                    else -> getString(R.string.step_model_progress_unknown, mb)
                }
                status(modelStatus, text, ok = null)
                modelProgress.isIndeterminate = p?.fraction == null || p.unpacking
                modelProgress.progress = ((p?.fraction ?: 0f) * 1000).toInt()
                modelButton.text = getString(R.string.step_model_cancel)
                modelButton.isEnabled = p?.unpacking != true
                modelButton.visibility = View.VISIBLE
                modelDelete.visibility = View.GONE
            }
            installed -> {
                status(modelStatus, getString(R.string.step_model_done), ok = true)
                modelButton.visibility = View.GONE
                modelDelete.visibility = View.VISIBLE
            }
            else -> {
                if (download is Core.Download.Failed) {
                    status(modelStatus, getString(R.string.step_model_failed), ok = false)
                } else {
                    modelStatus.visibility = View.GONE
                }
                modelButton.text = getString(R.string.step_model_button)
                modelButton.isEnabled = true
                modelButton.visibility = View.VISIBLE
                modelDelete.visibility = View.GONE
            }
        }
    }

    private fun onModelButton() {
        val m = model ?: return
        if (Core.download is Core.Download.Running) {
            Core.cancelDownload(this)
        } else {
            Core.startDownload(this, m.id)
        }
        showModel()
    }

    private fun confirmDelete() {
        val m = model ?: return
        AlertDialog.Builder(this)
            .setMessage(R.string.step_model_delete_confirm)
            .setNegativeButton(R.string.cancel, null)
            .setPositiveButton(R.string.delete) { _, _ ->
                val core = Core.get(this)
                Core.work.execute {
                    try {
                        core.removeModel(m.id)
                    } catch (e: Exception) {
                        Log.e(TAG, "cannot delete model", e)
                    }
                    runOnUiThread { showModel() }
                }
            }
            .show()
    }

    // ---- 3. Keyboard ----------------------------------------------------

    private fun showKeyboard() {
        val imm = getSystemService(InputMethodManager::class.java)
        val enabled = imm.enabledInputMethodList.any { it.packageName == packageName }
        val current = Settings.Secure.getString(contentResolver, Settings.Secure.DEFAULT_INPUT_METHOD)
        val selected = current?.startsWith("$packageName/") == true
        when {
            selected -> status(keyboardStatus, getString(R.string.step_keyboard_selected), ok = true)
            enabled -> status(keyboardStatus, getString(R.string.step_keyboard_on), ok = true)
            else -> status(keyboardStatus, getString(R.string.step_keyboard_off), ok = false)
        }
        keyboardEnable.visibility = if (enabled) View.GONE else View.VISIBLE
        keyboardPick.visibility = if (enabled && !selected) View.VISIBLE else View.GONE
    }

    // ---- About ----------------------------------------------------------

    private fun showAbout() {
        val lines = mutableListOf(getString(R.string.about_privacy))
        model?.let { m -> lines += (m.attribution ?: m.name) + " (" + m.license + ")" }
        about.text = lines.joinToString("\n\n")
        Core.work.execute {
            val versions = try {
                "core ${coreVersion()} · ${nativeVersions()}"
            } catch (e: Throwable) {
                Log.e(TAG, "cannot read native versions", e)
                e.toString()
            }
            runOnUiThread {
                lines.add(0, getString(R.string.about_versions, BuildConfig.VERSION_NAME, versions))
                about.text = lines.joinToString("\n\n")
            }
        }
    }

    private fun status(view: TextView, text: String, ok: Boolean?) {
        view.visibility = View.VISIBLE
        view.text = text
        view.setTextColor(
            when (ok) {
                true -> getColor(R.color.ok)
                false -> getColor(R.color.recording)
                null -> Color.GRAY
            },
        )
    }

    private companion object {
        const val REQUEST_MIC = 1
    }
}
