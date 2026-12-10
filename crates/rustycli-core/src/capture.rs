//! Concurrent byte capture, bounded line decoding and transactional filter replay.
use crate::{
    engine::{Engine, Line, Stream},
    profile::Profile,
    runner,
};
use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    panic::{catch_unwind, AssertUnwindSafe},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Child,
};

const CHUNK: usize = 8192;
const MAX_LINE: usize = 64 * 1024;
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
struct Journal(BufWriter<File>);
impl Journal {
    fn new() -> io::Result<Self> {
        Ok(Self(BufWriter::new(tempfile::tempfile()?)))
    }
    fn append(&mut self, stream: Stream, data: &[u8]) -> io::Result<()> {
        self.0.write_all(&[u8::from(stream == Stream::Err)])?;
        self.0.write_all(&(data.len() as u32).to_le_bytes())?;
        self.0.write_all(data)
    }
    fn visit(&mut self, mut emit: impl FnMut(Stream, &[u8]) -> io::Result<()>) -> io::Result<()> {
        self.0.flush()?;
        let file = self.0.get_mut();
        file.seek(SeekFrom::Start(0))?;
        let mut r = BufReader::new(file);
        let mut tag = [0];
        let mut len = [0; 4];
        let mut bytes = Vec::new();
        while r.read(&mut tag)? != 0 {
            r.read_exact(&mut len)?;
            bytes.resize(u32::from_le_bytes(len) as usize, 0);
            r.read_exact(&mut bytes)?;
            emit(
                if tag[0] == 0 {
                    Stream::Out
                } else {
                    Stream::Err
                },
                &bytes,
            )?;
        }
        Ok(())
    }
}
struct Lines {
    partial: [Vec<u8>; 2],
    last: Stream,
}
impl Lines {
    fn new() -> Self {
        Self {
            partial: Default::default(),
            last: Stream::Err,
        }
    }
    fn feed(
        &mut self,
        s: Stream,
        data: &[u8],
        emit: &mut impl FnMut(Line) -> io::Result<()>,
    ) -> io::Result<()> {
        self.last = s;
        let buf = &mut self.partial[usize::from(s == Stream::Err)];
        for part in data.split_inclusive(|&b| b == b'\n') {
            if buf.len() + part.len() > MAX_LINE {
                return Err(invalid("line exceeds 64 KiB"));
            }
            buf.extend_from_slice(part);
            if buf.last() == Some(&b'\n') {
                buf.pop();
                if buf.last() == Some(&b'\r') {
                    buf.pop();
                }
                emit(Line::new(s, String::from_utf8_lossy(buf).into_owned()))?;
                buf.clear();
            }
        }
        Ok(())
    }
    fn finish(self, emit: &mut impl FnMut(Line) -> io::Result<()>) -> io::Result<()> {
        let other = if self.last == Stream::Err {
            Stream::Out
        } else {
            Stream::Err
        };
        for s in [other, self.last] {
            let buf = &self.partial[usize::from(s == Stream::Err)];
            if !buf.is_empty() {
                emit(Line::new(s, String::from_utf8_lossy(buf).into_owned()))?;
            }
        }
        Ok(())
    }
}
fn filtered(input: &mut Journal, profile: &Profile, failed: bool) -> io::Result<Journal> {
    let mut engine = Engine::new(profile, failed).map_err(io::Error::other)?;
    let mut result = Journal::new()?;
    let mut store = |line: Line| {
        let mut bytes = line.text.into_bytes();
        bytes.push(b'\n');
        result.append(line.stream, &bytes)
    };
    let mut lines = Lines::new();
    let mut push = |l| engine.push(l, &mut store);
    input.visit(|s, b| lines.feed(s, b, &mut push))?;
    lines.finish(&mut push)?;
    engine.finish(&mut store)?;
    Ok(result)
}
/// Filter a reader such as a fixture with stdout origin. Raw replay is used if decoding limits are reached.
pub fn preview(
    mut input: impl Read,
    profile: &Profile,
    emit: impl FnMut(Stream, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut journal = Journal::new()?;
    let mut buf = [0; CHUNK];
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        journal.append(Stream::Out, &buf[..n])?;
    }
    render(&mut journal, profile, false, emit)
}
fn render(
    input: &mut Journal,
    profile: &Profile,
    failed: bool,
    emit: impl FnMut(Stream, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    match catch_unwind(AssertUnwindSafe(|| filtered(input, profile, failed))) {
        Ok(Ok(mut output)) => output.visit(emit),
        _ => input.visit(emit),
    }
}
/// Measurements and child exit status of a completed captured run.
pub struct Outcome {
    /// Shell-compatible exit status.
    pub code: i32,
    /// Estimated input tokens.
    pub before: u64,
    /// Estimated emitted tokens.
    pub after: u64,
}
async fn read_pipe<R: AsyncRead + Unpin>(
    pipe: &mut Option<R>,
    buf: &mut [u8],
) -> io::Result<usize> {
    match pipe {
        Some(pipe) => pipe.read(buf).await,
        None => std::future::pending().await,
    }
}
/// Capture both pipes concurrently, then filter using the actual exit status.
pub async fn run(
    child: &mut Child,
    profile: Option<&Profile>,
    mut emit: impl FnMut(Stream, &[u8]) -> io::Result<()>,
) -> io::Result<Outcome> {
    let mut out = child.stdout.take();
    let mut err = child.stderr.take();
    if out.is_none() || err.is_none() {
        return Err(invalid("stdout and stderr pipes required"));
    }
    let mut journal = profile.map(|_| Journal::new()).transpose()?;
    let mut before = crate::tokens::ByteCounter::default();
    let mut after = crate::tokens::ByteCounter::default();
    let mut deliver = |s, b: &[u8]| {
        after.add(s, b);
        emit(s, b)
    };
    let mut receive = |s, b: &[u8]| {
        before.add(s, b);
        match journal.as_mut() {
            Some(j) => j.append(s, b),
            None => deliver(s, b),
        }
    };
    let pump = async {
        let (mut stdout_bytes, mut stderr_bytes) = ([0; CHUNK], [0; CHUNK]);
        while out.is_some() || err.is_some() {
            let (stream, bytes) = tokio::select! {
                count = read_pipe(&mut out,&mut stdout_bytes) => (Stream::Out,&stdout_bytes[..count?]),
                count = read_pipe(&mut err,&mut stderr_bytes) => (Stream::Err,&stderr_bytes[..count?]),
            };
            let close = if bytes.is_empty() {
                true
            } else {
                match receive(stream, bytes) {
                    Ok(()) => false,
                    Err(e) if e.kind() == io::ErrorKind::BrokenPipe => true,
                    Err(e) => return Err(e),
                }
            };
            if close {
                match stream {
                    Stream::Out => {
                        out.take();
                    }
                    Stream::Err => {
                        err.take();
                    }
                }
            }
        }
        Ok::<_, io::Error>(())
    };
    let (code, ()) = tokio::try_join!(runner::wait(child), pump)?;
    if let (Some(mut journal), Some(profile)) = (journal, profile) {
        if let Err(e) = render(&mut journal, profile, code != 0, deliver) {
            if e.kind() != io::ErrorKind::BrokenPipe {
                return Err(e);
            }
        }
    }
    Ok(Outcome {
        code,
        before: before.total(),
        after: after.total(),
    })
}
