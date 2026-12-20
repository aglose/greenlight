package own.media.review

import android.media.MediaCodec
import android.media.MediaPlayer
import android.os.HandlerThread

class Finish : MediaPlayer.OnCompletionListener {
    override fun onCompletion(mp: MediaPlayer) { mp.release() }
}

// Silent: released under backticks (33).
fun backticked() {
    val p = MediaPlayer()
    p.`release`()
}

// Silent: a named listener may release it (34).
fun namedListener(path: String) {
    val p = MediaPlayer()
    p.setDataSource(path)
    p.prepare()
    val listener = Finish()
    p.setOnCompletionListener(listener)
    p.start()
}

// Silent: a codec callback gets the codec.
fun codecCallback(mime: String, cb: MediaCodec.Callback) {
    val c = MediaCodec.createDecoderByType(mime)
    c.setCallback(cb)
}

// Silent: the thread quit under backticks.
fun quitBackticked() {
    val t = HandlerThread("w")
    t.start()
    t.`quitSafely`()
}

// Silent: discarded, with a listener installed in the chain.
fun discardedListener(listener: MediaPlayer.OnCompletionListener) {
    MediaPlayer().setOnCompletionListener(listener)
    println()
}

// Silent: copied to another local.
fun copied() {
    val p = MediaPlayer()
    val q = p
    q.start()
}

// Reported, without the edit: `length` is declared inside what the `try` would wrap and used after (21).
fun durationOf(path: String): Int {
    val p = MediaPlayer()
    p.setDataSource(path)
    p.prepare()
    val length = p.duration
    return length
}

// Reported, with the edit: the declaration inside is not used after.
fun durationTwice(path: String): Int {
    val p = MediaPlayer()
    p.setDataSource(path)
    val length = p.duration
    return length * 2 + p.duration
}
