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

// LaunchedEffect is @NonRestartableComposable (not a skippable UI child).
@Composable
fun EffectCapture(raw: List<String>) {
    val valid = raw.filter { it.isNotBlank() }
    androidx.compose.runtime.LaunchedEffect(Unit) {
        println(valid)
    }
}
