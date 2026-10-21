use super::*;

#[test]
fn recovered_engine_matches_mt19937_across_state_rollovers() {

    let mut random = Random::seeded(5489);
    let expected = [
        (0, 3_499_211_612),
        (1, 581_869_302),
        (226, 3_922_754_098),
        (227, 2_397_746_050),
        (622, 2_227_348_307),
        (623, 4_020_325_887),
        (624, 4_178_893_912),
        (625, 610_818_241),
        (1246, 2_862_235_859),
        (1247, 2_538_210_759),
        (1248, 358_555_951),
        (1249, 2_442_940_989),
    ];
    let mut expected = expected.into_iter().peekable();
    for index in 0..1250 {

        let value = random.next().unwrap();
        if expected.peek().is_some_and(|entry| entry.0 == index) {
            assert_eq!(value, expected.next().unwrap().1, "sample {index}");
        }

    }
    assert!(expected.next().is_none());

}

#[test]
fn curve_coordinates_use_the_recovered_product_mapping() {

    let mut random = Random::seeded(5489);
    for (x, y) in [(1259, -365), (1624, 335), (-1492, 469), (1654, -279)] {

        assert_eq!(random.between(-2000, 2000).unwrap(), x);
        assert_eq!(random.between(-500, 500).unwrap(), y);

    }
    assert!(random.between(1, -1).is_err());
    assert_eq!(random.between(7, 7).unwrap(), 7);

}

#[test]
fn multiplier_uses_the_high_24_bits_and_excludes_one() {

    let mut random = Random::seeded(5489);
    assert_eq!(random.unit().unwrap().to_bits(), 0x3f50_91bb);
    for _ in 0..1250 {
        assert!((0.0..1.0).contains(&random.unit().unwrap()));
    }

}
