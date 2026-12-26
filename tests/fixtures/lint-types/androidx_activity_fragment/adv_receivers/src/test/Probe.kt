package test

import androidx.fragment.app.Fragment as Pane
class Local { fun getContext(): Any? = null }
fun check(pane: Pane, other: Local) {
    pane.context!!
    other.getContext()!!
    pane.requireContext()
    pane.activity ?: return
}
@Suppress("UseRequireInsteadOfGet")
fun hidden(pane: Pane) = pane.context!!
