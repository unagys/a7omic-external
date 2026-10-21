use super::*;

#[derive(Default)]
struct FakeInput {
    events: Vec<String>,
}

impl InputSink for FakeInput {
    fn send_input(&mut self, request: InputRequest) -> Result<InputDispatchReceipt, String> {

        let InputRequest::MoveMouse { x, y } = request else {
            return Err("unexpected fake input request".to_string());
        };
        self.events.push(format!("move:{x},{y}"));
        Ok(InputDispatchReceipt::MouseMoved)

    }
}

fn accelerated_settings() -> BladeBallAutoCurveSettings {

    BladeBallAutoCurveSettings {
        mode: BladeBallAutoCurveMode::Accelerated,
        customize_angle: true,
        accelerated_y: 100.0,
        camera_sensitivity: 0.2,
        ..Default::default()
    }

}

#[test]
fn curve_moves_parries_and_restores_in_order() {

    let mut runtime = CurveRuntime::default();
    let mut input = FakeInput::default();
    let outcome = runtime.execute(
        &mut input,
        &accelerated_settings(),
        |_| Ok::<(), ((), Option<String>)>(()),
        |input| {

            input.events.push("parry".to_string());
            Ok(true)

        },
    );

    assert_eq!(input.events, ["move:0,-100", "parry", "move:0,100"]);
    assert!(outcome.parry_accepted);
    assert!(outcome.restored);
    assert!(outcome.wait_ns.is_some_and(|elapsed| elapsed >= 10_000_000));

}

#[test]
fn curve_restores_after_parry_rejection() {

    let mut runtime = CurveRuntime::default();
    let mut input = FakeInput::default();
    let outcome = runtime.execute(
        &mut input,
        &accelerated_settings(),
        |_| Ok::<(), ((), Option<String>)>(()),
        |input| {

            input.events.push("parry".to_string());
            Err("parry rejected".to_string())

        },
    );

    assert_eq!(input.events, ["move:0,-100", "parry", "move:0,100"]);
    assert!(!outcome.parry_accepted);
    assert!(outcome.restored);
    assert_eq!(outcome.error().as_deref(), Some("parry rejected"));

}
