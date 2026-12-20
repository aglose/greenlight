package fixtures.unstablecomposelambdacapture

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember

@Composable
fun GoodSubmitButton(onClick: () -> Unit) {}

@Composable
fun GoodForm(raw: List<String>, submit: (List<String>) -> Unit) {
    val valid = remember(raw) { raw.filter { it.isNotBlank() } }
    GoodSubmitButton(onClick = { submit(valid) })
    // Capturing parameter directly (same identity) is silent under Strong Skipping.
    GoodSubmitButton(onClick = { submit(raw) })
}
