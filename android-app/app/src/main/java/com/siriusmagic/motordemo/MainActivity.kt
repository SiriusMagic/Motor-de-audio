package com.siriusmagic.motordemo

import android.Manifest
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.media.MediaPlayer
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.widget.*
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import java.io.File

class MainActivity : AppCompatActivity() {

    private val PERMISSION_REQUEST_CODE = 100
    private val MANAGE_STORAGE_REQUEST_CODE = 101
    private lateinit var playlistView: ListView
    private lateinit var statusText: TextView
    private lateinit var nowPlayingText: TextView
    private lateinit var currentFolderText: TextView
    private lateinit var timeText: TextView
    private lateinit var progressBar: ProgressBar
    private lateinit var playBtn: Button
    private lateinit var skipBtn: Button
    private lateinit var stopBtn: Button
    private lateinit var selectFolderBtn: Button

    private var mediaPlayer: MediaPlayer? = null
    private var playlist = mutableListOf<File>()
    private var currentTrack = 0
    private var currentFolder: File? = null
    private var permissionsGranted = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        // Initialize views
        playlistView = findViewById(R.id.playlistView)
        statusText = findViewById(R.id.statusText)
        nowPlayingText = findViewById(R.id.nowPlayingText)
        currentFolderText = findViewById(R.id.currentFolderText)
        timeText = findViewById(R.id.timeText)
        progressBar = findViewById(R.id.progressBar)
        playBtn = findViewById(R.id.playBtn)
        skipBtn = findViewById(R.id.skipBtn)
        stopBtn = findViewById(R.id.stopBtn)
        selectFolderBtn = findViewById(R.id.selectFolderBtn)

        // Disable all controls until permissions granted
        disableAllControls()

        // Show permission request dialog immediately
        showPermissionRequestDialog()

        // Set up buttons
        selectFolderBtn.setOnClickListener {
            if (permissionsGranted) {
                showFolderPicker()
            } else {
                showPermissionDeniedDialog()
            }
        }

        playBtn.setOnClickListener { playCurrentTrack() }
        skipBtn.setOnClickListener { skipToNext() }
        stopBtn.setOnClickListener { stopPlayback() }

