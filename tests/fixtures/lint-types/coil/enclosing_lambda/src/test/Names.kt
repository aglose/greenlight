package test.names

import android.content.Context
import android.view.View

// The detector goes by the text of types: these are not Android's nor Coil's.
class ImageViewHolder {
    fun load(block: () -> Unit) = Unit
    fun show(block: () -> Unit) = Unit
}

class Outer {
    class ImageView {
        fun load(block: () -> Unit) = Unit
    }

    class Holder {
        fun load(block: () -> Unit) = Unit
    }
}

class ZoomImageView(context: Context) : View(context) {
    fun load(url: String, block: () -> Unit) = Unit
    fun reload() = load("url") { error("implicit this") }
}

class ImageRequest {
    class Builder {
        fun error(resource: Int) = this
        fun configure(block: Builder.() -> Unit) = apply(block)
    }

    class BuilderFactory {
        fun configure(block: () -> Unit) = Unit
    }
}

class ImageRequestBuilder {
    fun configure(block: () -> Unit) = Unit
}

class Names(private val context: Context) {
    fun names() {
        ImageViewHolder().load { error("contains ImageView") }
        ImageViewHolder().show { error("not load") }
        Outer.ImageView().load { error("nested") }
        Outer.Holder().load { error("no ImageView") }
        ZoomImageView(context).load("url") { error("subclass name") }
        with(ZoomImageView(context)) { load("url") { error("implicit receiver") } }
        ImageRequest.Builder().apply { error("another builder") }
        ImageRequest.Builder().apply { error(1) }
        ImageRequest.Builder().configure { error("another builder") }
        ImageRequest.BuilderFactory().configure { error("a prefix is enough") }
        ImageRequestBuilder().configure { error("no dot") }
        Pair(ImageViewHolder(), 1).load { error("type argument") }
    }

    fun Pair<ImageViewHolder, Int>.load(block: () -> Unit) = Unit
}
