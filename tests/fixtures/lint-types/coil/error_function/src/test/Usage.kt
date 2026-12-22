package test.usage

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.util.AttributeSet
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ImageView
import coil3.ImageLoader
import coil3.load
import coil3.request.ImageRequest
import coil3.request.crossfade
import coil3.request.placeholder
import coil3.request.target

class AvatarView(context: Context, attrs: AttributeSet?) : ImageView(context, attrs) {
    fun show(url: String?) {
        load(url) {
            crossfade(true)
            placeholder(android.R.drawable.ic_menu_gallery)
            error(android.R.drawable.ic_delete)
        }
        this.load(url) { error(ColorDrawable(Color.RED)) }
    }

    fun check(url: String?) {
        val checked = url ?: error("no url")
        load(checked)
    }
}

class Card(context: Context) : FrameLayout(context) {
    private val picture = ImageView(context)
    private val button: ImageButton by lazy { findViewById(1) }
    private lateinit var late: ImageView
    private val found by lazy { ImageView(context) }

    fun bind(url: String, fallback: Int) {
        picture.load(url) { error(fallback) }
        button.load(url) { error(fallback) }
        late.load(url) { error(fallback) }
        found.load(url) { error(fallback) }
        findViewById<ImageView>(2).load(url) { error(fallback) }
        (getChildAt(0) as ImageView).load(url) { error(fallback) }
        (getChildAt(0) as? ImageView)?.load(url) { error(fallback) }
        picture.apply {
            load(url) { error(fallback) }
        }
        listOf(picture, late).forEach { it.load(url) { error(fallback) } }
        listOf(picture, late).forEachIndexed { i, view -> view.load(url) { error(i) } }
        when (val child = getChildAt(1)) {
            is ImageView -> child.load(url) { error(fallback) }
            else -> error("no image")
        }
    }
}

object Requests {
    private const val FALLBACK = android.R.drawable.ic_delete

    fun request(context: Context, url: String?, view: ImageView, round: Boolean): ImageRequest = ImageRequest.Builder(context)
        .data(url)
        .crossfade(true)
        .target(view)
        .apply {
            if (round) placeholder(FALLBACK)
            error(FALLBACK)
        }
        .listener(onError = { _, result -> error("failed: ${result.throwable}") })
        .target(onSuccess = { error("not here") }, onError = { error("nor here") })
        .build()

    fun configured(context: Context, configure: ImageRequest.Builder.() -> Unit = { error(FALLBACK) }) = ImageRequest.Builder(context).apply(configure).build()

    fun enqueue(context: Context, loader: ImageLoader) {
        loader.enqueue(configured(context) { error(FALLBACK) })
        loader.enqueue(ImageRequest.Builder(context).also { it.error(null) }.build())
        val request = ImageRequest.Builder(context).run {
            data("x")
            error(FALLBACK)
        }
        val job = requireNotNull(request) { "no request" }
        check(job.hashCode() != 0) { error("not in a builder") }
    }
}

fun View.image(id: Int): ImageView = findViewById(id) ?: error("no view $id")

fun View.show(url: String) = image(1).load(url) { error(2) }

@Suppress("CoilErrorFunction")
fun suppressed(view: ImageView) = view.load("url") { error(2) }

fun commented(view: ImageView) {
    //noinspection CoilErrorFunction
    view.load("url") { error(2) }
    view.load("url") { error(3) }
}
