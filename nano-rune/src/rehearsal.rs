//! Prepares the pages the user hasn't opened yet. The first visit to a page shapes all its text,
//! fills a mask for every new glyph and uploads its pictures, which an old iPad takes two to four
//! times as long over as over a second visit. So once the app has been still for a moment after
//! launch, each page is rehearsed (`Tx::rehearse`, in the Rune copy `ios/build.sh` patches): laid
//! out and uploaded, one at a time, without being shown. A change of theme, zoom or window size
//! gives every page new glyphs, and starts again.

use crate::model::Page;
use std::time::{Duration, Instant};

const PAGES: [Page; 5] = [Page::Tones, Page::Jam, Page::Setlist, Page::Settings, Page::Chain];
/// How long nothing must have changed before a page is rehearsed. A rehearsal holds the main
/// thread for about a tenth of a second on an A7, so it must not land in the middle of use.
const STILL: Duration = Duration::from_millis(1500);

/// What a page's glyphs depend on: theme, zoom and window size.
#[derive(Clone, PartialEq)]
pub struct Look(pub String, pub f32, pub [f32; 2]);

#[derive(Default)]
pub struct Rehearsal {
    look: Option<Look>,
    /// Pages of `PAGES` done for `look`.
    done: usize,
    still_since: Option<Instant>,
    showing: Option<Page>,
    /// The page to go back to, while one is being rehearsed.
    back_to: Option<Page>,
}

impl Rehearsal {
    /// Whether the page showing is only being rehearsed: nothing may act on it.
    pub fn running(&self) -> bool {
        self.back_to.is_some()
    }

    /// Whether to rehearse the next page now. `busy` is whether anything changed, or is open over
    /// the page, since the last call.
    pub fn due(&mut self, look: Look, showing: Page, busy: bool, now: Instant) -> bool {
        if self.look.as_ref() != Some(&look) {
            self.look = Some(look);
            self.done = 0;
            self.still_since = None;
        }

        if busy || self.showing.replace(showing) != Some(showing) {
            self.still_since = None;
        }

        if busy {
            return false;
        }

        while PAGES.get(self.done).is_some_and(|p| *p == showing) {
            self.done += 1;
        }

        let since = *self.still_since.get_or_insert(now);
        self.done < PAGES.len() && now.duration_since(since) >= STILL
    }

    /// Starts the next page's rehearsal; returns the page to show.
    pub fn enter(&mut self, showing: Page) -> Page {
        let Some(page) = PAGES.get(self.done) else {
            return showing;
        };
        self.done += 1;
        self.back_to = Some(showing);
        *page
    }

    /// Ends it; returns the page to go back to.
    pub fn leave(&mut self, showing: Page) -> Page {
        self.back_to.take().unwrap_or(showing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(zoom: f32) -> Look {
        Look("stage".into(), zoom, [1024.0, 768.0])
    }

    /// The pages rehearsed over 20 polls from `at`, 250 ms apart.
    fn run(r: &mut Rehearsal, zoom: f32, showing: Page, at: Instant) -> Vec<Page> {
        let mut seen = Vec::new();

        for i in 0..20 {
            if r.due(look(zoom), showing, false, at + Duration::from_millis(250 * i)) {
                seen.push(r.enter(showing));
                assert!(r.running());
                assert_eq!(r.leave(seen[seen.len() - 1]), showing);
                assert!(!r.running());
            }
        }

        seen
    }

    #[test]
    fn rehearses_every_other_page_once() {
        let (mut r, t) = (Rehearsal::default(), Instant::now());
        assert_eq!(
            run(&mut r, 1.0, Page::Chain, t),
            [Page::Tones, Page::Jam, Page::Setlist, Page::Settings]
        );
        assert!(run(&mut r, 1.0, Page::Chain, t + Duration::from_secs(60)).is_empty());
    }

    #[test]
    fn starts_again_for_another_zoom() {
        let (mut r, t) = (Rehearsal::default(), Instant::now());
        run(&mut r, 1.0, Page::Chain, t);
        assert_eq!(
            run(&mut r, 1.25, Page::Jam, t + Duration::from_secs(60)),
            [Page::Tones, Page::Setlist, Page::Settings, Page::Chain]
        );
    }

    #[test]
    fn waits_until_the_app_has_been_still() {
        let (mut r, t) = (Rehearsal::default(), Instant::now());

        for i in 0..40 {
            assert!(!r.due(look(1.0), Page::Chain, i % 4 == 0, t + Duration::from_millis(250 * i)));
        }

        let after = t + Duration::from_secs(10);
        assert!(!r.due(look(1.0), Page::Chain, false, after));
        assert!(r.due(look(1.0), Page::Chain, false, after + STILL));
    }
}
