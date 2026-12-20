package own.media.suppressed

import android.media.MediaExtractor

@Suppress("MediaResourceNotReleased")
fun byId(path: String) { val e = MediaExtractor(); e.setDataSource(path) }

@Suppress("greenlight:MediaResourceNotReleased")
fun byPrefixedId(path: String) { val e = MediaExtractor(); e.setDataSource(path) }

@Suppress("leaks")
fun bySet(path: String) { val e = MediaExtractor(); e.setDataSource(path) }

@Suppress("CallbackFlowWithoutAwaitClose")
fun notSuppressed(path: String) { val e = MediaExtractor(); e.setDataSource(path) }
