package com.example.media

import android.net.Uri
import androidx.media3.common.Format
import androidx.media3.common.util.TimestampAdjuster
import androidx.media3.exoplayer.analytics.PlayerId
import androidx.media3.exoplayer.hls.DefaultHlsExtractorFactory
import androidx.media3.exoplayer.hls.HlsExtractorFactory
import androidx.media3.exoplayer.hls.HlsMediaChunkExtractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.text.SubtitleParser

// A call inside the override of the method it calls: the method's own marker (inherited from the
// interface's method) is the closest annotation, and lint judges only that one.
class Factory : HlsExtractorFactory {
    private val delegate = DefaultHlsExtractorFactory()

    override fun createExtractor(
        uri: Uri,
        format: Format,
        muxedCaptionFormats: List<Format>?,
        timestampAdjuster: TimestampAdjuster,
        responseHeaders: Map<String, List<String>>,
        sniffingExtractorInput: ExtractorInput,
        playerId: PlayerId,
    ): HlsMediaChunkExtractor =
        Wrapped(delegate.createExtractor(uri, format, muxedCaptionFormats, timestampAdjuster, responseHeaders, sniffingExtractorInput, playerId))

    override fun setSubtitleParserFactory(subtitleParserFactory: SubtitleParser.Factory): HlsExtractorFactory = apply {
        delegate.setSubtitleParserFactory(subtitleParserFactory)
    }

    override fun experimentalParseSubtitlesDuringExtraction(parseSubtitlesDuringExtraction: Boolean): HlsExtractorFactory = apply {
        delegate.experimentalParseSubtitlesDuringExtraction(parseSubtitlesDuringExtraction)
    }

    fun notAnOverride(parse: Boolean) {
        delegate.experimentalParseSubtitlesDuringExtraction(parse)
    }

    override fun getOutputTextFormat(sourceFormat: Format): Format = delegate.getOutputTextFormat(sourceFormat)

    // Java getters read as Kotlin properties.
    private class Wrapped(private val extractor: HlsMediaChunkExtractor) : HlsMediaChunkExtractor {
        override fun init(extractorOutput: ExtractorOutput) = extractor.init(extractorOutput)
        override fun read(extractorInput: ExtractorInput): Boolean = extractor.read(extractorInput)
        override fun isPackedAudioExtractor(): Boolean = extractor.isPackedAudioExtractor
        override fun isReusable(): Boolean = extractor.isReusable
        override fun recreate(): HlsMediaChunkExtractor = Wrapped(extractor.recreate())
        override fun onTruncatedSegmentParsed() = extractor.onTruncatedSegmentParsed()
    }
}
