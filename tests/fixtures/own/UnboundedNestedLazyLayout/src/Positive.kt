package fixtures.unboundednestedlazylayout

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun VerticalCrash() {
    Column(Modifier.verticalScroll(rememberScrollState())) {
        LazyColumn {}
    }
}

@Composable
fun HorizontalCrash() {
    Row(Modifier.horizontalScroll(rememberScrollState())) {
        LazyRow {}
    }
}

@Composable
fun NestedLazyCrash() {
    LazyColumn {
        item {
            LazyColumn {}
        }
    }
}
