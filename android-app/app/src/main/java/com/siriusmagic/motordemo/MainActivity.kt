package com.siriusmagic.motordemo

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.widget.*
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.documentfile.provider.DocumentFile
import java.io.File
import java.util.concurrent.Executors

class MainActivity : AppCompatActivity() {

    private enum class State { PENDING, CONVERTING, READY, FAILED }

    private class Track(val name: String, val source: Uri, val sourceSize: Long, val mpt: File) {
        @Volatile var state = if (mpt.exists()) State.READY else State.PENDING
    }

    private lateinit var playlistView: ListView
    private lateinit var statusText: TextView
    private lateinit var nowPlayingText: TextView
    private lateinit var currentFolderText: TextView
    private lateinit var timeText: TextView
    private lateinit var progressBar: ProgressBar
    private lateinit var playBtn: Button
    private lateinit var adapter: ArrayAdapter<String>

    private val prefs by lazy { getSharedPreferences("motor", MODE_PRIVATE) }
    private val main = Handler(Looper.getMainLooper())
    private val converterThread = Executors.newSingleThreadExecutor()
    @Volatile private var generation = 0

    private val labels = mutableListOf<String>()
    private var playlist = listOf<Track>()
    private var currentTrack = 0
    private var player: Mpt4Player? = null
    private var quality = MptEngine.BALANCED
    private var folderUri: Uri? = null

    private val audioExtensions = setOf("mp3", "wav", "flac", "ogg", "m4a", "aac", "opus")

