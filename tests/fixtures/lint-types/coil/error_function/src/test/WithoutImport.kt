package test.without

import android.content.Context
import android.graphics.drawable.Drawable
import android.widget.ImageView
import coil3.Image
import coil3.ImageLoader
import coil3.load
import coil3.request.ImageRequest

const val PLACEHOLDER = 7

fun getPicture(): Drawable? = null

class Loads(private val imageView: ImageView, private val nullable: ImageView?, private val loader: ImageLoader) {
    fun loads(url: String, drawable: Drawable, image: Image, noImage: Image?, any: Any) {
        imageView.load(url) {
            error(1)
        }
        imageView.load(url) { error(PLACEHOLDER) }
        imageView.load(url) { error("message") }
        imageView.load(url) { error("message $url") }
        imageView.load(url) { error(drawable) }
        imageView.load(url) { error(getPicture()!!) }
        imageView.load(url) { error(getPicture()) }
        imageView.load(url) { error(any) }
        imageView.load(url) { error(url) }
        imageView.load(url) { error(IllegalStateException("x")) }
        imageView.load(url) { error((1)) }
        imageView.load(url) { error(message = "named") }
        // Coil's own members.
        imageView.load(url) { error(image) }
        imageView.load(url) { error(noImage) }
        imageView.load(url) { error(null) }
        imageView.load(url) { error { null } }
        imageView.load(url) { error({ null }) }
        imageView.load(url) { error(image = image) }
        imageView.load(url) { this.error(image) }
        // The receiver written otherwise.
        nullable?.load(url) { error(2) }
        nullable!!.load(url) { error(2) }
        imageView.load(url, loader) { error(2) }
        imageView.load(url, builder = { error(2) })
        imageView.load(url, loader, { error(2) })
        imageView.load(data = url, imageLoader = loader, builder = { error(2) })
        with(imageView) { load(url) { error(2) } }
        imageView.apply { load(url) { error(2) } }
        // Written out, and qualified.
        imageView.load(url) { kotlin.error(3) }
        imageView.load(url) { kotlin . error ( 3 ) }
        // Part of another expression.
        imageView.load(url) {
            val x = getPicture() ?: error("none")
            if (url.isEmpty()) error("empty") else size(3)
            when (url) {
                "a" -> error("a")
                else -> placeholder(image)
            }
            size(url.toIntOrNull() ?: error("no size"))
            require(error("argument"))
            return@load error("returned")
        }
        // Outside of any lambda, and in lambdas of others.
        if (url.isEmpty()) error("outside")
        imageView.post { error("post") }
        imageView.setOnClickListener { error("click") }
        listOf(1).forEach { error("each") }
    }

    fun nested(url: String) {
        imageView.load(url) {
            listOf(1).forEach { error("nested") }
            val run = object : Runnable {
                override fun run() {
                    error("in an object")
                }
            }
            fun local() {
                error("local")
            }
            fun expression(): Nothing = error("local expression")
            val lambda = { error("lambda in a variable") }
            class Local {
                val p: Int = error("local class")
                fun f() {
                    error("local class fun")
                }
            }
            listener(onStart = { error("start") }, onError = { _, _ -> error("onError") })
            target { error("target") }
        }
    }

    fun builders(context: Context, url: String, builder: ImageRequest.Builder, maybe: ImageRequest.Builder?) {
        ImageRequest.Builder(context).data(url).apply { error(4) }.build()
        ImageRequest.Builder(context).data(url).also { error(4) }.build()
        ImageRequest.Builder(context).let { error(4) }
        ImageRequest.Builder(context).run { error(4) }
        ImageRequest.Builder(context).takeIf { error(4) }
        with(ImageRequest.Builder(context)) { error(5) }
        run { error(5) }
        buildString { error(5) }
        builder.apply { error(4) }
        maybe?.apply { error(4) }
        builder.listener(onError = { _, _ -> error("x") })
        builder.target(onError = { error("x") })
        builder.target { error("x") }
        builder.error { error("x") }
        builder.placeholder { error("x") }
        // Not a builder any more.
        builder.build().apply { error("x") }
        builder.build().let { error("x") }
        ImageLoader.Builder(context).apply { error("x") }
        ImageLoader.Builder(context).components { error("x") }
    }

    fun ImageRequest.Builder.extension() {
        error(6)
        apply { error(6) }
        run { error(6) }
        this.apply { error(6) }
        listener(onStart = { error(6) })
        data(1).apply { error(6) }
    }

    fun ImageRequest.Builder.expression() = apply { error(6) }

    val block: ImageRequest.Builder.() -> Unit = { error("a property") }
}
