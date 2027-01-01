// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
fn main() {
    let c = slint_build::CompilerConfiguration::new().with_style("fluent-light".into()).with_bundled_translations("sprachen").with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/haupt.slint", c).expect("Oberfläche");
}