    private val pickFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri == null) return@registerForActivityResult
        contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        prefs.edit().putString(PREF_FOLDER, uri.toString()).apply()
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

        adapter = ArrayAdapter(this, android.R.layout.simple_list_item_activated_1, labels)
        playlistView.adapter = adapter
        playlistView.setOnItemClickListener { _, _, position, _ -> play(position) }

        findViewById<Button>(R.id.selectFolderBtn).setOnClickListener { pickFolder.launch(null) }
        playBtn.setOnClickListener { togglePlay() }
        findViewById<Button>(R.id.skipBtn).setOnClickListener { next() }
        findViewById<Button>(R.id.stopBtn).setOnClickListener { stop() }

        quality = prefs.getInt(PREF_QUALITY, MptEngine.BALANCED)
        val spinner = findViewById<Spinner>(R.id.qualitySpinner)
        spinner.adapter = ArrayAdapter(
            this, android.R.layout.simple_spinner_dropdown_item,
            listOf("Cine (sin pérdida)", "Balanceado", "Ahorro (mono)")
        )
        spinner.setSelection(quality)
        spinner.onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
            override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) {
                if (pos == quality) return
                quality = pos
                prefs.edit().putInt(PREF_QUALITY, pos).apply()
                folderUri?.let { loadFolder(it) }
            }
            override fun onNothingSelected(p: AdapterView<*>?) {}
        }

        val saved = prefs.getString(PREF_FOLDER, null)?.let { Uri.parse(it) }
        if (saved != null && contentResolver.persistedUriPermissions.any { it.uri == saved && it.isReadPermission }) {
            loadFolder(saved)
        } else {
            statusText.text = "Elige tu carpeta de música. Cada canción se convierte a MPT4.5 al importarla."
        }
    }

    private fun libraryDir(): File = File(filesDir, "library/q$quality").apply { mkdirs() }

    private fun loadFolder(treeUri: Uri) {
        folderUri = treeUri
        stop()
        val gen = ++generation
        statusText.text = "Leyendo carpeta..."
        val lib = libraryDir()
        converterThread.execute {
            val root = DocumentFile.fromTreeUri(this, treeUri)
            val found = mutableListOf<Track>()
            if (root != null) collectAudio(root, found, lib, depth = 0)
            found.sortBy { it.name.lowercase() }
            main.post {
                if (gen != generation) return@post
                playlist = found
                currentTrack = 0
                currentFolderText.text = "Carpeta: ${root?.name ?: "?"} · ${found.size} canciones"
                refreshList()
                if (found.isEmpty()) statusText.text = "No hay audios (mp3, wav, flac, ogg, m4a) en esa carpeta."
            }
            convertAll(found, gen)
        }
    }

    private fun collectAudio(dir: DocumentFile, out: MutableList<Track>, lib: File, depth: Int) {
        for (f in dir.listFiles()) {
            val name = f.name ?: continue
            if (f.isDirectory && depth < 3) {
                collectAudio(f, out, lib, depth + 1)
            } else if (f.isFile && name.substringAfterLast('.', "").lowercase() in audioExtensions) {
                val size = f.length()
                val key = Integer.toHexString(f.uri.toString().hashCode())
                out.add(Track(name.substringBeforeLast('.'), f.uri, size, File(lib, "${key}_$size.mpt4")))
            }
        }
    }

    /** Runs on the converter thread: converts every track that has no .mpt4 yet for the current quality. */
    private fun convertAll(tracks: List<Track>, gen: Int) {
        val todo = tracks.filter { it.state != State.READY }
        todo.forEachIndexed { i, t ->
            if (gen != generation) return
            t.state = State.CONVERTING
            main.post {
                if (gen == generation) {
                    statusText.text = "Convirtiendo a MPT4.5 (${i + 1}/${todo.size}): ${t.name}"
                    refreshList()
                }
            }
            t.state = try {
                Mpt4Converter.convert(this, t.source, t.mpt, quality)
                State.READY
            } catch (e: Exception) {
                State.FAILED
            }
        }
        main.post { if (gen == generation) { refreshList(); showSummary() } }
    }

    private fun showSummary() {
        val ready = playlist.filter { it.state == State.READY }
        val failed = playlist.count { it.state == State.FAILED }
        val original = ready.sumOf { it.sourceSize }
        val converted = ready.sumOf { it.mpt.length() }
        statusText.text = buildString {
            append("${ready.size} canciones en MPT4.5 · ${mb(original)} → ${mb(converted)}")
            if (failed > 0) append(" · $failed no se pudieron convertir")
        }
    }

    private fun mb(bytes: Long) = String.format("%.1f MB", bytes / 1_048_576.0)

    private fun refreshList() {
        labels.clear()
        playlist.forEach { t ->
            labels.add(
                when (t.state) {
                    State.READY -> t.name
                    State.CONVERTING -> "${t.name}  · convirtiendo…"
                    State.PENDING -> "${t.name}  · en cola"
                    State.FAILED -> "${t.name}  · error"
                }
            )
        }
        adapter.notifyDataSetChanged()
    }

    private fun togglePlay() {
        val p = player
        when {
            p == null -> play(currentTrack)
            p.paused -> { p.paused = false; playBtn.text = "Pausa"; tick() }
            else -> { p.paused = true; playBtn.text = "Play" }
        }
    }

    private fun play(index: Int) {
        if (playlist.isEmpty()) {
            statusText.text = "Primero elige una carpeta."
            return
        }
        val track = playlist[index]
        if (track.state != State.READY) {
            Toast.makeText(this, "Esa canción aún se está convirtiendo", Toast.LENGTH_SHORT).show()
            return
        }
        releasePlayer()
        currentTrack = index
        try {
            player = Mpt4Player(
                track.mpt,
                onComplete = { main.post { next() } },
                onError = { msg -> main.post { statusText.text = "Error al reproducir: $msg" } },
            ).also { it.start() }
            playBtn.text = "Pausa"
            nowPlayingText.text = "${index + 1}/${playlist.size}  ${track.name}"
            playlistView.setItemChecked(index, true)
            tick()
        } catch (e: Exception) {
            statusText.text = "Error al abrir ${track.name}: ${e.message}"
        }
    }

    private fun next() {
        if (playlist.none { it.state == State.READY }) return
        var i = currentTrack
        do {
            i = (i + 1) % playlist.size
        } while (playlist[i].state != State.READY)
        play(i)
    }

    private fun stop() {
        releasePlayer()
        playBtn.text = "Play"
        nowPlayingText.text = "—"
        progressBar.progress = 0
        timeText.text = "00:00 / 00:00"
    }

    private fun releasePlayer() {
        player?.stop()
        player = null
        main.removeCallbacks(ticker)
    }

    private val ticker = Runnable { tick() }

    private fun tick() {
        main.removeCallbacks(ticker)
        val p = player ?: return
        val total = p.totalFrames.coerceAtLeast(1)
        progressBar.max = 1000
        progressBar.progress = (p.framesPlayed * 1000 / total).toInt()
        timeText.text = "${time(p.framesPlayed, p.sampleRate)} / ${time(p.totalFrames, p.sampleRate)}"
        if (!p.paused) main.postDelayed(ticker, 500)
    }

    private fun time(frames: Long, rate: Int): String {
        val s = frames / rate.coerceAtLeast(1)
        return String.format("%02d:%02d", s / 60, s % 60)
    }

    override fun onDestroy() {
        super.onDestroy()
        generation++
        releasePlayer()
        converterThread.shutdownNow()
    }

    companion object {
        private const val PREF_FOLDER = "music_folder_uri"
        private const val PREF_QUALITY = "quality"
    }
}
