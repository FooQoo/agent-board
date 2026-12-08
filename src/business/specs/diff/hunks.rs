//! Where the lines of a reference went: the hunks of a `-U0` diff, and how a line range of the
//! old file maps onto the new one.

/// One hunk header `@@ -a,b +c,d @@`: `b` old lines from `a` became `d` new lines from `c`.
/// With `b == 0`, the new lines were inserted after old line `a`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hunk {
    pub old_start: usize,
    pub old_len: usize,
    pub new_start: usize,
    pub new_len: usize,
}

fn range(text: &str) -> Option<(usize, usize)> {
    match text.split_once(',') {
        Some((start, len)) => Some((start.parse().ok()?, len.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

/// The hunks of a unified diff, from its `@@` lines.
pub(super) fn parse(diff: &str) -> Vec<Hunk> {
    diff.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("@@ -")?;
            let (old, rest) = rest.split_once(" +")?;
            let (new, _) = rest.split_once(" @@")?;
            let (old_start, old_len) = range(old)?;
            let (new_start, new_len) = range(new)?;
            Some(Hunk {
                old_start,
                old_len,
                new_start,
                new_len,
            })
        })
        .collect()
}

/// How the old lines `start..=end` fare in the new file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mapped {
    /// A line of the range was changed or removed, or lines were inserted inside it.
    pub touched: bool,
    pub start: usize,
    pub end: usize,
}

impl Hunk {
    /// The hunk lies wholly before old line `line`.
    fn before(&self, line: usize) -> bool {
        if self.old_len == 0 {
            self.old_start < line
        } else {
            self.old_start + self.old_len - 1 < line
        }
    }

    /// The hunk ends at or above old line `line`, inserting nothing after it.
    fn ends_by(&self, line: usize) -> bool {
        if self.old_len == 0 {
            self.old_start < line
        } else {
            self.old_start + self.old_len - 1 <= line
        }
    }

    /// Old line `line` is one of the lines the hunk replaces.
    fn contains(&self, line: usize) -> bool {
        self.old_len > 0 && self.old_start <= line && line < self.old_start + self.old_len
    }

    fn touches(&self, start: usize, end: usize) -> bool {
        if self.old_len == 0 {
            start <= self.old_start && self.old_start < end
        } else {
            self.old_start <= end && start < self.old_start + self.old_len
        }
    }

    fn delta(&self) -> isize {
        self.new_len as isize - self.old_len as isize
    }

    /// The first new line of the hunk; after a deletion, the line that follows it.
    fn new_first(&self) -> usize {
        if self.new_len == 0 {
            self.new_start + 1
        } else {
            self.new_start
        }
    }

    /// The last new line of the hunk; after a deletion, the line that precedes it.
    fn new_last(&self) -> usize {
        if self.new_len == 0 {
            self.new_start
        } else {
            self.new_start + self.new_len - 1
        }
    }
}

fn shift(line: usize, by: isize) -> usize {
    line.saturating_add_signed(by).max(1)
}

fn sum(hunks: &[Hunk], keep: impl Fn(&Hunk) -> bool) -> isize {
    hunks.iter().filter(|h| keep(h)).map(Hunk::delta).sum()
}

/// Map the old range `start..=end` through the hunks. An untouched range keeps its content and
/// moves by the lines added and removed above it. An end of a touched range that falls inside a
/// hunk maps to the edge of the hunk's new lines, so the new range covers the change.
pub(super) fn map(hunks: &[Hunk], start: usize, end: usize) -> Mapped {
    let touched = hunks.iter().any(|h| h.touches(start, end));
    let new_start = match hunks.iter().find(|h| h.contains(start)) {
        Some(h) => h.new_first(),
        None => shift(start, sum(hunks, |h| h.before(start))),
    };
    let new_end = match hunks.iter().find(|h| h.contains(end)) {
        Some(h) => h.new_last(),
        None => shift(end, sum(hunks, |h| h.ends_by(end))),
    };
    let new_start = new_start.max(1);
    let new_end = new_end.max(new_start);
    Mapped {
        touched,
        start: new_start,
        end: new_end,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &str = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -2,0 +3,2 @@\n+a\n+b\n@@ -10,2 +12 @@ fn run\n-c\n-d\n+e\n@@ -20 +21,0 @@\n-f\n";

    #[test]
    fn hunk_headers_are_read_with_default_lengths() {
        assert_eq!(
            parse(DIFF),
            vec![
                Hunk {
                    old_start: 2,
                    old_len: 0,
                    new_start: 3,
                    new_len: 2
                },
                Hunk {
                    old_start: 10,
                    old_len: 2,
                    new_start: 12,
                    new_len: 1
                },
                Hunk {
                    old_start: 20,
                    old_len: 1,
                    new_start: 21,
                    new_len: 0
                },
            ]
        );
    }

    #[test]
    fn a_range_above_every_hunk_stays() {
        let m = map(&parse(DIFF), 1, 2);
        assert_eq!((m.touched, m.start, m.end), (false, 1, 2));
    }

    #[test]
    fn a_range_below_an_insertion_moves_down() {
        let m = map(&parse(DIFF), 3, 9);
        assert_eq!((m.touched, m.start, m.end), (false, 5, 11));
    }

    #[test]
    fn a_range_with_a_changed_line_is_touched() {
        let m = map(&parse(DIFF), 9, 11);
        assert_eq!((m.touched, m.start, m.end), (true, 11, 12));
    }

    #[test]
    fn a_hunk_running_past_the_range_ends_it_at_its_new_lines() {
        // Two lines added at the top; old lines 6-10 became one line, new line 8.
        let hunks = parse("@@ -0,0 +1,2 @@\n+a\n+b\n@@ -6,5 +8 @@\n");
        let m = map(&hunks, 5, 7);
        assert_eq!((m.touched, m.start, m.end), (true, 7, 8));
        // A range wholly deleted points at the line after the deletion.
        let m = map(&parse(DIFF), 20, 20);
        assert_eq!((m.touched, m.start, m.end), (true, 22, 22));
    }

    #[test]
    fn an_insertion_inside_a_range_touches_it() {
        let m = map(&parse(DIFF), 1, 4);
        assert!(m.touched);
        // An insertion right after the last line does not.
        assert!(!map(&parse(DIFF), 1, 2).touched);
    }

    #[test]
    fn a_range_below_every_hunk_moves_by_their_sum() {
        let m = map(&parse(DIFF), 30, 31);
        assert_eq!((m.touched, m.start, m.end), (false, 30, 31));
        let m = map(&parse(DIFF), 15, 16);
        assert_eq!((m.touched, m.start, m.end), (false, 16, 17));
    }
}
