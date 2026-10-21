use std::fs;
use std::path::PathBuf;

use super::*;

struct Cleanup([PathBuf; 2]);

impl Drop for Cleanup {
    fn drop(&mut self) {

        for path in &self.0 {
            let _ = fs::remove_file(path);
        }

    }
}

#[test]
fn bounded_writer_serializes_rows_off_the_caller() {

    let stamp = format!("{}-{}", std::process::id(), unix_ms());
    let telemetry = std::env::temp_dir().join(format!("fatomic-{stamp}-telemetry.jsonl"));
    let deaths = std::env::temp_dir().join(format!("fatomic-{stamp}-deaths.jsonl"));
    let _cleanup = Cleanup([telemetry.clone(), deaths.clone()]);
    let mut writer = RecorderWriter::start(File::create(&telemetry).unwrap(), File::create(&deaths).unwrap()).unwrap();
    writer
        .push_sample(Arc::new(RecorderSample {
            at_ms: 1,
            focused: true,
            ball: BallTelemetryDto::default(),
            world: RecorderWorldDto {
                local_position: Vec3::default(),
                local_position_available: true,
                ping_ms: None,
                players: Vec::new(),
            },
        }))
        .unwrap();
    writer.push_input(InputEvent { at_ms: 2, action: "parry".to_string(), down: true }).unwrap();

    assert!(writer.finish().unwrap() > 0);
    let rows = fs::read_to_string(&telemetry).unwrap();
    assert!(rows.contains("\"kind\":\"sample\""));
    assert!(rows.contains("\"kind\":\"input\""));
    assert!(rows.contains("\"local_position_available\":true"));

}
