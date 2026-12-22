//! Whether each library folder can be reached, found out away from the UI thread.

use super::FolderRoot;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long an answer stands before another settings message asks again.
const RECHECK_AFTER: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
struct FolderCheck {
    running: bool,
    exists: Option<bool>,
    finished: Option<Instant>,
}

/// Windows takes about 20 seconds to give up on a server that is switched off, and the UI thread is
/// the DAW's own. So each folder is looked for on a thread of its own, and `apply` picks the answer
/// up on a later poll.
#[derive(Clone, Debug, Default)]
pub struct FolderChecks {
    checks: Arc<Mutex<HashMap<String, FolderCheck>>>,
}

impl FolderChecks {
    /// The last answer for `path`, or true until there is one. Asks again when that is due.
    pub fn check(&self, path: &str) -> bool {
        self.check_with(path, |p| std::path::Path::new(p).exists())
    }

    fn check_with(&self, path: &str, exists: impl FnOnce(&str) -> bool + Send + 'static) -> bool {
        let known = {
            let mut checks = self.lock();
            let check = checks.entry(path.to_string()).or_default();
            let known = check.exists.unwrap_or(true);

            if check.running || check.finished.is_some_and(|at| at.elapsed() < RECHECK_AFTER) {
                return known;
            }

            check.running = true;
            known
        };
        let all = self.clone();
        let asked = path.to_string();
        let started = std::thread::Builder::new()
            .name("folder-check".to_string())
            .spawn(move || {
                let answer = exists(&asked);
                all.finish(&asked, Some(answer));
            });

        if started.is_err() {
            self.finish(path, None);
        }

        known
    }

    /// Puts the answers that have arrived into `roots`. True when one of them changed.
    pub fn apply(&self, roots: &mut [FolderRoot]) -> bool {
        if roots.is_empty() {
            return false;
        }

        let checks = self.lock();
        let mut changed = false;

        for root in roots {
            if let Some(exists) = checks.get(&root.path).and_then(|c| c.exists)
                && root.exists != exists
            {
                root.exists = exists;
                changed = true;
            }
        }

        changed
    }

    fn finish(&self, path: &str, answer: Option<bool>) {
        if let Some(check) = self.lock().get_mut(path) {
            check.running = false;
            check.finished = Some(Instant::now());

            if answer.is_some() {
                check.exists = answer;
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, FolderCheck>> {
        self.checks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn root(path: &str) -> FolderRoot {
        FolderRoot {
            path: path.to_string(),
            exists: true,
            ..Default::default()
        }
    }

    fn wait_for_answer(checks: &FolderChecks, roots: &mut [FolderRoot]) -> bool {
        let began = Instant::now();

        while began.elapsed() < Duration::from_secs(5) {
            if checks.apply(roots) {
                return true;
            }

            std::thread::sleep(Duration::from_millis(1));
        }

        false
    }

    #[test]
    fn a_slow_folder_never_holds_up_the_caller() {
        let checks = FolderChecks::default();
        let (answer, waiting) = mpsc::channel::<bool>();
        let mut roots = [root("//nas/tones")];

        // It returns while the look-up is still waiting, and takes the folder to be there.
        assert!(checks.check_with("//nas/tones", move |_| waiting.recv().unwrap_or(true)));
        assert!(!checks.apply(&mut roots));

        // Asking again meanwhile starts no second look-up.
        assert!(checks.check_with("//nas/tones", |_| panic!("already being looked for")));

        answer.send(false).unwrap();
        assert!(wait_for_answer(&checks, &mut roots));
        assert!(!roots[0].exists);

        // From then on the answer is known, and nothing changes until it does.
        assert!(!checks.check_with("//nas/tones", |_| panic!("the answer is still fresh")));
        assert!(!checks.apply(&mut roots));
    }

    #[test]
    fn folders_are_really_looked_for() {
        let checks = FolderChecks::default();
        let here = std::env::temp_dir().to_string_lossy().into_owned();
        let gone = std::env::temp_dir()
            .join("soundshed-no-such-folder")
            .to_string_lossy()
            .into_owned();
        checks.check(&here);
        checks.check(&gone);
        let mut roots = [root(&here), root(&gone)];
        assert!(wait_for_answer(&checks, &mut roots));
        assert!(roots[0].exists && !roots[1].exists);
    }
}
