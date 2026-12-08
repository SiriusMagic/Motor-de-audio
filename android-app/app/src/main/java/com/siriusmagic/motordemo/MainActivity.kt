package com.siriusmagic.motordemo

import android.content.Intent
import android.media.MediaPlayer
import android.net.Uri
import android.os.Bundle
import android.widget.*
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.documentfile.provider.DocumentFile

class MainActivity : AppCompatActivity() {

    private data class Track(val name: String, val uri: Uri)

    private lateinit var playlistView: ListView
    private lateinit var statusText: TextView
    private lateinit var nowPlayingText: TextView
    private lateinit var currentFolderText: TextView
    private lateinit var timeText: TextView
    private lateinit var progressBar: ProgressBar
    private lateinit var playBtn: Button

    private var mediaPlayer: MediaPlayer? = null
    private val playlist = mutableListOf<Track>()
    private var currentTrack = 0

    private val audioExtensions = setOf("mp3", "wav", "flac", "ogg", "m4a", "aac", "opus")

    private val pickFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri == null) {
            statusText.text = "No folder chosen."
            return@registerForActivityResult
        }
        contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        getPreferences(MODE_PRIVATE).edit().putString(PREF_FOLDER, uri.toString()).apply()
        loadFolder(uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        playlistView = findViewById(R.id.playlistView)
        statusText = findViewById(R.id.statusText)
        nowPlayingText = findViewById(R.id.nowPlayingText)
        currentFolderText = findViewById(R.id.currentFolderText)
        timeText = findViewById(R.id.timeText)
        progressBar = findViewById(R.id.progressBar)
        playBtn = findViewById(R.id.playBtn)

        findViewById<Button>(R.id.selectFolderBtn).setOnClickListener { pickFolder.launch(null) }
        playBtn.setOnClickListener { togglePlay() }
        findViewById<Button>(R.id.skipBtn).apply { text = "Siguiente" }.setOnClickListener { next() }
        findViewById<Button>(R.id.stopBtn).apply { text = "Stop" }.setOnClickListener { stop() }
        playlistView.setOnItemClickListener { _, _, position, _ -> play(position) }

        val saved = getPreferences(MODE_PRIVATE).getString(PREF_FOLDER, null)
        val savedUri = saved?.let { Uri.parse(it) }
        val stillAllowed = savedUri != null &&
            contentResolver.persistedUriPermissions.any { it.uri == savedUri && it.isReadPermission }
        if (stillAllowed) {
            loadFolder(savedUri!!)
        } else {
            statusText.text = "Toca \"Select Music Folder\" y elige tu carpeta de música."
        }
    }

    private fun loadFolder(treeUri: Uri) {
        statusText.text = "Leyendo carpeta..."
        Thread {
            val root = DocumentFile.fromTreeUri(this, treeUri)
            val found = mutableListOf<Track>()
            if (root != null) collectAudio(root, found, depth = 0)
            found.sortBy { it.name.lowercase() }
            runOnUiThread {
                stop()
                playlist.clear()
                playlist.addAll(found)
                currentTrack = 0
                currentFolderText.text = "Carpeta: ${root?.name ?: "?"} (${playlist.size} canciones)"
                playlistView.adapter = ArrayAdapter(
                    this, android.R.layout.simple_list_item_1, playlist.map { it.name }
                )
                statusText.text = if (playlist.isEmpty())
                    "No se encontraron audios (mp3, wav, flac, ogg, m4a)."
                else
                    "Listo. Toca una canción o Play."
            }
        }.start()
    }

    private fun collectAudio(dir: DocumentFile, out: MutableList<Track>, depth: Int) {
        for (f in dir.listFiles()) {
            val name = f.name ?: continue
            if (f.isDirectory && depth < 3) {
                collectAudio(f, out, depth + 1)
            } else if (f.isFile && name.substringAfterLast('.', "").lowercase() in audioExtensions) {
                out.add(Track(name.substringBeforeLast('.'), f.uri))
            }
        }
    }

    private fun togglePlay() {
        val mp = mediaPlayer
        when {
            mp == null -> play(currentTrack)
            mp.isPlaying -> { mp.pause(); playBtn.text = "Play" }
            else -> { mp.start(); playBtn.text = "Pausa"; updateProgress() }
        }
    }

    private fun play(index: Int) {
        if (playlist.isEmpty()) {
            statusText.text = "Primero elige una carpeta."
            return
        }
        releasePlayer()
        currentTrack = index
        val track = playlist[index]
        try {
            mediaPlayer = MediaPlayer().apply {
                setDataSource(this@MainActivity, track.uri)
                setOnCompletionListener { next() }
                prepare()
                start()
            }
            playBtn.text = "Pausa"
            nowPlayingText.text = "${index + 1}/${playlist.size}  ${track.name}"
            statusText.text = "Reproduciendo"
            playlistView.setItemChecked(index, true)
            updateProgress()
        } catch (e: Exception) {
            statusText.text = "No se pudo reproducir ${track.name}: ${e.message}"
        }
    }

    private fun next() {
        if (playlist.isEmpty()) return
        play((currentTrack + 1) % playlist.size)
    }

    private fun stop() {
        releasePlayer()
        playBtn.text = "Play"
        nowPlayingText.text = "Detenido"
        progressBar.progress = 0
        timeText.text = "00:00 / 00:00"
    }

    private fun releasePlayer() {
        mediaPlayer?.release()
        mediaPlayer = null
    }

    private fun updateProgress() {
        val mp = mediaPlayer ?: return
        if (!mp.isPlaying) return
        progressBar.max = mp.duration
        progressBar.progress = mp.currentPosition
        timeText.text = "${formatTime(mp.currentPosition)} / ${formatTime(mp.duration)}"
        progressBar.postDelayed({ updateProgress() }, 500)
    }

    private fun formatTime(ms: Int): String {
        val s = ms / 1000
        return String.format("%02d:%02d", s / 60, s % 60)
    }

    override fun onDestroy() {
        super.onDestroy()
        releasePlayer()
    }

    companion object {
        private const val PREF_FOLDER = "music_folder_uri"
    }
}
