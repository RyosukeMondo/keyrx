//! Leads through check and measurement. Knows the time and the counts, never a
//! key. What the pages say is in `text`.

use crate::counts::{Cell, Counts, PHASES};
use crate::reason::works;
use crate::Micros;

pub const SECOND: Micros = 1_000_000;

/// Each process ends this long after its start, whatever happens. Nothing can
/// change it while the program runs.
pub const HARD_LIMIT: Micros = 8 * 60 * SECOND;

/// Keyboards, and so steps of the check and of the measurement.
pub const STEPS: usize = 2;
/// Time to read what comes next. Keys are not counted then, so the last keys
/// of one step cannot fall into the next.
pub const READ: Micros = 5 * SECOND;
/// Without any key for so long, the step is passed over.
const NO_KEY: Micros = 25 * SECOND;
/// Time to type, and how much longer if the strokes are still too few.
pub const TYPE: Micros = 20 * SECOND;
const TYPE_LONGER: Micros = 20 * SECOND;
/// Strokes that say enough. Going down and coming up are two.
pub const ENOUGH: u32 = 120;
/// If the check has not succeeded by then, the page says why.
const PATIENCE: Micros = 10 * SECOND;

/// The measurement fits into the time, with four minutes for all before it.
const _: () = assert!(240 * SECOND + 2 * (READ + NO_KEY + TYPE + TYPE_LONGER) <= HARD_LIMIT);
const _: () = assert!(2 * STEPS == PHASES);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Start,
    Check {
        step: usize,
        since: Micros,
    },
    /// Both keyboards reach both views.
    Ready,
    Read {
        step: usize,
        since: Micros,
    },
    Type {
        step: usize,
        since: Micros,
        first: Option<Micros>,
    },
    Done,
    Stopped,
    /// Windows refused something, or the measuring process ended.
    Failed,
}

/// What the guide looks at.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub counts: [Counts; PHASES],
    /// The window of the program is in front, so it gets the keys.
    pub front: bool,
    /// Programs that change keys and run now.
    pub remappers: Vec<&'static str>,
}

pub struct Guide {
    page: Page,
    /// The keyboards found by the check.
    keyboards: [Option<usize>; STEPS],
    /// Programs that change keys, seen at any time.
    seen: Vec<&'static str>,
    /// The person goes on although such a program runs.
    accepted: Vec<&'static str>,
    /// Such programs that ran while keys were counted.
    ran_along: Vec<&'static str>,
    tries: u32,
}

impl Default for Guide {
    fn default() -> Self {
        Self {
            page: Page::Start,
            keyboards: [None; STEPS],
            seen: Vec::new(),
            accepted: Vec::new(),
            ran_along: Vec::new(),
            tries: 0,
        }
    }
}

impl Guide {
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    #[must_use]
    pub fn keyboards(&self) -> [Option<usize>; STEPS] {
        self.keyboards
    }

    #[must_use]
    pub fn seen(&self) -> &[&'static str] {
        &self.seen
    }

    #[must_use]
    pub fn ran_along(&self) -> &[&'static str] {
        &self.ran_along
    }

    /// How often the check was begun. A new number needs a new measuring
    /// process.
    #[must_use]
    pub fn tries(&self) -> u32 {
        self.tries
    }

    /// What is counted now.
    #[must_use]
    pub fn phase(&self) -> Option<usize> {
        match self.page {
            Page::Check { step, .. } => Some(step),
            Page::Type { step, .. } => Some(STEPS + step),
            _ => None,
        }
    }

    /// Whether the measuring process is needed on this page.
    #[must_use]
    pub fn measures(&self) -> bool {
        !matches!(
            self.page,
            Page::Start | Page::Done | Page::Stopped | Page::Failed
        )
    }

    /// The first page asks to end these programs.
    #[must_use]
    pub fn asks_to_end(&self, view: &View) -> bool {
        self.page == Page::Start && view.remappers.iter().any(|r| !self.accepted.contains(r))
    }

    /// The check takes too long; the page says why and offers another try.
    #[must_use]
    pub fn is_late(&self, now: Micros) -> bool {
        matches!(self.page, Page::Check { since, .. } if over(now, since, PATIENCE))
    }

