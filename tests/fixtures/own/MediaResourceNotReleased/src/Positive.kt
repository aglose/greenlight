package own.media

import android.content.Context
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaPlayer
import android.media.SoundPool
import android.media.ToneGenerator
import android.net.Uri
import android.os.HandlerThread

fun duration(path: String): Long {
    val extractor = MediaExtractor()
    extractor.setDataSource(path)
    return extractor.getTrackFormat(0).getLong(MediaFormat.KEY_DURATION)
}

fun codecName(mime: String): String {
    val codec = MediaCodec.createDecoderByType(mime)
    return codec.name
}

fun play(ctx: Context, uri: Uri) {
    val player = MediaPlayer()
    player.setDataSource(ctx, uri)
    player.prepare()
    player.start()
}

fun rate(): Int {
    val track = AudioTrack.Builder().setAudioFormat(AudioFormat.Builder().build()).build()
    return track.sampleRate
}

fun beep() {
    val tone = ToneGenerator(AudioManager.STREAM_NOTIFICATION, 100)
    tone.startTone(ToneGenerator.TONE_PROP_BEEP)
}

fun orphan() {
    HandlerThread("orphan").start()
}

fun click(ctx: Context, res: Int) {
    SoundPool.Builder().build().load(ctx, res, 1)
}

// A use in a nested block: reported, without the fix.
fun maybePlay(ctx: Context, uri: Uri, now: Boolean) {
    val player = MediaPlayer.create(ctx, uri)
    if (now) {
        player.start()
    }
}

// A started thread whose looper is not read.
fun worker(): String {
    val thread = HandlerThread("worker")
    thread.start()
    return thread.name
}
