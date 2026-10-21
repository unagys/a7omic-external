use super::*;
use std::time::Duration;

#[test]
fn floor_selection_holds_the_map_through_noisy_support() {

    let mut selection = FloorSelection::default();
    let observed = Instant::now();

    assert_eq!(selection.update(Some(28.0), 31.0, observed), Some(28.0));
    assert_eq!(
        selection.update(None, 31.0, observed + Duration::from_millis(100)),
        Some(28.0)
    );
    assert_eq!(
        selection.update(Some(29.5), 32.5, observed + Duration::from_millis(200)),
        Some(28.0)
    );
    assert_eq!(
        selection.update(Some(29.5), 32.5, observed + Duration::from_millis(300)),
        Some(29.5)
    );
    assert_eq!(
        selection.update(Some(12.0), 15.0, observed + Duration::from_millis(400)),
        Some(12.0)
    );

}

#[test]
fn map_selection_holds_the_current_map_through_unstable_world_observations() {

    let mut selection = MapSelection::default();
    let current = [1, 2, 3, 4].map(|address| WorldEntityKey { address, generation: 1 });
    assert_eq!(
        selection.update(Some(("map-a", 1)), current.iter().copied()),
        Some("map-a")
    );
    for (candidate, sequence, addresses) in [
        ("map-b", 2, [1, 2, 3, 5]),
        ("map-c", 3, [1, 2, 3, 6]),
        ("map-c", 4, [1, 2, 3, 7]),
    ] {

        let entities = addresses.map(|address| WorldEntityKey { address, generation: 1 });
        assert_eq!(
            selection.update(Some((candidate, sequence)), entities.iter().copied()),
            Some("map-a")
        );

    }

    for (candidate, sequence, expected) in [("map-d", 5, "map-a"), ("map-e", 6, "map-a"), ("map-f", 7, "map-d")] {

        let replacement = [10, 11, 12, 13].map(|address| WorldEntityKey { address, generation: 1 });
        assert_eq!(
            selection.update(Some((candidate, sequence)), replacement.iter().copied()),
            Some(expected)
        );

    }

}

#[test]
fn unchanged_geometry_keeps_its_revision() {

    let current = Geometry {
        epoch: 1,
        revision: 41,
        map_key: "map".into(),
        cache_key: "same".into(),
        floor_y: 28.0,
        ..Default::default()
    };
    let same = Geometry {
        epoch: 1,
        map_key: "map".into(),
        cache_key: "same".into(),
        floor_y: 28.0,
        ..Default::default()
    };
    let changed = Geometry {
        epoch: 1,
        map_key: "map".into(),
        cache_key: "changed".into(),
        floor_y: 28.0,
        ..Default::default()
    };
    let mut revision = 41;

    assert_eq!(select_revision(&mut revision, Some(&current), &same), 41);
    assert_eq!(select_revision(&mut revision, Some(&current), &changed), 42);

}
