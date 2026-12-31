use crate::orchestrator::{PlaybackData, ResolveError};
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Answer = Result<PlaybackData, ResolveError>;
type Slot = Arc<tokio::sync::Mutex<Option<(Instant, Answer)>>>;

const REMEMBER: Duration = Duration::from_secs(20);

/// Requests for the same song at the same time share one search. Without this, every impatient click
/// on a song that cannot play starts another one, and they all run to the end.
#[derive(Default)]
pub struct Asks(parking_lot::Mutex<HashMap<String, Slot>>);

impl Asks {
    pub async fn share(&self, song: String, search: impl Future<Output = Answer>) -> Answer {
        let asked = Instant::now();
        let slot = {
            let mut all = self.0.lock();
            all.retain(|_, slot| Arc::strong_count(slot) > 1 || recent(slot));
            all.entry(song).or_default().clone()
        };
        let mut last = slot.lock().await;
        if let Some((at, answer)) = last.as_ref() {
            let gone = matches!(answer, Err(ResolveError::AllClientsFailed(_)));
            if *at >= asked || (gone && at.elapsed() < REMEMBER) {
                return answer.clone();
            }
        }
        let answer = search.await;
        *last = Some((Instant::now(), answer.clone()));
        answer
    }
}

fn recent(slot: &Slot) -> bool {
    slot.try_lock().is_ok_and(|last| last.as_ref().is_some_and(|(at, _)| at.elapsed() < REMEMBER))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    async fn search(count: &AtomicUsize, answer: Answer) -> Answer {
        count.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(20)).await;
        answer
    }
    fn gone() -> Answer {
        Err(ResolveError::AllClientsFailed("a".into()))
    }
    fn offline() -> Answer {
        Err(ResolveError::TransientNetwork("a".into()))
    }

    #[tokio::test]
    async fn many_clicks_on_one_song_are_one_search() {
        let (asks, count) = (Asks::default(), AtomicUsize::new(0));
        let click = || asks.share("a".into(), search(&count, offline()));
        let _ = tokio::join!(click(), click(), click(), click());
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn only_a_song_that_is_gone_is_remembered() {
        let (asks, count) = (Asks::default(), AtomicUsize::new(0));
        for _ in 0..3 {
            assert!(asks.share("a".into(), search(&count, gone())).await.is_err());
        }
        assert_eq!(count.load(Ordering::SeqCst), 1);
        for _ in 0..3 {
            assert!(asks.share("b".into(), search(&count, offline())).await.is_err());
        }
        assert_eq!(count.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn a_search_that_was_dropped_does_not_block_the_next() {
        let (asks, count) = (Asks::default(), AtomicUsize::new(0));
        let short = Duration::from_millis(5);
        let first = asks.share("a".into(), search(&count, gone()));
        assert!(tokio::time::timeout(short, first).await.is_err());
        assert!(asks.share("a".into(), search(&count, gone())).await.is_err());
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }
}
