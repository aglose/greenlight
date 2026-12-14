package com.example.media

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.analytics.AnalyticsListener
import androidx.media3.exoplayer.source.LoadEventInfo
import androidx.media3.exoplayer.source.MediaLoadData
import androidx.media3.exoplayer.source.MediaSource

class Pool(context: Context) {
    private val player: ExoPlayer = ExoPlayer.Builder(context).build()
    private var loaded = 0L

    // The parameters of an override in an object expression, and their uses.
    private val loadListener = object : AnalyticsListener {
        override fun onLoadCompleted(eventTime: AnalyticsListener.EventTime, loadEventInfo: LoadEventInfo, mediaLoadData: MediaLoadData) {
            if (mediaLoadData.dataType == C.DATA_TYPE_MEDIA) loaded += loadEventInfo.bytesLoaded
        }
    }

    init {
        player.addAnalyticsListener(loadListener)
    }

    // Java getters and fields read as Kotlin properties.
    fun stats(): String {
        val counters = player.videoDecoderCounters?.also { it.ensureUpdated() }
        val rendered = counters?.renderedOutputBufferCount?.toLong()
        val format = player.videoFormat
        val size = player.videoSize
        return "$rendered ${format?.sampleMimeType} ${size.width} ${counters?.droppedBufferCount?.toLong()}"
    }

    fun load(source: MediaSource, live: Boolean, at: Long?) {
        when (live) {
            true -> player.setMediaSource(source)
            false -> player.setMediaSource(source, at ?: 0L)
        }
        player.setMediaItem(MediaItem.fromUri("https://example.com/a.m3u8"))
        player.prepare()
    }
}
