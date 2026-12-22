package test.functions

import android.view.View
import android.widget.ImageButton
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import coil3.request.ImageRequest.Builder
import missing.Missing
import test.functions.ImageViewObject.load as loadFromObject
import test.functions.imageViewLoad as load

typealias Setup = Builder.() -> Unit

@JvmInline
value class Size(val value: Int)

object ImageViewObject {
    fun load(block: () -> Unit) = Unit
}

class ImageViewCompanion {
    companion object {
        fun load(block: () -> Unit) = Unit
    }
}

class ImageRequestOf {
    class Holder(block: () -> Unit)
}

open class Own {
    class ImageRequest {
        class Builder(block: () -> Unit)
    }

    fun member(block: Setup) = Unit
    protected fun protectedMember(block: Setup) = Unit
    private fun privateMember(block: Setup) = Unit
    internal fun internalMember(block: Setup) = Unit
    open fun String.extension(block: Setup) = Unit
    operator fun invoke(block: Setup) = Unit
    infix fun infixMember(block: Setup) = Unit

    fun calls() {
        member { error("member") }
        protectedMember { error("protected") }
        privateMember { error("private") }
        internalMember { error("internal") }
        "".extension { error("member extension") }
        this { error("invoke") }
        invoke { error("invoke") }
        infixMember { error("infix function called as another") }
        this infixMember { error("infix") }
    }
}

fun imageViewLoad(view: ImageView, block: () -> Unit) = Unit
fun ImageView.loadAs(block: () -> Unit) = Unit
suspend fun suspending(block: Setup) = Unit
suspend fun suspendingLambda(block: suspend Builder.() -> Unit) = Unit
suspend fun suspendingResult(block: () -> Unit): Builder? = null
fun suspendLambda(block: suspend Builder.() -> Unit) = Unit
inline fun inlined(block: Setup) = Unit
inline fun crossinlined(crossinline block: Setup) = Unit
inline fun <reified T> reified(block: Setup) = Unit
inline fun <reified T> T.reifiedExtension(block: () -> Unit) = Unit
fun sized(size: Size, block: Setup) = Unit
fun sizedResult(size: Size, block: () -> Unit): Builder? = null
fun result(size: Size, block: Builder.() -> Size) = Unit
@JvmSynthetic fun synthetic(block: Setup) = Unit
@JvmName("other") fun renamed(block: Setup) = Unit
@Deprecated("", level = DeprecationLevel.HIDDEN) fun hidden(block: Setup) = Unit
private fun privately(block: Setup) = Unit
internal fun internally(block: Setup) = Unit
tailrec fun recursive(block: Setup): Unit = Unit
fun nullable(block: Setup?) = Unit
fun defaults(size: Int = 1, block: Setup = {}) = Unit
fun lastOther(block: Setup, size: Int = 1) = Unit
fun missing(missing: Missing, block: Setup) = Unit
fun missingArgument(block: Builder.(Missing) -> Unit) = Unit
fun missingResult(block: Setup): Missing = TODO()
fun <T> variable(value: T, block: T.() -> Unit) = Unit
fun <T> List<T>.elements(block: T.() -> Unit) = Unit
fun <T> holder(value: Map<String, T>, block: () -> Unit) = Unit
fun inferredResult(builder: Builder, block: () -> Unit) = builder.data(1)
fun inferredNothing(block: () -> Unit) = 1
fun <B : Builder?> bound(block: (B) -> Unit) = Unit
fun star(builders: List<*>, block: () -> Unit) = Unit
fun array(builders: Array<Builder>, block: () -> Unit) = Unit
fun varargs(vararg builders: Builder, block: () -> Unit) = Unit
fun nestedFunction(block: () -> Builder) = Unit
fun nestedParameter(block: ((Builder) -> Unit) -> Unit) = Unit
fun request(request: ImageRequest, block: () -> Unit) = Unit
val property: (Setup) -> Unit = {}
val propertyResult: (() -> Unit) -> Builder? = { null }
val withReceiver: Builder.(() -> Unit) -> Unit = {}
val viewReceiver: ImageView.(() -> Unit) -> Unit = {}
val Builder.extensionProperty: (() -> Unit) -> Unit get() = {}
lateinit var late: (Setup) -> Unit
val callback: ((Setup) -> Unit)? = null

class Scope {
    val load: ImageView.(() -> Unit) -> Unit = {}
    fun String.load(block: () -> Unit) = Unit
}

class ImageViewScope {
    fun String.load(block: () -> Unit) = Unit
    fun String.other(block: Setup) = Unit
    val load: (() -> Unit) -> Unit = {}
}

