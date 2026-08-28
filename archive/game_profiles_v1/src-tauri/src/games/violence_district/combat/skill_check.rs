use crate::games::violence_district::reader::QteSnapshot;

pub(crate) fn should_press(snapshot: QteSnapshot, tolerance: f32, fired: bool) -> bool {
    snapshot.active
        && snapshot.mapped
        && !fired
        && snapshot
            .delta_degrees
            .is_some_and(|delta| delta <= tolerance)
}
