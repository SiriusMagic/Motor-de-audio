package com.siriusmagic.motordemo

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.widget.*
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

class MainActivity : AppCompatActivity() {

    private val PERMISSION_REQUEST_CODE = 100

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        val titleText = findViewById<TextView>(R.id.titleText)
        val descriptionText = findViewById<TextView>(R.id.descriptionText)
        val browseButton = findViewById<Button>(R.id.browseButton)
        val convertButton = findViewById<Button>(R.id.convertButton)
        val aboutButton = findViewById<Button>(R.id.aboutButton)
        val statusText = findViewById<TextView>(R.id.statusText)

        titleText.text = "🎵 Motor de Audio"
        descriptionText.text = "MPT4.5 Codec Converter\nv0.1.0"

        // Check permissions
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            if (!hasStoragePermission()) {
                requestStoragePermission()
            }
        }

        browseButton.setOnClickListener {
            statusText.text = "📁 Browse folder feature coming soon...\n\nSupported: Cinema, Balanced, EcoBattery"
            Toast.makeText(this, "Browse folder feature", Toast.LENGTH_SHORT).show()
        }

        convertButton.setOnClickListener {
            statusText.text = "🔄 Convert file feature coming soon...\n\nUse desktop app for now:\n./target/release/examples/demo_app"
            Toast.makeText(this, "Convert file feature", Toast.LENGTH_SHORT).show()
        }

        aboutButton.setOnClickListener {
            val aboutText = """
                Motor de Audio - MPT4.5 Codec
                Version: 0.1.0

                Three Quality Categories:

                🎬 Cinema: Lossless (320kbps+)
                   Stereo, 48kHz
                   For offline storage

                ⚖️  Balanced: Lossy (192kbps)
                   Stereo, 44.1kHz
                   For streaming

                🔋 EcoBattery: Ultra-low (48kbps)
                   Mono, 22.05kHz
                   For battery mode

                Built with:
                • Rust (Zero GC)
                • Predictive Coding
                • Rice Entropy Encoding
                • Psychoacoustic Masking

                Performance:
                • 160-500x realtime encoding
                • <100ms latency
                • <50MB memory footprint

                Author: SiriusMagic
                GitHub: github.com/SiriusMagic/Motor-de-audio
            """.trimIndent()

            statusText.text = aboutText
            Toast.makeText(this, "About Motor de Audio", Toast.LENGTH_SHORT).show()
        }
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
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // For Android 11+
            ActivityCompat.requestPermissions(
                this,
                arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE
                ),
                PERMISSION_REQUEST_CODE
            )
        } else {
            // For Android 10 and below
            ActivityCompat.requestPermissions(
                this,
                arrayOf(
                    Manifest.permission.READ_EXTERNAL_STORAGE,
                    Manifest.permission.WRITE_EXTERNAL_STORAGE
                ),
                PERMISSION_REQUEST_CODE
            )
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)

        if (requestCode == PERMISSION_REQUEST_CODE) {
            if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                Toast.makeText(this, "Storage permission granted", Toast.LENGTH_SHORT).show()
            } else {
                Toast.makeText(this, "Storage permission denied", Toast.LENGTH_SHORT).show()
            }
        }
    }
}
