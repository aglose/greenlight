//! The cases of a test on every core.

/// `f` of each item, on as many threads as the machine has cores: the results, in the items'
/// order. `f` is also given the number of the thread it runs on, for what two cases at once must
/// not share (a directory one of them writes). A panic in `f`, such as a failed assertion, fails
/// the test that called this.
pub fn each<T: Sync, R: Send>(items: &[T], f: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(items.len());
    let mut results: Vec<(usize, R)> = std::thread::scope(|scope| {
        let (next, f) = (&next, &f);
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                scope.spawn(move || {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break done };
                        done.push((i, f(worker, item)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect()
    });
    results.sort_by_key(|(i, _)| *i);
    assert_eq!(results.len(), items.len(), "a case was left out");
    results.into_iter().map(|(_, r)| r).collect()
}
