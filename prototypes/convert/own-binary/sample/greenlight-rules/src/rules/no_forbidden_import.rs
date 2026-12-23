use greenlight::api::psi::kotlin::*;
use greenlight::api::psi::prelude::*;

/// This import is forbidden.
pub struct NoForbiddenImport {
    forbidden: Vec<String>,
}
impl NoForbiddenImport {
    pub fn new(config: &Config) -> Self {
        NoForbiddenImport { forbidden: config.strings("forbidden", &["android.util.Log"]) }
    }
}
impl DetektRule for NoForbiddenImport {
    fn visit_import_directive(&mut self, cx: &mut Cx, import_directive: KtImportDirective) {
        self.super_visit_import_directive(cx, import_directive);
        let Some(path) = import_directive.imported_fq_name().map(|it| it.as_string()) else { return };
        if self.forbidden.any(|it| path == it || path.starts_with(&format!("{it}."))) {
            cx.report(Finding::new(Entity::from(import_directive), format!("Do not import {path}.")));
        }
    }
}
