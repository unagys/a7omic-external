use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

struct MatrixReader {
    reads: AtomicUsize,
    matrix: Option<Mat4>,
}

impl ProcessIo for MatrixReader {
    fn read_bytes(&self, _address: usize, buffer: &mut [u8]) -> Result<(), ProcessError> {

        self.reads.fetch_add(1, Ordering::Relaxed);
        let matrix = self.matrix.ok_or(ProcessError::NotFound)?;
        buffer.copy_from_slice(bytemuck::bytes_of(&matrix));
        Ok(())

    }
}

#[test]
fn metrics_only_frames_do_not_read_the_camera() {

    let reader = MatrixReader { reads: AtomicUsize::new(0), matrix: None };
    let mut settings = AppSettings::default();
    settings.application.preferences.behavior.display_fps = true;
    settings.application.preferences.behavior.display_ping = true;

    for _ in 0..500 {
        assert_eq!(frame_matrix(&reader, 0x1000, &settings).unwrap().data, Mat4::default().data);
    }
    assert_eq!(reader.reads.load(Ordering::Relaxed), 0);

}

#[test]
fn projected_frames_read_the_current_camera_and_preserve_failures() {

    let matrix = Mat4 { data: [1.0; 16] };
    let reader = MatrixReader { reads: AtomicUsize::new(0), matrix: Some(matrix) };
    let missing = MatrixReader { reads: AtomicUsize::new(0), matrix: None };
    let consumers: [fn(&mut AppSettings); 3] = [
        |settings| settings.esp.enabled = true,
        |settings| settings.ball_stats.debug_target = true,
        |settings| settings.ball_stats.parry_visualizer = true,
    ];
    for enable in consumers {

        let mut settings = AppSettings::default();
        enable(&mut settings);
        assert_eq!(frame_matrix(&reader, 0x1000, &settings).unwrap().data, matrix.data);
        assert!(frame_matrix(&missing, 0x1000, &settings).is_err());

    }
    assert_eq!(reader.reads.load(Ordering::Relaxed), 3);
    assert_eq!(missing.reads.load(Ordering::Relaxed), 3);

    let mut settings = AppSettings::default();
    settings.esp.enabled = true;
    assert!(frame_matrix(&reader, usize::MAX, &settings).is_err());
    assert_eq!(reader.reads.load(Ordering::Relaxed), 3);

}

#[test]
fn combat_uses_fresh_game_fps_and_a_conservative_stale_fallback() {

    let now = std::time::Instant::now();
    assert_eq!(combat_frame_fps(Some(60.0), Some(now), now), (60.0, "game"));
    assert_eq!(
        combat_frame_fps(Some(240.0), Some(now), now),
        (240.0, "game")
    );
    assert_eq!(
        combat_frame_fps(Some(240.0), Some(now - Duration::from_millis(251)), now),
        (60.0, "fallback_60")
    );
    assert_eq!(combat_frame_fps(None, None, now), (60.0, "fallback_60"));

}
