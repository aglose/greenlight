use greenlight::api::psi::prelude::*;

/// Reports `runCatching { }`, which swallows `CancellationException`.
pub struct NoRunCatching;
impl NoRunCatching {
    pub fn new(_config: &Config) -> Self {
        NoRunCatching
    }
}
impl DetektRule for NoRunCatching {
    fn visit_call_expression(&mut self, cx: &mut Cx, expression: KtCallExpression) {
        self.super_visit_call_expression(cx, expression);
        if expression.callee_expression().map(|it| it.text()) == Some("runCatching") {
            cx.report(Finding::new(Entity::from(expression), "Use a call that rethrows cancellation instead of runCatching."));
        }
    }
}
