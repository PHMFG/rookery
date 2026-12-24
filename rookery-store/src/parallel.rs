use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub type ProgressFn<'a> = &'a (dyn Fn(usize, usize) + Sync);

pub fn in_parallel<T: Sync, R: Send>(
    list: &[T],
    progress: ProgressFn<'_>,
    run: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let thread_count = thread::available_parallelism()
        .map_or(4, usize::from)
        .min(list.len());
    let work = || {
        let mut replies = Vec::new();
        loop {
            let number = next.fetch_add(1, Ordering::Relaxed);
            let Some(element) = list.get(number) else {
                return replies;
            };
            replies.push((number, run(element)));
            progress(done.fetch_add(1, Ordering::Relaxed) + 1, list.len());
        }
    };
    let mut replies: Vec<(usize, R)> = thread::scope(|scope| {
        let tasks: Vec<_> = (0..thread_count).map(|_| scope.spawn(work)).collect();
        tasks
            .into_iter()
            .flat_map(|task| match task.join() {
                Ok(part) => part,
                Err(crash) => std::panic::resume_unwind(crash),
            })
            .collect()
    });
    replies.sort_by_key(|(number, _)| *number);
    replies.into_iter().map(|(_, reply)| reply).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies_come_out_in_list_order() {
        let list: Vec<usize> = (0..500).collect();
        let doubled = in_parallel(&list, &|_, _| {}, |number| number * 2);
        assert!(
            doubled
                .iter()
                .enumerate()
                .all(|(position, value)| *value == position * 2)
        );
    }
}
