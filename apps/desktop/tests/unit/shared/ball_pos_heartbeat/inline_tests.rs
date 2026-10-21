use super::*;

#[test]
fn emits_immediately_then_every_fifty_milliseconds() {

    let started = Instant::now();
    let mut heartbeat = BallPosHeartbeat::new(started);

    assert!(heartbeat.due(started));
    assert!(!heartbeat.due(started + Duration::from_millis(49)));
    assert!(heartbeat.due(started + Duration::from_millis(50)));

}
