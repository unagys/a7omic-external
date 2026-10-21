use super::*;

#[test]
fn changing_the_player_rejects_the_previous_qte() {

    let observer = GeneratorSkillCheckObserver {
        mailbox: Arc::new(GeneratorSkillCheckMailbox::default()),
        running: Arc::new(AtomicBool::new(false)),
        thread: None,
    };
    let player = PlayerKey { player_address: 0x1000, generation: 1 };
    assert!(observer.refresh(player, 0x3000).is_none());
    observer.mailbox.result.publish(GeneratorSkillCheckObservation {
        player,
        character: 0x3000,
        active: true,
        generation: 7,
        mapped: true,
        observed_at: Some(Instant::now()),
        ..Default::default()
    });
    let next = PlayerKey { player_address: 0x2000, generation: 1 };
    assert!(observer.refresh(next, 0x3000).is_none());

}
