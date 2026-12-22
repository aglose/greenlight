package test.pkg.containers

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.Alignment
import androidx.compose.runtime.Composable
import androidx.navigation.NavController
@Composable fun A1(n: NavController) { Box { n.getBackStackEntry("A") } }
@Composable fun A2(n: NavController) { Box(Modifier) { n.getBackStackEntry("A") } }
@Composable fun A3(n: NavController) { Box(contentAlignment = Alignment.Center) { n.getBackStackEntry("A") } }
@Composable fun A4(n: NavController) { Row { n.getBackStackEntry("A") } }
@Composable fun A5(n: NavController) { BoxWithConstraints { n.getBackStackEntry("A") } }
@Composable fun A6(n: NavController) { FlowRow { n.getBackStackEntry("A") } }
@Composable fun A7(n: NavController) { LazyColumn { item { n.getBackStackEntry("A") } } }
@Composable fun A8(n: NavController, l: List<String>) { LazyColumn { items(l) { n.getBackStackEntry("A") } } }
@Composable fun A9(n: NavController, l: List<String>) { LazyColumn { items(3) { n.getBackStackEntry("A") } } }
@Composable fun A10(n: NavController, l: List<String>) { LazyColumn { itemsIndexed(l) { i, x -> n.getBackStackEntry("A") } } }
