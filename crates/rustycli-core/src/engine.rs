//! Bounded, ordered line filtering with diagnostic protection.
use crate::profile::{Operation, Profile, Rule};
use crate::tokens::{Estimator, TokenCounter};
use regex::{Regex, RegexSet};
use std::{collections::VecDeque, io, sync::LazyLock};
use thiserror::Error;

/// Origin of a line or byte chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// Standard output.
    Out,
    /// Standard error.
    Err,
}
/// One logical line without its line terminator.
#[derive(Debug)]
pub struct Line {
    /// Original output stream.
    pub stream: Stream,
    /// UTF-8 text, decoded lossily by process capture.
    pub text: String,
    protected: bool,
}
impl Line {
    /// Construct an input line.
    pub fn new(stream: Stream, text: String) -> Self {
        Self {
            stream,
            text,
            protected: false,
        }
    }
}
/// A profile cannot be compiled.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct ProfileError(String);

static ANSI: LazyLock<Regex> =
    LazyLock::new(|| regex_static(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\))"));
static ERRORS: LazyLock<Regex> =
    LazyLock::new(|| regex_static(r"(?i)\b(errors?|failed|fatal|panic(?:ked)?)\b"));
static WARNINGS: LazyLock<Regex> = LazyLock::new(|| regex_static(r"(?i)\bwarnings?\b"));
fn regex_static(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(r) => r,
        Err(e) => unreachable!("invalid built-in regex: {e}"),
    }
}
type Sink<'a> = dyn FnMut(Line) -> io::Result<()> + 'a;
trait Filter {
    fn push(&mut self, line: Line, emit: &mut Sink) -> io::Result<()>;
    fn finish(&mut self, _counts: (usize, usize), _emit: &mut Sink) -> io::Result<()> {
        Ok(())
    }
}
enum Stage {
    Match(Regex, bool),
    Strip,
    Dedupe(Option<(Stream, String)>),
    Truncate(usize),
    Collapse {
        regex: Regex,
        first: Option<Line>,
        count: usize,
    },
    Window {
        head: usize,
        tail: usize,
        last: VecDeque<Line>,
    },
    Summary(String),
}
fn flush_run(first: &mut Option<Line>, count: &mut usize, emit: &mut Sink) -> io::Result<()> {
    if let Some(mut l) = first.take() {
        if *count > 1 {
            l.text = format!("... {count} similar lines");
        }
        *count = 0;
        emit(l)?;
    }
    Ok(())
}
impl Filter for Stage {
    fn push(&mut self, mut line: Line, emit: &mut Sink) -> io::Result<()> {
        match self {
            Self::Match(re, keep) if !line.protected && re.is_match(&line.text) != *keep => {
                return Ok(())
            }
            Self::Strip if line.text.contains('\x1b') => {
                line.text = ANSI.replace_all(&line.text, "").into_owned()
            }
            Self::Dedupe(prev) => {
                if !line.protected
                    && prev
                        .as_ref()
                        .is_some_and(|(s, t)| s == &line.stream && t == &line.text)
                {
                    return Ok(());
                }
                *prev = Some((line.stream, line.text.clone()));
            }
            Self::Truncate(n) if !line.protected => {
                if let Some((offset, _)) = line.text.char_indices().nth(*n) {
                    line.text.truncate(offset);
                    line.text.pop();
                    line.text.push('…');
                }
            }
            Self::Collapse {
                regex,
                first,
                count,
            } => {
                if !line.protected && regex.is_match(&line.text) {
                    if first.as_ref().is_some_and(|l| l.stream != line.stream) {
                        flush_run(first, count, emit)?;
                    }
                    if first.is_none() {
                        *first = Some(line);
                    }
                    *count += 1;
                    return Ok(());
                }
                flush_run(first, count, emit)?;
            }
            Self::Window { head, tail, last } => {
                if *head > 0 {
                    *head -= 1;
                    return emit(line);
                }
                last.push_back(line);
                if last.len() > *tail {
                    if let Some(l) = last.pop_front() {
                        if l.protected {
                            emit(l)?;
                        }
                    }
                }
                return Ok(());
            }
            _ => (),
        }
        emit(line)
    }
    fn finish(&mut self, (errors, warnings): (usize, usize), emit: &mut Sink) -> io::Result<()> {
        match self {
            Self::Window { last, .. } => {
                for l in last.drain(..) {
                    emit(l)?;
                }
            }
            Self::Collapse { first, count, .. } => flush_run(first, count, emit)?,
            Self::Summary(template) => emit(Line::new(
                Stream::Err,
                template
                    .replace("{errors}", &errors.to_string())
                    .replace("{warnings}", &warnings.to_string()),
            ))?,
            _ => (),
        }
        Ok(())
    }
}
fn pipeline(stages: &mut [Box<dyn Filter>], l: Line, emit: &mut Sink) -> io::Result<()> {
    if let Some((stage, rest)) = stages.split_first_mut() {
        stage.push(l, &mut |l| pipeline(rest, l, emit))
    } else {
        emit(l)
    }
}
/// Compiled one-run pipeline. Feed complete lines and call `finish` once.
pub struct Engine {
    counter: Box<dyn TokenCounter>,
    keep: RegexSet,
    stages: Vec<Box<dyn Filter>>,
    limit: usize,
    used: usize,
    omitted: usize,
    failed: bool,
    pending: VecDeque<Line>,
    after: usize,
    counts: (usize, usize),
    need_counts: bool,
}
impl Engine {
    /// Validate and compile an ordered profile. Failure mode protects neighboring lines.
    pub fn new(profile: &Profile, failed: bool) -> Result<Self, ProfileError> {
        Self::with_counter(profile, failed, Box::new(Estimator))
    }
    /// Compile a pipeline using a caller-supplied offline line token counter.
    pub fn with_counter(
        profile: &Profile,
        failed: bool,
        counter: Box<dyn TokenCounter>,
    ) -> Result<Self, ProfileError> {
        let err = |e: regex::Error| ProfileError(e.to_string());
        let keep = RegexSet::new(&profile.always_keep).map_err(err)?;
        if profile.max_output_tokens < 16 || profile.rules.len() > 64 {
            return Err(ProfileError(
                "profiles require at least 16 tokens and at most 64 rules".into(),
            ));
        }
        let mut stages: Vec<Box<dyn Filter>> = Vec::new();
        let mut need_counts = false;
        let mut tail_total = 0usize;
        for rule in &profile.rules {
            let stage = match rule {
                Rule::Window(w) => {
                    let tail = w.tail.unwrap_or(0);
                    tail_total = tail_total.saturating_add(tail);
                    if (w.head.is_none() && w.tail.is_none()) || tail_total > 1024 {
                        return Err(ProfileError(
                            "invalid window (maximum 1024 buffered tail lines)".into(),
                        ));
                    }
                    Stage::Window {
                        head: w.head.unwrap_or(0),
                        tail,
                        last: VecDeque::new(),
                    }
                }
                Rule::Op(op) => match op {
                    Operation::DropLinesMatching(s) => {
                        Stage::Match(Regex::new(s).map_err(err)?, false)
                    }
                    Operation::KeepLinesMatching(s) => {
                        Stage::Match(Regex::new(s).map_err(err)?, true)
                    }
                    Operation::CollapseRepeated(s) => Stage::Collapse {
                        regex: Regex::new(s).map_err(err)?,
                        first: None,
                        count: 0,
                    },
                    Operation::DedupeConsecutive(true) => Stage::Dedupe(None),
                    Operation::StripAnsi(true) => Stage::Strip,
                    Operation::TruncateLine(0) => {
                        return Err(ProfileError("truncate_line must be positive".into()))
                    }
                    Operation::TruncateLine(n) => Stage::Truncate(*n),
                    Operation::Summarize(s) => {
                        need_counts = true;
                        Stage::Summary(s.clone())
                    }
                    _ => continue,
                },
            };
            stages.push(Box::new(stage));
        }
        Ok(Self {
            keep,
            stages,
            limit: profile.max_output_tokens,
            counter,
            used: 0,
            omitted: 0,
            failed,
            pending: VecDeque::new(),
            after: 0,
            counts: (0, 0),
            need_counts,
        })
    }
    /// Pass one line through the pipeline.
    pub fn push(
        &mut self,
        mut line: Line,
        emit: &mut impl FnMut(Line) -> io::Result<()>,
    ) -> io::Result<()> {
        let clean = if line.text.contains('\x1b') {
            ANSI.replace_all(&line.text, "")
        } else {
            std::borrow::Cow::Borrowed(line.text.as_str())
        };
        line.protected = self.keep.is_match(&clean);
        if self.need_counts {
            self.counts.0 += usize::from(ERRORS.is_match(&clean));
            self.counts.1 += usize::from(WARNINGS.is_match(&clean));
        }
        if self.failed {
            if line.protected {
                for l in &mut self.pending {
                    l.protected = true;
                }
                self.after = 2;
            } else if self.after > 0 {
                line.protected = true;
                self.after -= 1;
            }
            self.pending.push_back(line);
            if self.pending.len() <= 2 {
                return Ok(());
            }
            if let Some(l) = self.pending.pop_front() {
                return self.apply(l, emit);
            }
            return Ok(());
        }
        self.apply(line, emit)
    }
    fn apply(&mut self, l: Line, emit: &mut Sink) -> io::Result<()> {
        let mut budget = budget(
            self.counter.as_ref(),
            self.limit,
            &mut self.used,
            &mut self.omitted,
            emit,
        );
        pipeline(&mut self.stages, l, &mut budget)
    }
    /// Flush delayed records, summaries and the token-budget omission marker.
    pub fn finish(mut self, emit: &mut impl FnMut(Line) -> io::Result<()>) -> io::Result<()> {
        while let Some(l) = self.pending.pop_front() {
            self.apply(l, emit)?;
        }
        let mut stages = &mut self.stages[..];
        while let Some((stage, rest)) = stages.split_first_mut() {
            let mut out = budget(
                self.counter.as_ref(),
                self.limit,
                &mut self.used,
                &mut self.omitted,
                emit,
            );
            stage.finish(self.counts, &mut |l| pipeline(rest, l, &mut out))?;
            stages = rest;
        }
        if self.omitted > 0 {
            emit(Line::new(
                Stream::Err,
                format!("[trimmed: {} lines omitted]", self.omitted),
            ))?;
        }
        Ok(())
    }
}
fn budget<'a>(
    counter: &'a dyn TokenCounter,
    limit: usize,
    used: &'a mut usize,
    omitted: &'a mut usize,
    emit: &'a mut Sink<'a>,
) -> impl FnMut(Line) -> io::Result<()> + 'a {
    move |line| {
        let tokens = counter.count_line(&line.text);
        if line.protected || used.saturating_add(tokens) <= limit.saturating_sub(12) {
            *used = used.saturating_add(tokens);
            emit(line)
        } else {
            *omitted += 1;
            Ok(())
        }
    }
}
