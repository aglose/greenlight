package test.notbuilder

import android.content.Context
import android.os.Handler
import android.view.View
import android.widget.ImageView
import coil3.Image
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import coil3.target.Target

// Lambdas the check knows without a builder as their receiver: only what is around decides.
class ImageViewLoader {
    fun load(block: () -> Unit) = Unit
    fun <T> load(value: T, block: (T) -> Unit) = Unit
}

class OfFunctionType : () -> String {
    override fun invoke() = ""
}

abstract class AlsoText : Text, () -> String

fun interface Text {
    fun text(): String
}

open class TakesText(private val loader: ImageViewLoader) {
    fun error(text: Text) = Unit
    fun f(own: OfFunctionType, block: () -> String, suspending: suspend () -> String, both: AlsoText, runnable: Runnable) {
        loader.load { error(own) }
        loader.load { error(OfFunctionType()) }
        loader.load { error(block) }
        loader.load { error(suspending) }
        loader.load { error(both) }
        loader.load { error(runnable) }
        loader.load { error("text") }
        loader.load { error { "text" } }
        loader.load { error { text: String -> text } }
        loader.load { error { 1 } }
    }
}

class TakesNumbers(private val loader: ImageViewLoader) {
    fun error(number: Long) = Unit
    fun error(number: Double) = Unit
    fun error(byte: Byte) = Unit
    fun f(number: Int, short: Short, nullable: Long?) {
        loader.load { error(1) }
        loader.load { error(300) }
        loader.load { error(3_000_000_000) }
        loader.load { error(number) }
        loader.load { error(short) }
        loader.load { error(1.0f) }
        loader.load { error(1f + 1) }
        loader.load { error('c'.code) }
        loader.load { error(CONSTANT) }
        loader.load { error(CONSTANT + 1) }
        loader.load { error(1 shl 3) }
        loader.load { error(nullable!!) }
        loader.load { if (nullable != null) error(nullable) }
        loader.load { nullable?.let { error(it) } }
        loader.load { error(if (number > 1) 1 else 2) }
        loader.load { error(if (number > 1) 1 else "text") }
        loader.load(1) { error(it) }
        loader.load(1L) { error(it) }
        loader.load("text") { error(it) }
    }
}

const val CONSTANT = 1

class TakesNullable(private val loader: ImageViewLoader) {
    fun error(image: Image?) = Unit
    fun f(any: Any, maybe: Any?, throwable: Throwable, result: ErrorResult, results: SuccessResult) {
        loader.load { error(throwable) }
        loader.load { error(throwable.message!!) }
        loader.load { error(throwable.message ?: "none") }
        loader.load { error(result.throwable) }
        loader.load { error(result.image!!) }
        loader.load { error(results.image) }
        loader.load { error(result) }
        loader.load { error(null) }
        loader.load { any as Image; error(any) }
        loader.load { if (any !is Image) return@load; error(any) }
        loader.load { if (any !is Image) error(any) }
        loader.load { if (maybe is Image?) error(maybe!!) }
        loader.load { when (any) { is Image -> error(any); is String -> error(any) } }
        loader.load { require(any is Image); error(any) }
        loader.load { check(any is String); error(any) }
        loader.load { val image = any as? Image ?: return@load; error(image) }
        loader.load { val text = any as? String ?: return@load; error(text) }
        loader.load { var last = any; if (last is Image) { error(last) } }
        loader.load { val isImage = any is Image; if (isImage) error(any) }
        loader.load { if (any is String || any is Image) error(any) }
        loader.load { if (any is String && any.length > 1) error(any) }
    }
}

class Receivers(private val context: Context, private val handler: Handler) {
    fun f(target: Target, builder: ImageRequest.Builder, request: ImageRequest) {
        builder.target(object : Target {
            override fun onError(error: Image?) {
                error("the parameter is no function")
            }
            override fun onSuccess(result: Image) {
                error(result)
            }
        })
        builder.target(onStart = {}, onError = { error("not the image") }, onSuccess = { error(it) })
        builder.target(onError = { error -> error(error!!) })
        builder.listener(onError = { request, result -> error(result.throwable) })
        builder.listener(onError = { _, result -> throw result.throwable; error("dead") })
        builder.build().listener?.apply { error("a listener") }
        builder.apply { handler.post { error("posted") } }
        builder.apply { Thread { error("started") }.start() }
        builder.apply { object : View.OnClickListener { override fun onClick(v: View) { error("clicked") } } }
        builder.apply { View(context).setOnClickListener { error(it) } }
        builder.apply { target.apply { error("a target") } }
        request.newBuilder().apply { error(request.data) }
        request.newBuilder().apply { error(this) }
        request.newBuilder().apply { error(this@Receivers) }
        ImageRequest.Builder(request).apply { error(request) }
        ImageRequest.Builder(request).apply { error(request.error()!!) }
        ImageRequest.Builder(request).apply { error(request.error() ?: "none") }
        ImageRequest.Builder(request).apply { build().let { error(it) } }
        ImageView(context).let { view -> builder.apply { error(view.drawable) } }
        ImageView(context).let { view -> builder.apply { error(view.contentDescription) } }
    }
}
