package test.shapes

import android.widget.ImageButton
import android.widget.ImageView
import androidx.annotation.Keep
import coil3.load
import coil3.request.ImageRequest

typealias Request = ImageRequest.Builder
typealias Block = ImageRequest.Builder.() -> Unit

class Configured(val name: String, block: ImageRequest.Builder.() -> Unit)

open class Base(block: Block)

class Derived : Base({ error("super constructor") })

object Single : Base(block = { error("super constructor of an object") })

enum class Kind(block: Block) {
    A({ error("enum entry") }),
    B({ error("enum entry") });
}

fun interface Configurer {
    fun configure(builder: ImageRequest.Builder)
}

fun request(block: Block) = Unit
fun many(vararg blocks: Block) = Unit
fun sam(configurer: Configurer) = Unit
fun make(url: () -> String): ImageRequest.Builder? = null
fun makeAll(url: () -> String): List<ImageRequest.Builder> = emptyList()
fun before(builder: ImageRequest.Builder, then: () -> Unit) = Unit
fun lazily(builder: Lazy<ImageRequest.Builder>, then: () -> Unit) = Unit
fun <T : ImageRequest.Builder> generic(builder: T, then: () -> Unit) = Unit
fun <T : ImageRequest.Builder> T.genericExtension(then: () -> Unit) = Unit
fun <T> same(builder: T, then: () -> Unit): T = builder
fun <T> T.sameExtension(then: () -> Unit): T = this
infix fun ImageView.loadInto(block: Block) = Unit
operator fun ImageView.plus(block: Block) = Unit
operator fun ImageView.get(block: Block) = Unit
operator fun ImageView.invoke(block: Block) = Unit
fun returning(): (Block) -> Unit = {}
val named: (Block) -> Unit = {}
val receiving: ImageView.(String) -> Unit = {}
val delegated by same(1) { error("delegate") }
fun ImageRequest.load(block: () -> Unit) = Unit
fun ImageButton.load(block: () -> Unit) = Unit
fun <V : ImageView> V.loadBounded(block: () -> Unit) = Unit

class Shapes(private val imageView: ImageView, private val button: ImageButton) {
    val lazyBuilder by lazy<ImageRequest.Builder> { error("lazy type argument") }

    fun shapes(url: String, builder: Request, flag: Boolean, block: Block, requests: List<ImageRequest.Builder>, byName: Map<String, ImageRequest.Builder>, views: List<ImageView>) {
        imageView.load(url) label@{ error("labeled") }
        imageView.load(url, builder = label@{ error("labeled") })
        imageView.load(url) @Keep { error("annotated") }
        imageView.load(url, builder = @Keep { error("annotated") })
        imageView.load(url, builder = ({ error("parentheses") }))
        imageView.load(url, builder = (({ error("parentheses") })))
        imageView.load(url, builder = fun ImageRequest.Builder.() { error("anonymous function") })
        imageView.load(url, builder = if (flag) { { error("branch") } } else { {} })
        imageView.load(url, builder = block ?: { error("elvis") })
        imageView.load(url, builder = { error("cast") } as Block)
        Configured("x") { error("constructor") }
        Configured("x", { error("constructor") })
        request { error("function") }
        many({ error("vararg") }, { error("vararg") })
        many(*arrayOf<Block>({ error("array") }))
        sam { error("sam parameter") }
        sam(Configurer { error("sam constructor") })
        Configurer { error("sam constructor") }
        make { error("returns a builder") }
        makeAll { error("returns builders") }
        before(builder) { error("builder is another parameter") }
        lazily(lazy { builder }) { error("builder is a type argument") }
        generic(builder) { error("bounded") }
        builder.genericExtension { error("bounded receiver") }
        same(builder) { error("type parameter") }
        builder.sameExtension { error("type parameter") }
        imageView loadInto { error("infix") }
        imageView + { error("operator") }
        imageView[{ error("index") }]
        imageView { error("invoke") }
        named { error("function value") }
        named.invoke { error("function value") }
        returning()({ error("returned function") })
        requests.forEach { error("receiver holds builders") }
        byName.forEach { error("receiver holds builders") }
        byName.forEach { (_, _) -> error("receiver holds builders") }
        requests.map { error("receiver holds builders") }
        requests.first().apply { error("element") }
        requests[0].apply { error("element") }
        for (r in requests) r.apply { error("loop variable") }
        requests.forEach { it.apply { error("it") } }
        arrayOf(builder).forEach { error("array") }
        listOf(builder).forEach { error("inferred") }
        listOf(1 to builder).forEach { error("inferred") }
        flag.let { builder }.apply { error("lambda result") }
        views.forEach { it.load(url) { error("it") } }
        button.load(url) { error("ImageButton") }
        button.load { error("ImageButton") }
        button.loadBounded { error("not called load") }
        builder.build().load { error("ImageRequest") }
        views.load { error("views") }
        synchronized(this) { error("synchronized") }
        imageView.load(url) { synchronized(this) { error("synchronized") } }
        imageView.load(url) { if (flag) { error("block") } else { error("block") } }
        imageView.load(url) { try { error("try") } catch (e: Exception) { error("catch") } finally { error("finally") } }
        imageView.load(url) { size(1).also { "${error("template")}" } }
    }

    fun List<ImageView>.load(block: () -> Unit) = Unit

    fun default(block: Block = { error("default value") }) = Unit

    fun assigned(): Block {
        var b: Block = { error("variable") }
        b = { error("assignment") }
        return { error("returned") }
    }
}
