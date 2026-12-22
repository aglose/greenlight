package test.smartcasts

import android.content.Context
import android.widget.ImageView
import coil3.Image
import coil3.load
import coil3.request.ImageRequest
import others.Tool
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

class Holder(val value: Any, val next: Holder?, var changing: Any)

@OptIn(ExperimentalContracts::class)
fun isImage(value: Any): Boolean {
    contract { returns(true) implies (value is Image) }
    return value is Image
}

@OptIn(ExperimentalContracts::class)
fun Any.checkImage() {
    contract { returns() implies (this@checkImage is Image) }
    if (this !is Image) throw IllegalArgumentException()
}

sealed interface State {
    class Ready(val image: Image) : State
    class Failed(val message: String) : State
}

class SmartCasts(private val view: ImageView, private val value: Any) {
    private val state: State = State.Failed("")

    fun case1(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (holder.value is Image) error(holder.value) } }
    fun case2(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (holder.next?.value is Image) error(holder.next.value) } }
    fun case3(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (holder.changing is Image) error(holder.changing) } }
    fun case4(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (value is Image) error(value) } }
    fun case5(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (value is Image) error(this@SmartCasts.value) } }
    fun case6(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (this@SmartCasts.value is Image) error(value) } }
    fun case7(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (this@SmartCasts.value is Image) error(this@SmartCasts.value) } }
    fun case8(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if ((any is Image).not()) return@load; error(any) } }
    fun case9(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (!(any !is Image)) error(any) } }
    fun case10(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { when (any is Image) { true -> error(any); false -> error(any) } } }
    fun case11(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { when { any !is Image -> error(any); else -> error(any) } } }
    fun case12(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (isImage(any)) error(any) } }
    fun case13(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { any.checkImage(); error(any) } }
    fun case14(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (any == image) error(any) } }
    fun case15(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (any === image) error(any) } }
    fun case16(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { require(isImage(any)); error(any) } }
    fun case17(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (any is Image && true) error(any) } }
    fun case18(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if ((any is Image) == true) error(any) } }
    fun case19(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { while (any !is Image) { }; error(any) } }
    fun case20(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val copy = any; if (copy is Image) error(any) } }
    fun case21(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val copy = any; if (any is Image) error(copy) } }
    fun case22(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { var text: Any = "text"; text = image; error(text) } }
    fun case23(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { var text: Any = image; text = "text"; error(text) } }
    fun case24(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val text: Any = image; error(text) } }
    fun case25(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { any as? Image ?: return@load; error(any) } }
    fun case26(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { try { any as Image } catch (e: Exception) { return@load }; error(any) } }
    fun case27(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { any.let { it as Image; error(it) } } }
    fun case28(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { any.apply { this as Image; error(this) } } }
    fun case29(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { any.apply { if (this is Image) error(this) } } }
    fun case30(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { any.apply { if (this is Image) error(this@apply) } } }
    fun case31(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (maybe is Image?) { maybe ?: return@load; error(maybe) } } }
    fun case32(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val last = holder.value; if (last !is Image) return@load; error(last) } }
    fun case33(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val last = holder.value as? Image; if (last != null) error(holder.value) } }
    fun case34(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val last = holder.value as? Image; if (last != null) error(last) } }
    fun case35(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { val isImage = any is Image && true; if (isImage) error(any) } }
    fun case36(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { if (state is State.Ready) error(state.image) else error("state") } }
    fun case37(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { when (val s = state) { is State.Ready -> error(s.image); is State.Failed -> error(s.message) } } }
    fun case38(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { (any as Image).let { error(any) } } }
    fun case39(any: Any, holder: Holder, image: Image, maybe: Any?) { view.load(1) { (any as Image).size; error(any) } }
    fun case40(any: Any, holder: Holder, image: Image, maybe: Any?) { any as Image; view.load(1) { error(any) } }

    fun case41(any: Any, holder: Holder, text: String) { with(holder.value) { if (holder.value is Tool) view.load(1) { error("a value that is a tool") } } }
    fun case42(any: Any, holder: Holder, text: String) { with(any) { if (any is Tool) view.load(1) { error("a value that is a tool") } } }
    fun case43(any: Any, holder: Holder, text: String) { any.run { if (this@run is Tool) view.load(1) { error("the tool's") } } }
    fun case44(any: Any, holder: Holder, text: String) { any.run { this as Tool; view.load(1) { error("the tool's") } } }
    fun case45(any: Any, holder: Holder, text: String) { any.run { (this as? Tool) ?: return; view.load(1) { error("the tool's") } } }
    fun case46(any: Any, holder: Holder, text: String) { if (any is Tool) any.run { view.load(1) { error("the tool's") } } }
    fun case47(any: Any, holder: Holder, text: String) { if (any is Tool) with(any) { view.load(1) { error("the tool's") } } }
    fun case48(any: Any, holder: Holder, text: String) { if (holder.value is Tool) holder.value.run { view.load(1) { error("the tool's") } } }
    fun case49(any: Any, holder: Holder, text: String) { if (holder.value is Tool) with(holder.value) { view.load(1) { error("the tool's") } } }
    fun case50(any: Any, holder: Holder, text: String) { any.checkTool(); any.run { view.load(1) { error("the tool's") } } }
    fun case51(any: Any, holder: Holder, text: String) { any.checkTool(); with(any) { view.load(1) { error("the tool's") } } }

    fun case52(any: Any, holder: Holder) { if (any is ImageRequest) any.apply { error("no builder") } }
    fun case53(any: Any, holder: Holder) { if (holder.value is ImageRequest.Builder) holder.value.apply { error("a builder") } }
    fun case54(any: Any, holder: Holder) { if (holder.value is ImageRequest.Builder) holder.value.also { error("a builder") } }
    fun case55(any: Any, holder: Holder) { if (holder.changing is ImageRequest.Builder) holder.changing.apply { error("changing") } }
    fun case56(any: Any, holder: Holder) { any.run { if (this is ImageRequest.Builder) apply { error("a builder") } } }
    fun case57(any: Any, holder: Holder) { any.run { if (this is ImageRequest.Builder) also { error("a builder") } } }
}

