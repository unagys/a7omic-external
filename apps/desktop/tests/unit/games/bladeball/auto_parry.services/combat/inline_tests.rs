use super::super::reader::BallSnapshot;
use super::*;
use crate::settings::BladeBallTriggerSettings;

#[test]
fn suspend_clears_counter_and_trigger_latches() {

    let now = Instant::now();
    let settings = BladeBallTriggerSettings::default();
    let generation = BallGeneration {
        trigger_ball: Some(BallSnapshot {
            ball: 7,
            real_ball: true,
            target: "local".into(),
            ..Default::default()
        }),
        singularity_active: Some(false),
        ..Default::default()
    };
    let mut runtime = CombatRuntime::default();
    runtime.counter.increment();

    assert_eq!(
        runtime
            .trigger
            .evaluate(Some(&generation), &settings, false, now, || Ok(0))
            .status,
        CombatStatus::Ready
    );
    assert_eq!(
        runtime
            .trigger
            .evaluate(Some(&generation), &settings, false, now, || Ok(0))
            .status,
        CombatStatus::Latched
    );

    runtime.suspend();

    assert_eq!(runtime.counter.value, 0);
    assert_eq!(
        runtime
            .trigger
            .evaluate(Some(&generation), &settings, false, now, || Ok(0))
            .status,
        CombatStatus::Ready
    );

}
