use super::*;

#[derive(Default)]
pub(super) struct Attribute {
    cache: Option<crate::sdk::AttributeCache>,
    retry_at: Option<Instant>,
}

impl Attribute {
    pub(super) fn address(&mut self, model: Instance<'_>, name: &str, now: Instant) -> Option<usize> {

        if self.cache.is_none() && self.retry_at.is_some_and(|retry| now < retry) {
            return None;
        }

        let address = model.cached_attribute_address(name, &mut self.cache).ok().flatten();
        if address.is_some() {
            self.retry_at = None;
        } else {

            self.cache = None;
            self.retry_at = Some(now + missing_retry);

        }

        address

    }
}

#[derive(Default)]
pub(super) struct Frozen {
    scope: Option<((usize, usize, usize, usize), u64)>,
    real: Attribute,
    frozen: Attribute,
}

impl Frozen {
    pub(super) fn read(
        &mut self,
        process: &dyn ProcessIo,
        scope: Option<(usize, usize, usize, usize)>,
        generation: u64,
    ) -> bool {

        let Some((workspace, folder, ball, primitive)) = scope else {

            *self = Self::default();
            return false;

        };
        if self.scope != Some(((workspace, folder, ball, primitive), generation)) {

            *self = Self::default();
            self.scope = Some(((workspace, folder, ball, primitive), generation));

        }
        let attached = || {
            workspace != 0
                && folder != 0
                && ball != 0
                && primitive != 0
                && read_value::<usize>(process, folder + offsets::instance::parent())
                    .is_ok_and(|parent| parent == workspace)
                && read_value::<usize>(process, ball + offsets::instance::parent()).is_ok_and(|parent| parent == folder)
                && Instance::new(process, ball).primitive().ok().flatten() == Some(primitive)
        };
        if !attached() {

            *self = Self::default();
            return false;

        }
        let instance = Instance::new(process, ball);
        let now = Instant::now();
        let Some(real) = self.real.address(instance, "realBall", now) else {
            return false;
        };
        if !read_value::<u8>(process, real + attribute_value).is_ok_and(|value| value == 1) {
            return false;
        }
        let Some(frozen) = self.frozen.address(instance, "Frozen", now) else {
            return false;
        };
        // both slots must carry the verified boolean tag.
        let same_type = read_value::<usize>(process, real + 0x10)
            .ok()
            .zip(read_value::<usize>(process, frozen + 0x10).ok())
            .is_some_and(|(real, frozen)| real != 0 && real == frozen);
        same_type && read_value::<u8>(process, frozen + attribute_value).is_ok_and(|value| value == 1) && attached()

    }
}

#[derive(Default)]
pub(super) struct Telekinesis {
    scope: Option<(usize, usize, u64)>,
    attributes: std::collections::HashMap<(PlayerKey, usize), Attribute>,
}

impl Telekinesis {
    pub(super) fn read(
        &mut self,
        process: &dyn ProcessIo,
        casters: Option<&(usize, usize, Arc<[PlayerSnapshot]>)>,
        generation: u64,
        local: Option<&PlayerSnapshot>,
    ) -> Option<(PlayerKey, usize)> {

        let Some((workspace, alive, players)) = casters else {

            *self = Self::default();
            return None;

        };
        if self.scope != Some((*workspace, *alive, generation)) {

            *self = Self::default();
            self.scope = Some((*workspace, *alive, generation));

        }
        self.attributes.retain(|(key, model), _| {
            players.iter().chain(local).any(|player| {
                player.key == *key && player.character_address == *model
            })
        });
        let now = Instant::now();
        let now_ms = unix_ms();
        let mut active = None;
        for player in players.iter().chain(local).filter(|player| caster_current(player, now_ms)) {

            let model = player.character_address;
            let identity = (player.key, model);
            let instance = Instance::new(process, model);
            let attached = || {
                *workspace != 0
                    && *alive != 0
                    && read_value::<usize>(process, *alive + offsets::instance::parent())
                        .is_ok_and(|parent| parent == *workspace)
                    && read_value::<usize>(process, model + offsets::instance::parent())
                        .is_ok_and(|parent| parent == *alive)
                    && (player.bot
                        || Instance::new(process, player.address)
                            .model()
                            .ok()
                            .flatten()
                            .is_some_and(|character| character.address == model))
            };
            if !attached() {

                self.attributes.remove(&identity);
                continue;

            }
            let attribute = self.attributes.entry(identity).or_default();
            let detected = attribute
                .address(instance, "Ability", now)
                .and_then(|address| instance.attribute_string_at(address).ok())
                .is_some_and(|ability| ability == "Telekinesis");
            if !attached() {
                self.attributes.remove(&identity);
            } else if detected {
                active = Some(identity);
            }

        }
        active

    }
}

pub(super) fn caster_current(player: &PlayerSnapshot, now_ms: u64) -> bool {

    player.character_address != 0
        && player.health.is_finite()
        && player.health > 0.0
        && now_ms
            .checked_sub(player.updated_at_ms)
            .is_some_and(|age| {
            age <= crate::games::bladeball::target::target_max_age_ms
        })

}
