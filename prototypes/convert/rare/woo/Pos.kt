package com.woocommerce.android.ui.woopos.home

import androidx.compose.material3.Button
import androidx.compose.material3.Text

fun a() {
    Text("a")
    Button(onClick = {}) { Text(text = "b") }
    androidx.compose.material3.Text("c")
    androidx.compose.material3.Button(onClick = {}) { }
    WooPosText("d")
    RoundedCornerShape(8.dp)
    RoundedCornerShape(8.dp, 4.dp)
    RoundedCornerShape(size = 12.dp)
    RoundedCornerShape(WooPosCornerRadius.Medium.value)
    RoundedCornerShape(topStart = 1.5.dp, x)
    Card(containerColor = Color.Red, contentColor = Color(0xFF00FF00), tint = WooPosColors.x)
    Card(containerColor = MaterialTheme.colorScheme.primary, borderColor = WooPosTheme.colors.x, background = color)
    Card(shadowColor = Color.Unspecified, name = Color.Red, disabledContentColor = Color.Blue.copy(alpha = 1f))
    Modifier.padding(8.dp).size(4.dp).shadow(elevation = 3.dp)
}
