use rustycli_core::{
    config::{Config, LocalFiles},
    engine::{Engine, Line, Stream},
};
use std::{fs, path::PathBuf};
#[test]
fn built_in_fixtures() {
    let cfg = Config::load(&LocalFiles, &[]).unwrap();
    for p in cfg.profiles {
        let tool = p.name.split('-').next().unwrap();
        for outcome in ["success", "failure"] {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(tool)
                .join(format!("{}-{outcome}.txt", p.name));
            let input = fs::read_to_string(path).unwrap();
            let failed = outcome == "failure";
            let mut engine = Engine::new(&p, failed).unwrap();
            let mut out = String::new();
            let mut emit = |l: Line| {
                out.push_str(&l.text);
                out.push('\n');
                Ok(())
            };
            for l in input.lines() {
                engine
                    .push(Line::new(Stream::Out, l.to_owned()), &mut emit)
                    .unwrap();
            }
            engine.finish(&mut emit).unwrap();
            if failed {
                for line in input.lines().filter(|s| {
                    ["error", "failed", "fatal", "panic", "assertion"]
                        .iter()
                        .any(|k| s.to_lowercase().contains(k))
                }) {
                    assert!(out.lines().any(|s| s == line), "{} lost {line}", p.name)
                }
            } else {
                assert!(
                    out.chars().count().div_ceil(4) * 10 <= input.chars().count().div_ceil(4) * 7,
                    "{}: {out}",
                    p.name
                );
            }
            insta::assert_snapshot!(format!("{}-{outcome}", p.name), out);
        }
    }
}
