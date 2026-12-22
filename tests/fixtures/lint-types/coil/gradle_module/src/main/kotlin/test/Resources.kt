package test.app

import android.content.Context
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import coil3.request.crossfade
import coil3.request.placeholder
import test.app.databinding.RowBinding

class Row(private val binding: RowBinding) {
    fun bind(url: String?) {
        binding.picture.load(url) {
            crossfade(true)
            placeholder(R.drawable.broken)
            error(R.drawable.broken)
        }
    }
}

class Resources(private val view: ImageView) {
    fun show(url: String?, round: Boolean) {
        view.load(url) { error(R.drawable.broken) }
        view.load(url) { error(test.app.R.drawable.broken) }
        view.load(url) { error((R.drawable.broken)) }
        view.load(url) { error(message = R.drawable.broken) }
        view.load(url) { error(android.R.drawable.ic_delete) }
        view.load(url) { error(if (round) R.drawable.broken else android.R.drawable.ic_delete) }
        view.load(url) { error(R.string.failed) }
        view.load(url) { error(view.context.getString(R.string.failed)) }
        view.load(url) { error(view.context.getDrawable(R.drawable.broken)!!) }
        view.load(url) { error(R.color.red) }
        view.load(url) { error(R.id.picture) }
        view.load(url) { error(R.layout.row) }
        view.load(url) { error(R.attr.fallback) }
        view.load(url) { error(R.styleable.Avatar) }
        view.load(url) { error(R.styleable.Avatar_fallback) }
        val fallback = R.drawable.broken
        view.load(url) { error(fallback) }
        view.load(url) { error(FALLBACK) }
        view.load(url) { fail(R.drawable.broken) }
    }

    fun request(context: Context, url: String?) = ImageRequest.Builder(context)
        .data(url)
        .placeholder(R.drawable.broken)
        .apply { error(R.drawable.broken) }
        .build()

    private fun fail(resource: Int) = Unit

    private companion object {
        val FALLBACK = R.drawable.broken
    }
}

class Overriding(private val view: ImageView) {
    fun error(resource: Int) = Unit
    fun show(url: String?) {
        view.load(url) { error(R.drawable.broken) }
        view.load(url) { error("message") }
    }
}
