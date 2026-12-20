package fixtures.unboundednestedlazylayout

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

// Bounded height is safe.
@Composable
fun Bounded() {
    Column(Modifier.verticalScroll(rememberScrollState())) {
        LazyColumn(Modifier.height(200.dp)) {}
    }
}

// Opposite scroll axis (LazyRow inside verticalScroll) is safe!
@Composable
fun CrossAxis() {
    Column(Modifier.verticalScroll(rememberScrollState())) {
        LazyRow {}
    }
}

// Modifier from parameter may carry a height bound — stay silent.
@Composable
fun ParamModifier(childModifier: Modifier) {
    Column(Modifier.verticalScroll(rememberScrollState())) {
        LazyColumn(childModifier) {}
    }
}
