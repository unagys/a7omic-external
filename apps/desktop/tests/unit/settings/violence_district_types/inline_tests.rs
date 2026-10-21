use super::*;

#[test]
fn implemented_world_leases_are_reachable() {

    let mut settings = ViolenceDistrictSettings::default();
    settings.world.fullbright = true;
    settings.world.no_fog = true;
    settings.world.third_person = true;

    assert_eq!(settings.validate(), Ok(()));

}

#[test]
fn unavailable_world_and_lab_toggles_fail_closed() {

    let mut settings = ViolenceDistrictSettings::default();
    settings.world.shift_lock = true;
    assert!(settings.validate().is_err());

    settings.world.shift_lock = false;
    settings.lab.teleport_generator = true;
    assert!(settings.validate().is_err());

}
