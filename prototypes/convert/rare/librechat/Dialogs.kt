package a

fun a() {
    AdaptiveAlertDialog(onDismissRequest = {}, text = { Column(Modifier.verticalScroll(rememberScrollState())) { } })
    AdaptiveAlertDialog(text = { Column(Modifier.heightIn(max = 200.dp).verticalScroll(state)) { } })
    AdaptiveAlertDialog(text = { Column(Modifier.verticalScroll(state).heightIn(max = 200.dp)) { } })
    AdaptiveAlertDialog(scrollableText = false, text = { LazyColumn { } })
    AdaptiveAlertDialog(scrollableText = true, text = { LazyColumn { } })
    AdaptiveAlertDialog(scrollableText = scrolls, text = { LazyColumn { } })
    AdaptiveAlertDialog(text = { LazyColumn { } })
    AdaptiveAlertDialog(text = { LazyColumn(state) { } })
    AdaptiveAlertDialog(text = { LazyColumn(modifier = Modifier.height(100.dp)) { } })
    AdaptiveAlertDialog(text = { LazyVerticalGrid(Modifier.heightIn(max = 20.dp)) { } })
    AdaptiveAlertDialog(text = { LazyVerticalGrid(columns = x, content = { }) })
    AdaptiveAlertDialog(text = { Row { Text("a", Modifier.weight(1f)) } })
    AdaptiveAlertDialog(text = { Column { Text("a", Modifier.weight(1f)) } })
    AdaptiveAlertDialog(text = { Text("a", Modifier.weight(1f)) })
    AdaptiveAlertDialog(text = { Box { Row { Box { Spacer(Modifier.weight(1f)) } } } })
    AdaptiveAlertDialog(text = { verticalScroll(state) })
    AdaptiveAlertDialog(text = body)
    AdaptiveAlertDialog(title = { LazyColumn { } })
}
