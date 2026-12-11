use super::{Options, Summary, Totals};
use unicode_width::UnicodeWidthChar;

// Untrusted command names must occupy a single line and cannot issue terminal controls.
fn label(raw: &str, max: usize) -> String {
    let mut text = String::new();
    let mut width = 0;
    for c in raw.chars() {
        let c = if c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
            '?'
        } else {
            c
        };
        let cols = c.width().unwrap_or(0);
        if width + cols > max {
            break;
        }
        text.push(c);
        width += cols;
    }
    text
}
fn accent(s: &str, color: bool) -> String {
    if color {
        format!("\x1b[1;38;5;81m{s}\x1b[0m")
    } else {
        s.into()
    }
}
fn dim(s: &str, color: bool) -> String {
    if color {
        format!("\x1b[38;5;246m{s}\x1b[0m")
    } else {
        s.into()
    }
}
fn grouped(value: i128) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut text = String::new();
    if value < 0 {
        text.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(c);
    }
    text
}
fn volume(value: u128) -> String {
    grouped(value as i128)
}
pub(super) fn body(summary: &Summary, opts: &Options, width: usize, color: bool) -> Vec<String> {
    let t = &summary.totals;
    let selected = opts
        .command
        .as_deref()
        .map(|v| format!("  /  {}", label(v, width.saturating_sub(25))))
        .unwrap_or_default();
    let mut lines = vec![
        dim(
            &format!("{}{}  ·  estimated tokens", opts.period.label(), selected),
            color,
        ),
        dim(&"─".repeat(width.saturating_sub(1).min(80)), color),
    ];
    if t.runs == 0 {
        lines.push("No recorded runs match this view.".into());
        lines.push("Record a run with rustycli run --stats -- PROGRAM".into());
        return lines;
    }
    if width >= 65 {
        lines.push(format!("{:<20}{:<20}{}", "NET SAVED", "REDUCTION", "RUNS"));
        lines.push(accent(
            &format!(
                "{:<20}{:<20}{}",
                grouped(t.saved),
                t.reduction(),
                volume(t.runs)
            ),
            color,
        ));
    } else {
        lines.extend([
            format!("Net saved   {}", grouped(t.saved)),
            format!("Reduction   {}", t.reduction()),
            format!("Runs        {}", volume(t.runs)),
        ]);
    }
    lines.push(format!(
        "{} original → {} filtered",
        volume(t.before),
        volume(t.after)
    ));
    lines.push(String::new());
    lines.push(accent("COMMANDS  /  highest net savings", color));
    let mut ranked: Vec<_> = summary.commands.iter().collect();
    ranked.sort_by(|(a, x), (b, y)| y.saved.cmp(&x.saved).then(a.cmp(b)));
    if width >= 65 {
        lines.push(dim(
            &format!(
                "{:<17} {:>8} {:>12} {:>12} {:>13}",
                "Command", "Runs", "Original", "Filtered", "Net saved"
            ),
            color,
        ));
    }
    for (name, row) in ranked.iter().take(opts.top.get()) {
        let name = label(
            name,
            if width >= 65 {
                17
            } else {
                width.saturating_sub(22)
            },
        );
        if width >= 65 {
            lines.push(format!(
                "{:<17} {:>8} {:>12} {:>12} {:>13}",
                name,
                volume(row.runs),
                volume(row.before),
                volume(row.after),
                grouped(row.saved)
            ));
        } else {
            lines.push(format!(
                "{name}  {} saved · {} runs",
                grouped(row.saved),
                volume(row.runs)
            ));
        }
    }
    if ranked.len() > opts.top.get() {
        lines.push(dim(
            &format!("Showing {} of {} commands", opts.top, ranked.len()),
            color,
        ));
    }
    lines.push(String::new());
    lines.push(accent("DAILY SAVINGS  /  UTC", color));
    let recent: Vec<_> = summary.days.iter().rev().take(7).collect();
    let peak = recent
        .iter()
        .map(|(_, v)| v.saved.unsigned_abs())
        .max()
        .unwrap_or(0);
    for (day, row) in recent {
        let cells = bar_length(row, peak, width.saturating_sub(30).min(24));
        let fill = if row.saved < 0 { "░" } else { "■" };
        lines.push(format!(
            "{day}  {:>10}  {}",
            grouped(row.saved),
            accent(&fill.repeat(cells), color)
        ));
    }
    lines
}
fn bar_length(row: &Totals, peak: u128, max: usize) -> usize {
    if peak == 0 || row.saved == 0 || max == 0 {
        return 0;
    }
    (row.saved.unsigned_abs() * max as u128).div_ceil(peak) as usize
}
