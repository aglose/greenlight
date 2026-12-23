use greenlight::api::psi::prelude::*;

/// Hand-finished: source mode refuses the Kotlin (`MatchResult.groupValues`).
/// Reports `route:` strings whose argument name is not lower case.
pub struct RouteFormat;
impl RouteFormat {
    pub fn new(_config: &Config) -> Self {
        RouteFormat
    }
}
/// `Regex("route:([a-z]+)/([A-Za-z]+)").find(text)?.groupValues[2]`
fn argument(text: &str) -> Option<&str> {
    text.match_indices("route:").find_map(|(i, m)| {
        let rest = &text[i + m.len()..];
        let slash = rest.find(|c: char| !c.is_ascii_lowercase())?;
        let name = rest[slash..].strip_prefix('/').filter(|_| slash > 0)?;
        let end = name.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(name.len());
        (end > 0).then(|| &name[..end])
    })
}
impl DetektRule for RouteFormat {
    fn visit_string_template_expression(&mut self, cx: &mut Cx, expression: KtStringTemplateExpression) {
        self.super_visit_string_template_expression(cx, expression);
        let Some(argument) = argument(expression.text()) else { return };
        if argument != argument.to_lowercase() {
            cx.report(Finding::new(Entity::from(expression), format!("Route argument {argument} must be lower case.")));
        }
    }
}
