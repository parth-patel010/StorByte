use super::PrefetchEngine;
use crate::stream_seal::{prefetch_base_window, prefetch_grow_after, prefetch_max_window};

/// Reads blocks 0..=last in order and returns the final window.
fn read_through(engine: &PrefetchEngine, file_id: &str, last: u64) -> u32 {
    (0..=last).fold(0, |_, block| engine.observe(file_id, block))
}

fn hits_to_grow() -> u64 {
    u64::from(prefetch_grow_after().max(1))
}

#[test]
fn starts_with_the_base_window() {
    let engine = PrefetchEngine::new();
    assert_eq!(engine.observe("file", 7), prefetch_base_window());
}

#[test]
fn grows_after_enough_sequential_reads() {
    let engine = PrefetchEngine::new();
    let window = read_through(&engine, "file", hits_to_grow());
    let expected = (prefetch_base_window() + 1).min(prefetch_max_window());
    assert_eq!(window, expected);
}

#[test]
fn never_grows_past_the_maximum() {
    let engine = PrefetchEngine::new();
    let last = hits_to_grow() + u64::from(prefetch_max_window()) + 10;
    assert_eq!(read_through(&engine, "file", last), prefetch_max_window());
}

#[test]
fn rereading_a_block_does_not_change_the_window() {
    let engine = PrefetchEngine::new();
    for _ in 0..hits_to_grow() + 5 {
        assert_eq!(engine.observe("file", 3), prefetch_base_window());
    }
}

#[test]
fn a_random_jump_resets_the_window() {
    let engine = PrefetchEngine::new();
    read_through(&engine, "file", hits_to_grow() + 3);
    assert_eq!(engine.observe("file", 10_000), prefetch_base_window());
}

#[test]
fn tracks_files_independently() {
    let engine = PrefetchEngine::new();
    read_through(&engine, "a", hits_to_grow() + 3);
    assert_eq!(engine.observe("b", 0), prefetch_base_window());
}

#[test]
fn reset_file_forgets_the_history() {
    let engine = PrefetchEngine::new();
    let last = hits_to_grow() + 3;
    read_through(&engine, "file", last);
    engine.reset_file("file");
    assert_eq!(engine.observe("file", last + 1), prefetch_base_window());
}