@OptIn(ExperimentalContracts::class)
fun Any.checkTool() {
    contract { returns() implies (this@checkTool is Tool) }
    if (this !is Tool) throw IllegalArgumentException()
}

class Custom(context: Context) : ImageView(context) {
    fun load(block: () -> Unit) = Unit
    fun error(message: String) = Unit
}

class Pictures(val view: ImageView, val any: Any, val loader: Loading)

open class Loading {
    open fun load(block: () -> Unit) = Unit
}

class ImageViewLoading : Loading() {
    fun load(block: () -> Unit, more: Int = 1) = Unit
    fun fetch(block: () -> Unit) = Unit
}

class CallCasts {
    private fun find(any: Any): Any = any
    fun result(view: ImageView, any: Any) { find(any) as Image; view.load(1) { error(any) } }
    fun checkedResult(view: ImageView, any: Any) { if (any.let { it } is Image) view.load(1) { error(any) } }
    fun kept(view: ImageView, any: Any) { val found = find(any) as Image; view.load(1) { error(found) } }
    fun subject(view: ImageView, any: Any) { when (val found = find(any)) { is Image -> view.load(1) { error(found) }; else -> view.load(1) { error(any) } } }
    fun chain(p: Pictures) { (p.view.parent as Tool).fine(); p.view.load(1) { error("text") } }
    fun inside(view: ImageView, any: Any) { find(any).run { this as Image; view.load(1) { error(this) } } }
    fun receiver(any: Any) { (find(any) as ImageView).load(1) { error("text") } }
    fun operand(view: ImageView, any: Any) { view.load(1) { error((find(any) as? Image) ?: any) } }
}

class ReceiverCasts {
    fun chain(p: Pictures) { if (p.view is Custom) p.view.load(1) { error("text") } }
    fun plain(view: ImageView) { if (view is Custom) view.load(1) { error("text") } }
    fun member(view: ImageView) { if (view is Custom) view.load { error("text") } }
    fun chainedMember(p: Pictures) { if (p.view is Custom) p.view.load { error("text") } }
    fun chainedAny(p: Pictures) { if (p.any is ImageView) p.any.load(1) { error("text") } }
    fun implicit(view: ImageView) = view.run { if (this is Custom) load(1) { error("text") } }
    fun implicitNumber(view: ImageView) = view.run { if (this is Custom) load(1) { error(1) } }
    fun loading(p: Pictures) { if (p.loader is ImageViewLoading) p.loader.load { error("text") } }
    fun fetching(p: Pictures) { if (p.loader is ImageViewLoading) p.loader.fetch { error("text") } }
    fun unrelated(view: ImageView, item: Any) { if (item is String) view.load(1) { error("text") } }
    fun unrelatedInterface(view: ImageView, item: Any) { if (item is Runnable) view.load(1) { error("text") } }
    fun unrelatedResource(view: ImageView, item: Any, resource: Int) { if (item is Runnable) view.load(1) { error(resource) } }
    fun assigned(view: ImageView) { var other: ImageView = view; other = Custom(view.context); other.load(1) { error("text") } }
    fun initialized(view: ImageView) { var other: ImageView = Custom(view.context); other.load(1) { error("text") } }
    fun initializedValue(image: Image, view: ImageView) { var other: Any = image; view.load(1) { error(other) } }
    fun initializedInside(image: Image, view: ImageView) { view.load(1) { var other: Any = image; error(other) } }
    fun nullable(view: ImageView, any: Any?) { view.load(1) { any!!; error(any) } }
    fun wrapped(view: ImageView, p: Pictures) { view.load(1) { if (p.any is Image) error(p.any ?: "none") } }
    fun branches(view: ImageView, p: Pictures) { view.load(1) { if (p.any is Image) error(if (p.view.isShown) p.any else p.any) } }
    fun boxed(view: ImageView, p: Pictures) { view.load(1) { if (p.any is Image) error(p.any.let { it }) } }
    fun applied(view: ImageView, p: Pictures) { view.load(1) { if (p.any is Image) p.any.let { error(it) } } }
    fun copied(view: ImageView, p: Pictures) { view.load(1) { if (p.any is Image) { val image = p.any; error(image) } } }
}
