use std::time::Duration;

use tokio::time::timeout;

use super::{with_backoff, Priority, RequestScheduler};

fn slots(s: &RequestScheduler) -> (usize, usize) {
    (s.user.available_permits(), s.shared.available_permits())
}

#[test]
fn splits_slots_between_user_and_shared_pools() {
    assert_eq!(slots(&RequestScheduler::new(0)), (1, 1));
    assert_eq!(slots(&RequestScheduler::new(1)), (1, 1));
    assert_eq!(slots(&RequestScheduler::new(4)), (2, 2));
    assert_eq!(slots(&RequestScheduler::new(5)), (3, 2));
}

#[test]
fn user_reads_sort_first() {
    assert!(Priority::UserRead < Priority::Prefetch);
    assert!(Priority::Prefetch < Priority::Background);
}

#[tokio::test]
async fn prefetch_cannot_starve_user_reads() {
    let scheduler = RequestScheduler::new(2);
    let _prefetch = scheduler.acquire(Priority::Prefetch).await;

    let background = timeout(
        Duration::from_millis(50),
        scheduler.acquire(Priority::Background),
    )
    .await;
    assert!(background.is_err(), "shared pool should be full");

    let user = timeout(
        Duration::from_millis(50),
        scheduler.acquire(Priority::UserRead),
    )
    .await;
    assert!(user.is_ok(), "user slot should still be free");
}

#[tokio::test]
async fn dropping_a_permit_frees_the_slot() {
    let scheduler = RequestScheduler::new(2);
    let permit = scheduler.acquire(Priority::UserRead).await;
    assert_eq!(slots(&scheduler), (0, 1));
    drop(permit);
    assert_eq!(slots(&scheduler), (1, 1));
}

#[tokio::test]
async fn backoff_retries_until_success() {
    let mut calls = 0;
    let result: Result<u32, String> = with_backoff(3, || {
        calls += 1;
        let n = calls;
        async move {
            if n < 2 {
                Err("temporary".to_string())
            } else {
                Ok(n)
            }
        }
    })
    .await;
    assert_eq!(result, Ok(2));
    assert_eq!(calls, 2);
}

#[tokio::test]
async fn backoff_returns_the_last_error() {
    let mut calls = 0;
    let result: Result<(), String> = with_backoff(2, || {
        calls += 1;
        let n = calls;
        async move { Err(format!("failure {n}")) }
    })
    .await;
    assert_eq!(result, Err("failure 2".to_string()));
    assert_eq!(calls, 2);
}

#[tokio::test]
async fn zero_attempts_still_runs_once() {
    let mut calls = 0;
    let result: Result<(), &str> = with_backoff(0, || {
        calls += 1;
        async { Err("nope") }
    })
    .await;
    assert_eq!(result, Err("nope"));
    assert_eq!(calls, 1);
}
