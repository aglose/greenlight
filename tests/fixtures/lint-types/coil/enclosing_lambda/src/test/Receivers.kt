package test.receivers

import android.content.Context
import android.view.View
import android.widget.ImageButton
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import coil3.request.ImageRequest.Builder

open class Loader {
    fun load(block: () -> Unit) = Unit
}

class ImageViewLoader : Loader() {
    fun reload() = load { error("implicit subclass") }
    val field = load { error("a field") }

    init {
        load { error("an initializer") }
    }

    companion object {
        fun create() = ImageViewLoader().load { error("companion") }
    }

    inner class Inner {
        fun reload() = load { error("outer class") }
    }

    fun outer() {
        object : Runnable {
            override fun run() {
                load { error("around an object") }
            }
        }
    }
}

object SingleImageViewLoader : Loader()

interface Loading {
    fun load(block: () -> Unit)
}

class ImageViewLoading(private val delegate: Loading) : Loading by delegate

fun View.load(block: () -> Unit) = Unit
fun Any?.loadAny(block: () -> Unit) = Unit
fun <T> T.loadGeneric(block: () -> Unit) = Unit
fun Builder.configured(block: () -> Unit) = Unit
fun Any.anything(block: () -> Unit) = Unit
fun <A, B> combined(first: A, second: B, block: (A, B) -> Unit) = Unit

typealias Picture = ImageView

class Receivers(private val context: Context, private val picture: Picture) {
    fun receivers(any: Any, loader: Loader, nullable: ImageViewLoader?, url: String, view: View, builder: Builder, views: List<ImageView>, maybe: Builder?) {
        ImageViewLoader().load { error("declared in a superclass") }
        nullable?.load { error("safe") }
        nullable!!.load { error("not null") }
        SingleImageViewLoader.load { error("object") }
        ImageViewLoading(ImageViewLoading(object : Loading { override fun load(block: () -> Unit) = Unit })).load { error("delegated") }
        loader.load { error("superclass") }
        if (loader is ImageViewLoader) loader.load { error("smart cast") }
        (loader as ImageViewLoader).load { error("cast") }
        loader.load { error("after a cast") }
        if (any is ImageView) any.load(url) { error("smart cast to a view") }
        if (any is ImageView) any.load { error("smart cast to a view") }
        if (any is Builder) any.apply { error("smart cast to a builder") }
        picture.load { error("extension on View") }
        view.load { error("a View") }
        ImageButton(context).load { error("extension on View") }
        ImageView(context).load { error("extension on View") }
        ImageView(context).loadAny { error("not load") }
        ImageView(context).loadGeneric { error("not load") }
        builder.anything { error("extension on Any") }
        builder.configured { error("extension on Builder") }
        (any as Builder).anything { error("cast") }
        any.apply { error("Any") }
        maybe.apply { error("nullable") }
        maybe?.build().apply { error("a request") }
        maybe.let { error("nullable") }
        views.first().load { error("generic") }
        views.first().load(url) { error("generic") }
        combined(1, builder) { _, _ -> error("inferred parameter") }
        combined(1, builder, fun(_: Int, _: Builder) { error("inferred parameter") })
        with(builder) { listener(onStart = { error("implicit receiver") }) }
        with(builder) { also { error("implicit receiver") } }
        with(builder) { anything { error("implicit receiver") } }
        with(builder) { with(1) { anything { error("implicit Int") } } }
        with(builder) { let { it.also { error("it") } } }
        with(builder) { this@Receivers.anything { error("explicit this") } }
        builder.also { b -> b.also { error("parameter") } }
        mutableListOf<Builder>().apply { error("list") }
        HashMap<String, Builder>().apply { error("map") }
        mutableMapOf<String, List<Builder>>().getOrPut("x") { error("map") }
        lazy { builder }.also { error("lazy") }
        sequenceOf(builder).map { error("sequence") }
        runCatching { builder }.onFailure { error("result") }
        Pair(builder, 1).let { error("pair") }
        (builder to 1).let { error("pair") }
        val lambda = { builder }
        lambda.let { error("lambda") }
        ImageRequest.Builder::class.let { error("class literal") }
        ImageRequest.Builder::class.java.let { error("class literal") }
        builder::build.let { error("reference") }
        context.let(::Builder).let { error("constructor reference") }
        arrayOfNulls<Builder>(1).let { error("array") }
        (if (url.isEmpty()) builder else builder.data(1)).let { error("if") }
        (maybe ?: builder).let { error("elvis") }
        maybe!!.let { error("not null") }
        maybe.let { error("after not null") }
        maybe.run { error("after not null") }
    }

    fun <T : Builder> bounded(builder: T, list: List<T>, block: () -> Unit) {
        builder.apply { error("type parameter") }
        builder.anything { error("type parameter") }
        list.forEach { error("type parameter") }
        bounded(builder, list) { error("parameters") }
    }

    fun <T> twice(builder: T) where T : Builder {
        builder.apply { error("where") }
    }
}
