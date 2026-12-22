package test.views

import android.content.Context
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

open class Custom(context: Context) : ImageView(context) {
    open fun load(block: () -> Unit) = Unit
    open fun error(message: String) = Unit
}

class More(context: Context) : Custom(context) {
    override fun load(block: () -> Unit) {
        super.load { error("super") }
        super<Custom>.load { error(1) }
        load { error(1) }
        this.load { error(1) }
        super.load(block)
    }
    fun other(view: ImageView) {
        view.load("url") { error("the custom view's") }
        view.load("url") { error(1) }
        with(view) { load("url") { error(1) } }
        load("url") { error(1) }
        this@More.load("url") { error(1) }
    }
}

class Outside(context: Context) {
    private val custom = Custom(context)
    private val view: ImageView? = null
    private lateinit var late: ImageView
    private val lazily by lazy { ImageView(context) }
    private var made = custom.apply { }
    private val views = mutableMapOf<Int, ImageView>()
    fun f(url: String?) {
        custom.load { error("a member") }
        custom.load(url) { error("an extension") }
        view?.load(url) { error("safe") }
        view!!.load(url) { error("not null") }
        late.load(url) { error("lateinit") }
        lazily.load(url) { error("lazy") }
        made.load(url) { error("apply") }
        views[1]?.load(url) { error("map") }
        views.getValue(1).load(url) { error("map") }
        views.values.forEach { it.load(url) { error("values") } }
        (view ?: custom).load(url) { error("elvis") }
        val holder = object { val image = ImageView(null) }
        holder.image.load(url) { error("an anonymous object's") }
        custom.run { load(url) { error("the custom view's") } }
        custom.run { load(url) { error(1) } }
        custom.also { it.load(url) { error("it") } }
        listOf(custom to url).forEach { (view, url) -> view.load(url) { error("destructured") } }
        for ((id, view) in views) view.load(url) { error("destructured $id") }
    }
    fun requests(context: Context, url: String?, builder: ImageRequest.Builder) {
        ImageRequest.Builder(context).data(url).apply { error("apply") }.build()
        ImageRequest.Builder(context).data(url).also { error("also") }.build()
        ImageRequest.Builder(context).run { error("run") }
        ImageRequest.Builder(context).target(onError = { error("target") })
        ImageRequest.Builder(context).listener(onError = { _, _ -> error("listener") })
        ImageRequest.Builder(context).listener { error("one lambda") }
        ImageRequest.Builder(context).placeholder { error("factory") }
        ImageRequest.Builder(context).error { error("factory") }
        ImageRequest.Builder(context).fallback { null ?: error("factory") }
        with(ImageRequest.Builder(context)) { error("with") }
        builder.apply { url ?: error("url") }
        builder.apply { url?.let { data(it) } ?: error("url") }
        builder.data(url ?: error("no lambda"))
        ImageRequest.Builder(context).build().newBuilder().apply { error("newBuilder") }
        ImageRequest.Builder(context).build().newBuilder(context).apply { error("newBuilder") }
        builder.takeIf { url != null }?.apply { error("takeIf") }
        requireNotNull(url) { error("not a builder") }
        view?.post { error("not a builder") }
        custom.setOnClickListener { error("not load") }
        kotlin.with(builder) { kotlin.error("qualified") }
    }
}
