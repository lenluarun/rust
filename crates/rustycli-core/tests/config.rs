use rustycli_core::config::{Config, ConfigSource};
use std::{io, path::Path};
struct Layers;
impl ConfigSource for Layers {
    fn read(&self, path: &Path) -> io::Result<String> {
        let (enabled, budget) = if path == Path::new("global") {
            (false, 96)
        } else {
            (true, 80)
        };
        Ok(format!("[stats]\nenabled={enabled}\n[[profiles]]\nname='cargo-build'\nmatch=['cargo build']\nmax_output_tokens={budget}"))
    }
}
#[test]
fn project_overrides_global_and_builtin() {
    let config = Config::load(&Layers, &["global".into(), "project".into()]).unwrap();
    let selected = config.select(None, "cargo", &["build".into()]).unwrap();
    assert!(config.stats);
    assert_eq!(selected.max_output_tokens, 80);
    assert!(selected.rules.is_empty());
    assert_eq!(config.select(None, "other", &[]).unwrap().name, "generic");
}