    pub fn tick(&mut self, now: Micros, view: &View) {
        for name in &view.remappers {
            if !self.seen.contains(name) {
                self.seen.push(name);
            }
            if self.measures() && !self.ran_along.contains(name) {
                self.ran_along.push(name);
            }
        }
        match self.page {
            Page::Check { step, .. } => self.check(step, now, view),
            Page::Read { step, since } if over(now, since, READ) => {
                self.page = Page::Type {
                    step,
                    since: now,
                    first: None,
                };
            }
            Page::Type {
                step,
                since,
                first: None,
            } => {
                if arrived(view, STEPS + step) > 0 {
                    self.page = Page::Type {
                        step,
                        since,
                        first: Some(now),
                    };
                } else if over(now, since, NO_KEY) {
                    self.turn_to(step + 1, now);
                }
            }
            Page::Type {
                step,
                first: Some(first),
                ..
            } => {
                let enough = strokes(view, STEPS + step) >= ENOUGH;
                if enough && over(now, first, TYPE) || over(now, first, TYPE + TYPE_LONGER) {
                    self.turn_to(step + 1, now);
                }
            }
            _ => {}
        }
    }

    fn check(&mut self, step: usize, now: Micros, view: &View) {
        let [first, _] = self.keyboards;
        let counts = view.counts.get(step).copied().unwrap_or_default();
        let Some(found) = works(&counts, first) else {
            return;
        };
        if let Some(place) = self.keyboards.get_mut(step) {
            *place = Some(found);
        }
        self.page = if step + 1 < STEPS {
            Page::Check {
                step: step + 1,
                since: now,
            }
        } else {
            Page::Ready
        };
    }

    /// The left button.
    pub fn next(&mut self, now: Micros, view: &View) {
        match self.page {
            Page::Start if self.asks_to_end(view) => {
                self.accepted.clone_from(&view.remappers);
            }
            Page::Start => self.begin_check(now),
            // Only once the page offers it.
            Page::Check { .. } if self.is_late(now) => self.begin_check(now),
            Page::Ready => self.turn_to(0, now),
            Page::Read { step, .. } | Page::Type { step, .. } => self.turn_to(step + 1, now),
            _ => {}
        }
    }

    fn begin_check(&mut self, now: Micros) {
        self.tries += 1;
        self.keyboards = [None; STEPS];
        self.page = Page::Check {
            step: 0,
            since: now,
        };
    }

    /// The stop button and the way out by keys.
    pub fn stop(&mut self) {
        self.page = Page::Stopped;
    }

    pub fn fail(&mut self) {
        self.page = Page::Failed;
    }

    fn turn_to(&mut self, step: usize, now: Micros) {
        self.page = if step < STEPS {
            Page::Read { step, since: now }
        } else {
            Page::Done
        };
    }
}

fn over(now: Micros, since: Micros, time: Micros) -> bool {
    now.saturating_sub(since) >= time
}

/// Strokes that count for the result.
#[must_use]
pub fn strokes(view: &View, phase: usize) -> u32 {
    view.counts.get(phase).map_or(0, |c| c.of(Cell::Strokes))
}

