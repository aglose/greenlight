package own.media2

import android.content.Context
import android.media.AudioRecord
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.os.Handler
import android.os.HandlerThread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

class Owner {
    var player: MediaPlayer? = null
    private var record: AudioRecord? = null
    private val thread = HandlerThread("car-gl").also { it.start() }            // property, not a local
    fun startRecord() { record = AudioRecord.Builder().build() }                // assigned to a property
}

class Keeper(val player: MediaPlayer)
class MyPlayer : MediaPlayer()

// One function per case: a `release` name anywhere in a function silences all of it.
fun n1(ctx: Context, id: Int) { val p = MediaPlayer.create(ctx, id); p.setOnCompletionListener { it.release() }; p.start() } // listener releases
fun n2(path: String) { val e = MediaExtractor(); try { e.setDataSource(path) } finally { e.release() } }                     // released
fun n3(owner: Owner) { val m = MediaPlayer().also { owner.player = it }; m.prepare() }                                       // handed off via also
fun n4(path: String) { MediaMetadataRetriever().use { it.setDataSource(path) } }                                             // AutoCloseable: MissingUseCall's
fun n5(): String { val idle = HandlerThread("never-started"); return idle.name }                                            // never started
fun n6(mime: String, codecs: MutableList<MediaCodec>) { val c = MediaCodec.createDecoderByType(mime); codecs += c }          // escapes into a collection
fun n7(scope: CoroutineScope) { val q = MediaPlayer(); scope.launch { q.start() } }                                          // captured by a lambda
fun n8() { val t = HandlerThread("w"); t.start(); Handler(t.looper).post { } }                                               // looper escapes
fun n9(): AudioRecord { val r = AudioRecord.Builder().build(); return r }                                                    // returned
fun n10() = MediaPlayer()                                                                                                    // expression body, not a local
fun n11(ctx: Context): MediaPlayer = MediaPlayer.create(ctx, 1).apply { start() }                                            // returned via apply
fun n12(): Keeper { val p = MediaPlayer(); p.prepare(); return Keeper(p) }                                                   // passed to a constructor
fun n13() { val p = MediaPlayer(); p.let { it.start() } }                                                                    // a scope function hands it on
fun n14() { val p = MyPlayer(); p.start() }                                                                                  // a project subclass
fun n15(ctx: Context) = run { MediaPlayer.create(ctx, 1).start() }                                                          // last statement of a lambda
fun n16(): MediaPlayer { val p = MediaPlayer(); return if (p.isPlaying) p else p }                                           // returned
fun n17(ctx: Context) { val p = MediaPlayer.create(ctx, 1); p.setOnErrorListener(::onError) }                              // a callable reference
fun n18() { var p = MediaPlayer(); p.start(); p = MediaPlayer() }                                                            // var
fun onError(p: MediaPlayer, what: Int, extra: Int): Boolean = p.hashCode() == what + extra
