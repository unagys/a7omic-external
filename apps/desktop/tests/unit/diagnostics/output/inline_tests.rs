use super::*;

#[test]
fn repeated_entries_coalesce_without_hiding_the_repeat_count() {

    let output = OutputLog::new(4);
    let first = output.record(OutputLevel::Warning, "runtime", "retrying");
    let repeated = output.record(OutputLevel::Warning, "runtime", "retrying");
    let snapshot = output.snapshot();

    assert_eq!(first.sequence, repeated.sequence);
    assert_eq!(snapshot.entries.len(), 1);
    assert_eq!(snapshot.entries[0].repeat_count, 2);

}

#[test]
fn capacity_and_clear_are_bounded() {

    let output = OutputLog::new(2);
    output.record(OutputLevel::Info, "app", "one");
    output.record(OutputLevel::Info, "app", "two");
    output.record(OutputLevel::Error, "runtime", "three");
    let snapshot = output.snapshot();

    assert_eq!(snapshot.entries.len(), 2);
    assert_eq!(snapshot.entries[0].message, "two");
    assert_eq!(snapshot.dropped, 1);
    assert!(output.clear().entries.is_empty());
    assert_eq!(output.snapshot().dropped, 0);

}

#[test]
fn text_export_includes_level_source_and_repeats() {

    let output = OutputLog::new(2);
    output.record(OutputLevel::Debug, "runtime", "attached");
    output.record(OutputLevel::Debug, "runtime", "attached");
    let text = output.text();

    assert!(text.contains("[Debug] [runtime] attached x2"));

}
