//! The Running table as a [`Stream`] source: a full snapshot for each new subscriber, then
//! only what changed (spec §8: "diffs only over IPC").

use std::collections::HashMap;
use std::time::Duration;

use fp_model::{ProcessInfo, ProcessMessage};
use fp_platform::ProcessLister;

use crate::stream::{Source, Stream};

pub struct ProcessSource {
    lister: Box<dyn ProcessLister>,
    previous: HashMap<u32, ProcessInfo>,
}

/// The rows subscribers currently hold.
#[derive(Default)]
pub struct ProcessMemory {
    rows: HashMap<u32, ProcessInfo>,
    complete: bool,
}

/// Rows that are new or changed, and pids that are gone, between two lists.
pub fn diff(previous: &HashMap<u32, ProcessInfo>, current: &HashMap<u32, ProcessInfo>) -> (Vec<ProcessInfo>, Vec<u32>) {
    let upserts = current
        .values()
        .filter(|row| previous.get(&row.pid) != Some(*row))
        .cloned()
        .collect();
    let mut removed: Vec<u32> = previous.keys().filter(|pid| !current.contains_key(pid)).copied().collect();
    removed.sort_unstable();
    (upserts, removed)
}

impl Source for ProcessSource {
    type Msg = ProcessMessage;
    type Memory = ProcessMemory;

    fn prime(&mut self) {
        self.lister.prime();
    }

    fn tick(&mut self) -> ProcessMessage {
        match self.lister.list() {
            Ok(list) => {
                let current: HashMap<u32, ProcessInfo> = list.into_iter().map(|p| (p.pid, p)).collect();
                let (upserts, removed) = diff(&self.previous, &current);
                self.previous = current;
                ProcessMessage::Diff { upserts, removed }
            }
            Err(message) => ProcessMessage::Error { message },
        }
    }

    fn remember(memory: &mut ProcessMemory, msg: &ProcessMessage) {
        if let ProcessMessage::Diff { upserts, removed } = msg {
            for pid in removed {
                memory.rows.remove(pid);
            }
            for row in upserts {
                memory.rows.insert(row.pid, row.clone());
            }
            memory.complete = true;
        }
    }

    fn welcome(memory: &ProcessMemory) -> ProcessMessage {
        ProcessMessage::Snapshot { processes: memory.rows.values().cloned().collect(), complete: memory.complete }
    }
}

pub type ProcessStream = Stream<ProcessSource>;

pub fn process_stream(lister: Box<dyn ProcessLister>, interval: Duration) -> ProcessStream {
    Stream::new("processes", ProcessSource { lister, previous: HashMap::new() }, ProcessMemory::default(), interval)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::test_support::{eventually, VecSink};
    use fp_platform::mock::{process, MockLister};

    fn map(rows: &[ProcessInfo]) -> HashMap<u32, ProcessInfo> {
        rows.iter().map(|r| (r.pid, r.clone())).collect()
    }

    #[test]
    fn diff_sends_only_changes() {
        let before = map(&[process(1, "a", 0), process(2, "b", 50), process(3, "c", 0)]);
        let after = map(&[process(1, "a", 0), process(2, "b", 75), process(4, "d", 0)]);
        let (mut upserts, removed) = diff(&before, &after);
        upserts.sort_by_key(|r| r.pid);
        assert_eq!(upserts.iter().map(|r| r.pid).collect::<Vec<_>>(), [2, 4]);
        assert_eq!(removed, [3]);
        let (none, gone) = diff(&after, &after);
        assert!(none.is_empty() && gone.is_empty());
    }

    #[test]
    fn subscribers_get_a_snapshot_then_diffs_and_late_ones_see_the_current_rows() {
        let frames = vec![
            vec![process(1, "a", 0), process(2, "b", 10)],
            vec![process(1, "a", 0), process(2, "b", 20)],
        ];
        let stream = process_stream(Box::new(MockLister::new(frames)), Duration::from_millis(10));
        let first: VecSink<ProcessMessage> = VecSink::default();
        stream.subscribe(Box::new(first.clone()));
        eventually("two diffs", || first.got.lock().unwrap().len() >= 3);
        {
            let got = first.got.lock().unwrap();
            assert_eq!(got[0], ProcessMessage::Snapshot { processes: vec![], complete: false });
            let ProcessMessage::Diff { upserts, .. } = &got[1] else { panic!("diff expected") };
            assert_eq!(upserts.len(), 2, "first diff carries every row");
            let ProcessMessage::Diff { upserts, removed } = &got[2] else { panic!("diff expected") };
            assert_eq!((upserts.len(), removed.len()), (1, 0), "then only the changed row");
        }
        let late: VecSink<ProcessMessage> = VecSink::default();
        stream.subscribe(Box::new(late.clone()));
        let got = late.got.lock().unwrap();
        let ProcessMessage::Snapshot { processes, complete } = &got[0] else { panic!("snapshot expected") };
        assert!(*complete);
        assert_eq!(processes.len(), 2);
    }

    #[test]
    fn errors_are_reported_not_hidden() {
        let stream = process_stream(Box::new(MockLister::new(vec![])), Duration::from_millis(10));
        let sink: VecSink<ProcessMessage> = VecSink::default();
        stream.subscribe(Box::new(sink.clone()));
        eventually("error", || sink.got.lock().unwrap().iter().any(|m| matches!(m, ProcessMessage::Error { .. })));
    }
}
