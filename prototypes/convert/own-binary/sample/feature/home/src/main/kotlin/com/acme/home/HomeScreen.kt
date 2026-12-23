package com.acme.home

import androidx.compose.runtime.Composable

@Composable
fun HomeScreen(onOpen: (String) -> Unit) {
    onOpen("route:detail/itemId")
}
