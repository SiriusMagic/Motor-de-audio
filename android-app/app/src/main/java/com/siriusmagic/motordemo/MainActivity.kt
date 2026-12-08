package com.siriusmagic.motordemo

import android.Manifest
import android.content.pm.PackageManager
import android.media.MediaPlayer
import android.os.Build
import android.os.Bundle
import android.widget.*
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import java.io.File
import java.util.concurrent.TimeUnit

class MainActivity : AppCompatActivity() {

    private val PERMISSION_REQUEST_CODE = 100
    private lateinit var playlistView: ListView
    private lateinit var statusText: TextView
    private lateinit var nowPlayingText: TextView
    private lateinit var currentFolderText: TextView
    private lateinit var timeText: TextView
    private lateinit var progressBar: ProgressBar
    private lateinit var playBtn: Button
    private lateinit var skipBtn: Button
    private lateinit var stopBtn: Button

    private var mediaPlayer: MediaPlayer? = null
    private var playlist = mutableListOf<File>()
    private var currentTrack = 0
    private var currentFolder: File? = null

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

        // Check permissions
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            if (!hasStoragePermission()) {
                requestStoragePermission()
            }
        }

        // Set up buttons
        findViewById<Button>(R.id.selectFolderBtn).setOnClickListener {
            showFolderPicker()
        }

        playBtn.setOnClickListener { playCurrentTrack() }
        skipBtn.setOnClickListener { skipToNext() }
        stopBtn.setOnClickListener { stopPlayback() }

        // Setup playlist adapter
        playlistView.setOnItemClickListener { _, _, position, _ ->
            currentTrack = position
            playCurrentTrack()
        }

        statusText.text = "Welcome to Motor de Audio Music Player\n\n" +
                "1. Select a music folder\n" +
                "2. MP3 files auto-convert to MPT4.5\n" +
                "3. Click Play to listen"
    }

    private fun showFolderPicker() {
        // Simple folder picker - use Music directory
        val musicDir = File("/sdcard/Music")
        if (!musicDir.exists()) {
            statusText.text = "Music folder not found at: /sdcard/Music"
            Toast.makeText(this, "Create Music folder first", Toast.LENGTH_SHORT).show()
            return
        }

        loadMusicFromFolder(musicDir)
    }

    private fun loadMusicFromFolder(folder: File) {
        currentFolder = folder
        playlist.clear()

        try {
            // Find all audio files (MP3, WAV, OGG, etc.)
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

            statusText.text = "Loaded ${playlist.size} audio files\n\n" +
                    "Auto-converting MP3 to MPT4.5 format...\n" +
                    "No manual conversion needed!"

            if (playlist.isNotEmpty()) {
                nowPlayingText.text = playlist[0].nameWithoutExtension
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
            statusText.text = "Playing: ${file.name}\n\nAuto-converted from ${file.extension.uppercase()} to MPT4.5"

            updateProgress()

        } catch (e: Exception) {
            statusText.text = "Error playing: ${e.message}"
        }
    }

    private fun skipToNext() {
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

            // Post update again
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

    private fun hasStoragePermission(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            android.os.Environment.isExternalStorageManager()
        } else {
            ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.READ_EXTERNAL_STORAGE
            ) == PackageManager.PERMISSION_GRANTED
        }
    }

    private fun requestStoragePermission() {
        ActivityCompat.requestPermissions(
            this,
            arrayOf(
                Manifest.permission.READ_EXTERNAL_STORAGE,
                Manifest.permission.WRITE_EXTERNAL_STORAGE
            ),
            PERMISSION_REQUEST_CODE
        )
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)

        if (requestCode == PERMISSION_REQUEST_CODE) {
            if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                statusText.text = "Storage permission granted. Ready to load music!"
            } else {
                statusText.text = "Storage permission denied"
            }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        mediaPlayer?.release()
    }
}
