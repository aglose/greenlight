@file:Suppress("ComposableNavGraphInComposeScope")
package test.pkg.format

import android.annotation.SuppressLint
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

@Composable
fun NavGraphBuilder.Format(controller: NavController?, `my entry`: NavBackStackEntry) {
    navigation("a", "b") { }
    val é = "ünï😀"; controller!!.getBackStackEntry("a")
    /* 😀 */ composable("b") { }
	composable("tab") { }
    controller
        ?.getBackStackEntry(
            "c"
        )
    controller
        // comment
        ?.
        getBackStackEntry("d")
    controller . /* x */ getBackStackEntry /* y */ ("e")
    controller.getBackStackEntry<String>("f")
    this . composable ( "g" ) { }
    composable(route = "h", content = { })
    composable(content = { }, route = "i")
    composable(content = { }, arguments = emptyList(), route = "j")
    remember(`my entry`) { controller.getBackStackEntry("k") }
    remember (
        key1 = "é😀",
    ) { controller.getBackStackEntry("l") }
    // composable("comment") { }
    val s = """
        composable("string") { }
        ${controller.getBackStackEntry("m").id}
    """
    val t = "${"${controller.getBackStackEntry("n").id}"}"
    controller.getBackStackEntry("o").also { composable("p") { } }.id
    controller.getBackStackEntry("q"); controller.getBackStackEntry("r")
    controller.getBackStackEntry(controller.getBackStackEntry("s").id)
    (controller).getBackStackEntry("t")
    (composable("u") { })
}

@SuppressLint("UnrememberedGetBackStackEntry")
class Suppressed(val controller: NavController) {
    @Composable fun A() { controller.getBackStackEntry("a") }
}

@Suppress("all")
@Composable fun All(controller: NavController) { controller.getBackStackEntry("a") }

@SuppressLint("all")
@Composable fun All2(controller: NavController) { controller.getBackStackEntry("a") }

@Composable fun Comments(controller: NavController, entry: NavBackStackEntry) {
    //noinspection UnrememberedGetBackStackEntry
    controller
        .getBackStackEntry("a")
    controller
        //noinspection UnrememberedGetBackStackEntry
        .getBackStackEntry("b")
    //noinspection AllBad,UnrememberedGetBackStackEntry
    val x = remember { controller.getBackStackEntry("c") }
    //noinspection UnrememberedGetBackStackEntry
    val y = remember {
        controller.getBackStackEntry("d")
    }
    // noinspection UnrememberedGetBackStackEntry
    controller.getBackStackEntry("e")
    //noinspection UnrememberedGetBackStackEntry

    controller.getBackStackEntry("f")
    controller.getBackStackEntry("g") //noinspection UnrememberedGetBackStackEntry
    controller.getBackStackEntry("h")
    @Suppress("UnrememberedGetBackStackEntry") remember { controller.getBackStackEntry("i") }
    remember @Suppress("UnrememberedGetBackStackEntry") { controller.getBackStackEntry("j") }
    @Suppress("AndroidLintUnrememberedGetBackStackEntry") controller.getBackStackEntry("k")
    @Suppress("UnrememberedGetBackStackEntry", "x") val z: NavBackStackEntry
    z = controller.getBackStackEntry("l")
}

fun NavController.wrap(block: @Composable (NavController) -> Unit) = block

@Composable fun Chain(controller: NavController) {
    controller.wrap { it.getBackStackEntry("a") }
    controller.wrap { c -> c.getBackStackEntry("b") }
    controller.wrap { c: NavController -> c.getBackStackEntry("c") }
    controller.wrap(block = { _ -> controller.getBackStackEntry("d") })
    controller.let(fun(c: NavController) { c.getBackStackEntry("e") })
    controller.let { c -> c }.getBackStackEntry("f")
    controller.graph.route?.let(controller::getBackStackEntry)
    controller.graph.route?.let { controller.getBackStackEntry(it) }
}
