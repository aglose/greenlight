package com.example.media

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.Player
import androidx.media3.exoplayer.DecoderCounters
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.LoadEventInfo

class Holder {
    var counters: DecoderCounters? = null
    var bytes = 0L
    var format: Format? = null
}

class Shapes(context: Context) {
    // An assignment through an implicit receiver in a scope function.
    val player: ExoPlayer = ExoPlayer.Builder(context).build().apply { repeatMode = Player.REPEAT_MODE_OFF }
    private var total = 0L
    private var counters: DecoderCounters? = null
    private var format: Format? = null
    private val holder = Holder()

    fun assignments(info: LoadEventInfo, other: ExoPlayer) {
        total = info.bytesLoaded
        total += info.bytesLoaded
        holder.bytes = info.bytesLoaded
        counters = player.videoDecoderCounters
        holder.counters = player.videoDecoderCounters
        format = player.videoFormat
        format = other.getVideoFormat()
        this.total = info.bytesLoaded
        var local = 0L
        local = info.bytesLoaded
        val sum = info.bytesLoaded + total
        println("$local $sum")
    }

    fun staticFields(type: Int): Boolean {
        val media = C.DATA_TYPE_MEDIA
        return type == C.DATA_TYPE_MEDIA || media == C.DATA_TYPE_MANIFEST
    }

    fun getters(): Any? {
        val c = player.videoDecoderCounters
        c?.ensureUpdated()
        player.videoDecoderCounters?.ensureUpdated()
        val f = player.videoFormat ?: player.audioFormat
        return listOf(c, f, player.videoSize, player.isSleepingForOffload, player.getAudioDecoderCounters())
    }

    fun setters() {
        player.skipSilenceEnabled = true
        player.setSkipSilenceEnabled(false)
        player.repeatMode = Player.REPEAT_MODE_ALL
        player.apply { pauseAtEndOfMediaItems = true }
        with(player) { videoScalingMode = C.VIDEO_SCALING_MODE_SCALE_TO_FIT }
    }
}