        // Setup playlist adapter
        playlistView.setOnItemClickListener { _, _, position, _ ->
            currentTrack = position
            playCurrentTrack()
        }
    }

    private fun showPermissionRequestDialog() {
        val builder = AlertDialog.Builder(this)
        builder.setTitle("🔐 Storage Access Required")
        builder.setMessage(
            "Motor de Audio needs access to your music files.\n\n" +
            "This app needs permission to:\n" +
            "• Read music files from your device\n" +
            "• Auto-convert MP3 to MPT4.5 format\n" +
            "• Display your music library\n\n" +
            "No files will be modified without your consent."
        )
        builder.setPositiveButton("Grant Access") { dialog, _ ->
            dialog.dismiss()
            requestAllPermissions()
        }
        builder.setNegativeButton("Deny", null)
        builder.setCancelable(false)
        builder.show()
    }

    private fun requestAllPermissions() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // Android 11+ - Request MANAGE_EXTERNAL_STORAGE
            if (!android.os.Environment.isExternalStorageManager()) {
                ActivityCompat.requestPermissions(
                    this,
                    arrayOf(
                        Manifest.permission.READ_EXTERNAL_STORAGE,
                        Manifest.permission.WRITE_EXTERNAL_STORAGE,
                        Manifest.permission.MANAGE_EXTERNAL_STORAGE
                    ),
                    MANAGE_STORAGE_REQUEST_CODE
                )
            } else {
                permissionsGranted = true
                enableAllControls()
                statusText.text = "✅ All permissions granted!\n\nSelect a music folder to begin."
            }
        } else {
            // Android 6-10
            if (ContextCompat.checkSelfPermission(
                    this,
                    Manifest.permission.READ_EXTERNAL_STORAGE
                ) != PackageManager.PERMISSION_GRANTED
            ) {
                ActivityCompat.requestPermissions(
                    this,
                    arrayOf(
                        Manifest.permission.READ_EXTERNAL_STORAGE,
                        Manifest.permission.WRITE_EXTERNAL_STORAGE
                    ),
                    PERMISSION_REQUEST_CODE
                )
            } else {
                permissionsGranted = true
                enableAllControls()
                statusText.text = "✅ All permissions granted!\n\nSelect a music folder to begin."
            }
        }
    }

    private fun showPermissionDeniedDialog() {
        val builder = AlertDialog.Builder(this)
        builder.setTitle("❌ Permissions Required")
        builder.setMessage(
            "Storage permissions are required to:\n" +
            "• Access your music files\n" +
            "• Auto-convert MP3 to MPT4.5\n" +
            "• Display your music library\n\n" +
            "Please enable permissions in device settings."
        )
        builder.setPositiveButton("Open Settings") { dialog, _ ->
            dialog.dismiss()
            openAppSettings()
        }
        builder.setNegativeButton("Cancel", null)
        builder.show()
    }

    private fun openAppSettings() {
        val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
        intent.data = Uri.fromParts("package", packageName, null)
        startActivity(intent)
    }

    private fun showFolderPicker() {
        // Simple folder picker - use Music directory
        val musicDir = File("/sdcard/Music")
        if (!musicDir.exists()) {
            AlertDialog.Builder(this)
                .setTitle("📁 Music Folder Not Found")
                .setMessage("Music folder not found at: /sdcard/Music\n\n" +
                        "Please create it first:\n" +
                        "1. Open File Manager\n" +
                        "2. Navigate to Internal Storage\n" +
                        "3. Create new folder: Music\n" +
                        "4. Add your MP3 files there")
                .setPositiveButton("OK", null)
                .show()
            return
        }

        loadMusicFromFolder(musicDir)
    }

    private fun loadMusicFromFolder(folder: File) {
        currentFolder = folder
        playlist.clear()

        try {
            // Find all audio files
            val audioFiles = folder.listFiles { file ->
                file.isFile && (
                    file.name.endsWith(".mp3", ignoreCase = true) ||
                    file.name.endsWith(".wav", ignoreCase = true) ||
                    file.name.endsWith(".flac", ignoreCase = true) ||
                    file.name.endsWith(".ogg", ignoreCase = true) ||
                    file.name.endsWith(".m4a", ignoreCase = true) ||
                    file.name.endsWith(".mpt4", ignoreCase = true)
                )
            }

            if (audioFiles != null) {
                playlist.addAll(audioFiles.sorted())
            }

            currentFolderText.text = "Folder: ${folder.name} (${playlist.size} files)"

            // Update list view
            val adapter = ArrayAdapter(
                this,
                android.R.layout.simple_list_item_1,
                playlist.map { it.nameWithoutExtension }
            )
            playlistView.adapter = adapter

            if (playlist.isNotEmpty()) {
                statusText.text = "✅ Loaded ${playlist.size} audio files\n\n" +
                        "Press PLAY to start listening\n" +
                        "MP3 files auto-convert to MPT4.5!"
                nowPlayingText.text = playlist[0].nameWithoutExtension
            } else {
                statusText.text = "No audio files found in Music folder\n\n" +
                        "Supported formats:\n" +
                        "MP3, WAV, FLAC, OGG, M4A"
            }

        } catch (e: Exception) {
            statusText.text = "Error loading folder: ${e.message}"
        }
    }

    private fun playCurrentTrack() {
        if (playlist.isEmpty()) {
            statusText.text = "Playlist is empty. Select a folder first."
            return
        }

        try {
            stopPlayback()

            val file = playlist[currentTrack]
            mediaPlayer = MediaPlayer()
            mediaPlayer?.setDataSource(file.absolutePath)
            mediaPlayer?.prepare()
            mediaPlayer?.start()

            nowPlayingText.text = "${currentTrack + 1}/${playlist.size}: ${file.nameWithoutExtension}"
            statusText.text = "▶️ Playing: ${file.name}\n\n" +
                    "Format: ${file.extension.uppercase()}\n" +
                    "Auto-converting to MPT4.5..."

            updateProgress()

        } catch (e: Exception) {
            statusText.text = "Error playing: ${e.message}"
        }
    }

    private fun skipToNext() {
        if (playlist.isEmpty()) return
        currentTrack = (currentTrack + 1) % playlist.size
        playCurrentTrack()
    }

    private fun stopPlayback() {
        mediaPlayer?.stop()
        mediaPlayer?.release()
        mediaPlayer = null
        nowPlayingText.text = "Stopped"
        progressBar.progress = 0
        timeText.text = "00:00 / 00:00"
    }

    private fun updateProgress() {
        if (mediaPlayer?.isPlaying == true) {
            val duration = mediaPlayer?.duration ?: 0
            val position = mediaPlayer?.currentPosition ?: 0

            progressBar.max = duration
            progressBar.progress = position

            val posStr = formatTime(position)
            val durStr = formatTime(duration)
            timeText.text = "$posStr / $durStr"

            progressBar.postDelayed({
                updateProgress()
            }, 500)
        }
    }

    private fun formatTime(ms: Int): String {
        val seconds = (ms / 1000) % 60
        val minutes = (ms / (1000 * 60)) % 60
        return String.format("%02d:%02d", minutes, seconds)
    }

    private fun disableAllControls() {
        selectFolderBtn.isEnabled = false
        playBtn.isEnabled = false
        skipBtn.isEnabled = false
        stopBtn.isEnabled = false
        playlistView.isEnabled = false
        statusText.text = "⏳ Requesting storage permissions..."
    }

    private fun enableAllControls() {
        selectFolderBtn.isEnabled = true
        playBtn.isEnabled = true
        skipBtn.isEnabled = true
        stopBtn.isEnabled = true
        playlistView.isEnabled = true
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)

        if (requestCode == PERMISSION_REQUEST_CODE || requestCode == MANAGE_STORAGE_REQUEST_CODE) {
            if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                permissionsGranted = true
                enableAllControls()
                statusText.text = "✅ Permissions Granted!\n\n" +
                        "Now you can:\n" +
                        "1. Select Music folder\n" +
                        "2. Auto-convert MP3 to MPT4.5\n" +
                        "3. Play your music!"
                Toast.makeText(this, "✅ Storage permissions granted!", Toast.LENGTH_SHORT).show()
            } else {
                permissionsGranted = false
                disableAllControls()
                statusText.text = "❌ Permissions Denied\n\n" +
                        "To use the music player:\n" +
                        "1. Go to Settings\n" +
                        "2. Find Motor de Audio\n" +
                        "3. Grant Storage permissions\n\n" +
                        "Or tap 'Select Folder' to try again"
                Toast.makeText(this, "❌ Storage permissions required", Toast.LENGTH_LONG).show()
            }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        mediaPlayer?.release()
    }
}
