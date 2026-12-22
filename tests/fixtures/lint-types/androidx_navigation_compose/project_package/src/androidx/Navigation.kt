package androidx.navigation

fun NavController.getBackStackEntry(route: String, inclusive: Boolean): NavBackStackEntry = getBackStackEntry(route)

fun composable(route: String) {}

interface Controllers {
    fun getBackStackEntry(route: String): NavBackStackEntry
}

private fun getBackStackEntry(route: Int) {}

fun runtime() = getBackStackEntry(1)
