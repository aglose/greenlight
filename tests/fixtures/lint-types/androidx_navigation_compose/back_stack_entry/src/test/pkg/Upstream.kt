package test.pkg

import androidx.compose.runtime.*
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController

val unremembered = @Composable { controller: NavController ->
    controller.getBackStackEntry("test")
}

val unremembered2: @Composable (NavController) -> Unit = {
    it.getBackStackEntry("test")
}

@Composable
fun LambdaParameter(content: @Composable () -> Unit) {}

@Composable
fun NotRemembered(controller: NavController) {
    controller.getBackStackEntry("test")
    LambdaParameter(content = {
        controller.getBackStackEntry("test")
    })
    LambdaParameter {
        controller.getBackStackEntry("test")
    }
    val localObject = object {
        val entry = controller.getBackStackEntry("test")
        fun member() = controller.getBackStackEntry("test")
    }
    class Foo {
        val entry = controller.getBackStackEntry("test")
    }
}

fun notRemembered(controller: NavController) {
    controller.getBackStackEntry("test")
    val localLambda1 = @Composable {
        controller.getBackStackEntry("test")
    }
    val localLambda2: @Composable () -> Unit = {
        controller.getBackStackEntry("test")
    }
    val localLambda3 = {
        controller.getBackStackEntry("test")
    }
    val localObject = object {
        val entry = controller.getBackStackEntry("test")
    }
}

@Composable
fun WithoutKey(controller: NavController) {
    val entry = remember { controller.getBackStackEntry("test") }
    LambdaParameter(content = {
        val entry = remember { controller.getBackStackEntry("test") }
    })
    LambdaParameter {
        val entry = remember { controller.getBackStackEntry("test") }
    }
}

fun withoutKey(controller: NavController) {
    val localLambda1 = @Composable {
        val entry = remember { controller.getBackStackEntry("test") }
    }
    val localLambda2: @Composable () -> Unit = {
        val entry = remember { controller.getBackStackEntry("test") }
    }
}

@Composable
fun WithKey(controller: NavController, key: NavBackStackEntry) {
    val entry = remember(key) { controller.getBackStackEntry("test") }
    LambdaParameter(content = {
        val entry = remember(key) { controller.getBackStackEntry("test") }
    })
    LambdaParameter {
        val entry = remember(key) { controller.getBackStackEntry("test") }
    }
}
