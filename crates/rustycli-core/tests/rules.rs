use rustycli_core::{
    engine::{Engine, Line, Stream},
    profile::Profile,
};
fn profile(rules: &str, limit: usize) -> Profile {
    toml::from_str(&format!("name='example'\nmatch=['*']\nalways_keep=['ERROR']\nmax_output_tokens={limit}\nrules=[{rules}]")).unwrap()
}
fn run(rules: &str, input: &str, failed: bool, limit: usize) -> Vec<String> {
    let mut engine = Engine::new(&profile(rules, limit), failed).unwrap();
    let mut result = vec![];
    let mut emit = |l: Line| {
        result.push(l.text);
        Ok(())
    };
    for line in input.lines() {
        engine
            .push(Line::new(Stream::Out, line.to_string()), &mut emit)
            .unwrap();
    }
    engine.finish(&mut emit).unwrap();
    result
}
#[test]
fn operators() {
    assert!(run("", "", false, 64).is_empty());
    assert_eq!(
        run(
            "{drop_lines_matching='x'},{keep_lines_matching='y'}",
            "a\nx\ny\nERROR",
            false,
            64
        ),
        ["y", "ERROR"]
    );
    assert_eq!(
        run(
            "{strip_ansi=true},{dedupe_consecutive=true}",
            "\x1b[32mx\x1b[0m\nx",
            false,
            64
        ),
        ["x"]
    );
    assert_eq!(run("{truncate_line=2}", "ééé", false, 64), ["é…"]);
    assert_eq!(
        run("{collapse_repeated='x'}", "x\nx\ny\nx", false, 64),
        ["... 2 similar lines", "y", "x"]
    );
    assert_eq!(run("{head=1,tail=1}", "a\nb\nc", false, 64), ["a", "c"]);
    assert_eq!(
        run(
            "{tail=0},{summarize='{errors} errors, {warnings} warnings'}",
            "warning\nerror",
            false,
            64
        ),
        ["1 errors, 1 warnings"]
    );
    assert!(Engine::new(&profile("{drop_lines_matching='['}", 64), false).is_err());
}
#[test]
fn failures_keep_context_and_cap_marks_omissions() {
    assert_eq!(
        run("{head=0}", "0\n1\n2\nERROR\n4\n5\n6", true, 64),
        ["1", "2", "ERROR", "4", "5"]
    );
    let out = run("", &"123456789012345\n".repeat(4), false, 16);
    assert_eq!(out, ["123456789012345", "[trimmed: 3 lines omitted]"]);
}
#[test]
fn protected_records_survive_every_window_position() {
    for pos in 0..80 {
        let mut input = vec!["noise"; 80];
        input[pos] = "ERROR original";
        let out=run("{collapse_repeated='.'},{keep_lines_matching='noise'},{truncate_line=1},{head=1,tail=2}",&input.join("\n"),false,16);
        assert!(out.iter().any(|line| line == "ERROR original"));
    }
}
#[test]
fn large_unterminated_line_replays_bytes_exactly() {
    let mut bytes = vec![0xff; 90_000];
    bytes.extend_from_slice(b"\nhello\n");
    let mut out = vec![];
    rustycli_core::capture::preview(bytes.as_slice(), &profile("{head=0}", 64), |_, b| {
        out.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    assert_eq!(out, bytes);
}
#[test]
fn decodes_non_utf8_under_limit() {
    let mut buf = vec![];
    rustycli_core::capture::preview(&b"a\xffb"[..], &profile("", 64), |_, b| {
        buf.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    assert_eq!(buf, "a�b\n".as_bytes());
}
#[test]
fn custom_counter_controls_line_budget() {
    struct Expensive;
    impl rustycli_core::tokens::TokenCounter for Expensive {
        fn count(&self, _: &str) -> usize {
            1000
        }
    }
    let mut e = Engine::with_counter(&profile("", 64), false, Box::new(Expensive)).unwrap();
    let mut result = vec![];
    let mut emit = |line: Line| {
        result.push(line.text);
        Ok(())
    };
    e.push(Line::new(Stream::Out, "x".into()), &mut emit)
        .unwrap();
    e.finish(&mut emit).unwrap();
    assert_eq!(result, ["[trimmed: 1 lines omitted]"]);
}
