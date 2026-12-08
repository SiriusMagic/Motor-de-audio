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

    /** A song in the folder: its original file (if any) and its .mmpt next to it (once converted). */
    private class Track(val name: String, val dir: DocumentFile, val source: DocumentFile?, @Volatile var mpt: DocumentFile?) {
        @Volatile var state = if (mpt != null) State.READY else State.PENDING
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
        contentResolver.takePersistableUriPermission(
            uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        )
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
        File(filesDir, "library").deleteRecursively()
        if (saved != null && contentResolver.persistedUriPermissions.any {
                it.uri == saved && it.isReadPermission && it.isWritePermission
            }) {
            loadFolder(saved)
        } else {
            statusText.text = "Elige tu carpeta de música. Cada canción se convierte a MPT4.5 y se guarda como Nombre.mmpt junto a la original."
        }
    }

    private fun loadFolder(treeUri: Uri) {
        folderUri = treeUri
        stop()
        val gen = ++generation
        statusText.text = "Leyendo carpeta..."
        converterThread.execute {
            val root = DocumentFile.fromTreeUri(this, treeUri)
            val found = mutableListOf<Track>()
            if (root != null) collectAudio(root, found, depth = 0)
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

    private fun collectAudio(dir: DocumentFile, out: MutableList<Track>, depth: Int) {
        val sources = mutableMapOf<String, DocumentFile>()
        val converted = mutableMapOf<String, DocumentFile>()
        for (f in dir.listFiles()) {
            val name = f.name ?: continue
            val ext = name.substringAfterLast('.', "").lowercase()
            when {
                f.isDirectory && depth < 3 -> collectAudio(f, out, depth + 1)
                !f.isFile -> {}
                name.endsWith(PART_SUFFIX) -> f.delete()
                ext == MPT_EXT -> converted[name.substringBeforeLast('.')] = f
                ext in audioExtensions -> sources.putIfAbsent(name.substringBeforeLast('.'), f)
            }
        }
        for (base in sources.keys + converted.keys) {
            out.add(Track(base, dir, sources[base], converted[base]))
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
                t.mpt = convertIntoFolder(t)
                State.READY
            } catch (e: Exception) {
                State.FAILED
            }
        }
        main.post { if (gen == generation) { refreshList(); showSummary() } }
    }

    /** Writes "<name>.mmpt.part" next to the original, then renames it so a half-written file is never picked up. */
    private fun convertIntoFolder(t: Track): DocumentFile {
        val source = t.source ?: throw IllegalStateException("No source")
        val part = t.dir.createFile("application/octet-stream", "${t.name}.$MPT_EXT$PART_SUFFIX")
            ?: throw IllegalStateException("Cannot create file in folder")
        try {
            contentResolver.openOutputStream(part.uri, "w")!!.use { out ->
                Mpt4Converter.convert(this, source.uri, out, quality)
            }
            if (!part.renameTo("${t.name}.$MPT_EXT")) throw IllegalStateException("Cannot rename")
            return t.dir.findFile("${t.name}.$MPT_EXT") ?: part
        } catch (e: Exception) {
            part.delete()
            throw e
        }
    }

    private fun showSummary() {
        val ready = playlist.filter { it.state == State.READY }
        val failed = playlist.count { it.state == State.FAILED }
        val withSource = ready.filter { it.source != null }
        val original = withSource.sumOf { it.source!!.length() }
        val converted = withSource.sumOf { it.mpt?.length() ?: 0 }
        statusText.text = buildString {
            append("${ready.size} canciones .$MPT_EXT guardadas en la carpeta · ${mb(original)} → ${mb(converted)}")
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
                this,
                track.mpt!!.uri,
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
        private const val MPT_EXT = "mmpt"
        private const val PART_SUFFIX = ".part"
    }
}
