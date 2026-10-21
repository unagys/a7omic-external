use super::*;

#[test]
fn includes_scp_observer_status() {

    let external = external_features::Config { npc: true, ..Default::default() };
    let state = external_features::State {
        scp_esp: "2 current SCP models; allegiance is unknown".into(),
        ..Default::default()
    };

    assert_eq!(
        external_statuses(external, &state),
        ["SCP: 2 current SCP models; allegiance is unknown"]
    );

}