class Functions(private val view: ImageView, private val builder: Builder, private val own: Own) {
    suspend fun functions(any: Any, map: Map<String, Builder>, missing: Missing) {
        ImageViewObject.load { error("object") }
        ImageViewCompanion.load { error("companion") }
        ImageViewCompanion.Companion.load { error("companion") }
        loadFromObject { error("imported from an object") }
        load(view) { error("alias of a function") }
        ImageRequestOf.Holder { error("constructor") }
        Own.ImageRequest.Builder { error("constructor of a class called so") }
        view.loadAs { error("not load") }
        suspending { error("suspend") }
        suspendingLambda { error("suspend") }
        suspendingResult { error("suspend") }
        suspendLambda { error("suspend") }
        inlined { error("inline") }
        crossinlined { error("inline") }
        reified<Int> { error("reified") }
        builder.reifiedExtension { error("reified") }
        sized(Size(1)) { error("value class") }
        sizedResult(Size(1)) { error("value class") }
        result(Size(1)) { error("value class") }
        synthetic { error("synthetic") }
        renamed { error("renamed") }
        privately { error("private") }
        internally { error("internal") }
        recursive { error("tailrec") }
        nullable { error("nullable") }
        defaults { error("defaults") }
        defaults(1) { error("defaults") }
        defaults(block = { error("defaults") })
        lastOther({ error("not last") })
        lastOther(block = { error("not last") }, size = 2)
        missing(missing) { error("an unresolved parameter type") }
        missingArgument { error("an unresolved type argument") }
        missingResult { error("an unresolved result") }
        variable(builder) { error("type parameter") }
        variable(1) { error("type parameter") }
        listOf(builder).elements { error("type parameter") }
        holder(map) { error("type parameter") }
        inferredResult(builder) { error("inferred result") }
        inferredNothing { error("inferred result") }
        bound<Builder> { error("type argument") }
        star(listOf(builder)) { error("star") }
        array(arrayOf(builder)) { error("array") }
        varargs(builder) { error("vararg") }
        nestedFunction { error("in a function type") }
        nestedParameter { error("in a function type") }
        request(builder.build()) { error("a request") }
        property { error("property") }
        property.invoke { error("property") }
        propertyResult { error("property result") }
        builder.withReceiver { error("property with a receiver") }
        withReceiver(builder) { error("property with a receiver") }
        builder.extensionProperty { error("extension property") }
        view.viewReceiver { error("property with a receiver") }
        late { error("lateinit") }
        callback?.invoke { error("nullable property") }
        own { error("invoke") }
        own.member { error("member") }
        own.invoke { error("invoke") }
        with(own) { "".extension { error("member extension") } }
        with(Scope()) { view.load { error("a property called load") } }
        with(Scope()) { "".load { error("a member extension") } }
        with(ImageViewScope()) { "".load { error("a member extension") } }
        with(ImageViewScope()) { "".other { error("a member extension") } }
        ImageViewScope().load { error("a property called load") }
        fun local(block: Setup) = Unit
        fun localResult(block: () -> Unit): Builder = builder
        fun ImageView.load(block: () -> Unit) = Unit
        local { error("local function") }
        localResult { error("local function") }
        view.load { error("local extension") }
        val localValue: (Setup) -> Unit = {}
        localValue { error("local value") }
        class LocalClass(block: Setup) {
            fun member(block: Setup) = Unit
        }
        LocalClass { error("local class") }.member { error("local class") }
        val anonymous = object {
            fun member(block: Setup) = Unit
        }
        anonymous.member { error("anonymous class") }
    }

    fun smartCasts(any: Any, view: View, image: ImageView, holder: Holder) {
        if (image is ImageButton) image.load { error("narrowed, extension on View") }
        if (image is ImageButton) image.apply { error("narrowed, not load") }
        if (image is ImageButton) image.load(1) { error("narrowed") }
        if (holder.view is ImageButton) holder.view.load { error("narrowed member") }
        if (holder.view is ImageButton) holder.view.show { error("narrowed member") }
        if (holder is ImageViewHolder) holder.load { error("member of the supertype") }
        if (holder is ImageViewHolder) holder.loadOwn { error("member of the subtype") }
        if (holder is ImageViewHolder) holder.load { load { error("narrowed argument") } }
        if (view is ImageView && any is Builder) view.load(1) { any.let { error("both") } }
        when (any) {
            is Builder -> any.let { error("when") }
            is ImageView -> any.load { error("when") }
            is ImageButton, is Holder -> any.let { error("when") }
        }
        (any as? Builder)?.let { error("safe cast") }
        val same = any as Builder
        same.let { error("cast local") }
        any.let { error("after the cast") }
    }

    fun View.load(block: () -> Unit) = Unit
    fun View.show(block: () -> Unit) = Unit

    fun ImageView.implicitly() {
        if (this is ImageButton) load { error("narrowed this") }
        if (this is ImageButton) load(1) { error("narrowed this") }
        load { error("this") }
    }
}

open class Holder(val view: ImageView) {
    fun load(block: () -> Unit) = Unit
}

class ImageViewHolder(view: ImageView) : Holder(view) {
    fun loadOwn(block: () -> Unit): Builder? = null
}
