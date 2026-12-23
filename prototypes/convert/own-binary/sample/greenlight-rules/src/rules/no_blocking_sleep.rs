use greenlight::api::psi::kotlin::*;
use greenlight::api::psi::prelude::*;

/// Reports `Thread.sleep(...)`. Runs on the whole qualified expression.
pub struct NoBlockingSleep;
impl NoBlockingSleep {
    pub fn new(_config: &Config) -> Self {
        NoBlockingSleep
    }
}
impl DetektRule for NoBlockingSleep {
    fn visit_dot_qualified_expression(&mut self, cx: &mut Cx, expression: KtDotQualifiedExpression) {
        self.super_visit_dot_qualified_expression(cx, expression);
        let receiver = expression.receiver_expression().text();
        let selector = expression.selector_expression().map(|it| it.text()).or_empty();
        if receiver == "Thread" && selector.starts_with("sleep(") {
            cx.report(Finding::new(Entity::from(expression), "Thread.sleep blocks the thread."));
        }
    }
}