/// Anything at all, in either view.
fn arrived(view: &View, phase: usize) -> u32 {
    let of = |c: &Counts| c.of(Cell::Called) + c.of(Cell::Raw);
    view.counts.get(phase).map_or(0, of)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn add(view: &mut View, phase: usize, cells: &[Cell]) {
        for cell in cells {
            view.counts[phase].0[cell.place()] += 9;
        }
    }

    /// Goes on in steps of 100 ms, as the window does.
    fn run(guide: &mut Guide, view: &View, from: Micros, to: Micros) {
        for now in (from..=to).step_by(100_000) {
            guide.tick(now, view);
        }
    }

    fn ready() -> (Guide, View) {
        let (mut guide, mut view) = (Guide::default(), View::default());
        guide.next(0, &view);
        add(&mut view, 0, &[Cell::Called, Cell::Raw, Cell::RawOf(0)]);
        add(&mut view, 1, &[Cell::Called, Cell::Raw, Cell::RawOf(1)]);
        guide.tick(1, &view);
        guide.tick(2, &view);
        assert_eq!(guide.page(), Page::Ready);
        (guide, view)
    }

    #[test]
    fn measuring_begins_only_when_both_views_count_both_keyboards() {
        let (mut guide, mut view) = (Guide::default(), View::default());
        guide.next(0, &view);
        // What the first version met: keyboards named, the hook never called.
        add(&mut view, 0, &[Cell::Raw, Cell::RawOf(0)]);
        run(&mut guide, &view, 0, 9 * SECOND);
        guide.next(9 * SECOND, &view);
        assert_eq!((guide.phase(), guide.tries()), (Some(0), 1));
        add(&mut view, 0, &[Cell::Called]);
        guide.tick(9 * SECOND, &view);
        assert_eq!(guide.phase(), Some(1));
        add(&mut view, 1, &[Cell::Called, Cell::Raw, Cell::RawOf(0)]);
        guide.tick(10 * SECOND, &view);
        assert_eq!(guide.phase(), Some(1), "the same keyboard is no second one");
        add(&mut view, 1, &[Cell::Called, Cell::Raw, Cell::RawOf(1)]);
        guide.tick(11 * SECOND, &view);
        assert_eq!(guide.page(), Page::Ready);
        assert_eq!(guide.keyboards(), [Some(0), Some(1)]);
    }

    #[test]
    fn after_ten_seconds_the_check_can_begin_again() {
        let (mut guide, view) = (Guide::default(), View::default());
        guide.next(0, &view);
        assert!(!guide.is_late(10 * SECOND - 1));
        assert!(guide.is_late(10 * SECOND));
        guide.next(10 * SECOND, &view);
        assert_eq!(guide.tries(), 2);
        assert!(!guide.is_late(10 * SECOND + 1));
    }

    #[test]
    fn a_program_that_changes_keys_is_asked_about_first() {
        let mut guide = Guide::default();
        let runs = View {
            remappers: vec!["yamy"],
            ..View::default()
        };
        guide.tick(0, &runs);
        assert!(guide.asks_to_end(&runs));
        assert!(!guide.asks_to_end(&View::default()), "it was ended");
        guide.next(0, &runs);
        assert_eq!(guide.page(), Page::Start);
        assert!(!guide.asks_to_end(&runs));
        guide.next(0, &runs);
        assert!(matches!(guide.page(), Page::Check { .. }));
        assert!(guide.ran_along().is_empty());
        guide.tick(1, &runs);
        assert_eq!(guide.ran_along(), ["yamy"]);
        assert_eq!(guide.seen(), ["yamy"]);
    }

    #[test]
    fn a_step_counts_only_after_the_time_to_read() {
        let (mut guide, view) = ready();
        guide.next(0, &view);
        run(&mut guide, &view, 0, READ - 100_000);
        assert_eq!(guide.phase(), None);
        guide.tick(READ, &view);
        assert_eq!(guide.phase(), Some(2));
    }

    #[test]
    fn a_step_goes_on_until_there_are_enough_strokes() {
        let (mut guide, mut view) = ready();
        guide.next(0, &view);
        run(&mut guide, &view, 0, READ + 20 * SECOND);
        assert_eq!(guide.phase(), Some(2), "waits for the first key");
        add(&mut view, 2, &[Cell::Called, Cell::Strokes]);
        let first = READ + 20 * SECOND + 100_000;
        run(&mut guide, &view, first, first + TYPE + 10 * SECOND);
        assert_eq!(guide.phase(), Some(2), "too few");
        view.counts[2].0[Cell::Strokes.place()] = ENOUGH;
        guide.tick(first + TYPE + 11 * SECOND, &view);
        assert!(matches!(guide.page(), Page::Read { step: 1, .. }));
    }

    #[test]
    fn it_ends_by_itself_without_any_key() {
        let (mut guide, mut view) = ready();
        guide.next(0, &view);
        view.counts = Default::default();
        run(&mut guide, &view, 0, 70 * SECOND);
        assert_eq!(guide.page(), Page::Done);
        assert!(!guide.measures());
    }

    #[test]
    fn stopping_works_on_every_page_and_is_final() {
        for presses in 0..4 {
            let (mut guide, view) = ready();
            (0..presses).for_each(|_| guide.next(0, &view));
            guide.stop();
            guide.next(1, &view);
            guide.tick(HARD_LIMIT, &view);
            assert_eq!(guide.page(), Page::Stopped);
            assert!(!guide.measures());
        }
    }
}
