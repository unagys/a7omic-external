use super::*;

impl ReadCache {
    pub(crate) fn reset(&mut self) {
        self.workspace = 0;
        self.balls_folder = None;
        self.alive_folder = None;
        self.ball = None;
        self.ball_candidates.clear();
        self.ball_markers.clear();
        self.player = None;
        self.last_ball_scan = None;
        self.last_player_scan = None;
        self.clear_slashes_fury_counter();
        self.signals = None;
        self.aerodynamic = AerodynamicState::default();
    }

    pub(crate) fn read_slashes_fury_counter(
        &mut self,
        process: &dyn ProcessIo,
        ball: usize,
        character: usize,
        local_player: usize,
        wide_search: bool,
        now: Instant,
    ) -> Option<u8> {
        const __SCAN_INTERVAL: Duration = Duration::from_millis(40);

        if ball == 0 {
            self.clear_slashes_fury_counter();
            return None;
        }
        let scope = (ball, character, local_player);
        if self.slashes_fury_scope != scope {
            self.clear_slashes_fury_counter();
            self.slashes_fury_scope = scope;
            self.slashes_fury_ball = ball;
        }
        if self.slashes_fury_label.is_none()
            && let Some(reader) = &self.slashes_fury_reader
            && let Some((label, root)) = reader.poll(scope, now)
        {
            self.slashes_fury_label = Some(label);
            self.slashes_fury_label_root = Some(root);
        }
        if let Some(label) = self.slashes_fury_label {
            let visible = read_value::<u8>(process, label + offsets::gui_object::visible())
                .ok()
                .is_some_and(|visible| visible != 0);
            let observed = visible
                .then(|| read_string(process, label + offsets::gui_object::text()).ok())
                .flatten()
                .and_then(|value| parse_slashes_fury_counter(&value));
            if let Some(value) = resolve_fury_counter(self.slashes_fury_counter_value, observed) {
                if self.slashes_fury_counter_value == Some(35) && value < 35 {
                    self.slashes_fury_terminal_seen = false;
                }
                self.slashes_fury_counter_value = Some(value);
                if observed == Some(value) {
                    self.slashes_fury_counter_observed_at = Some(now);
                }
                self.slashes_fury_terminal_seen |= value >= 35;
                if observed.is_none() {
                    self.slashes_fury_label = None;
                    self.slashes_fury_label_root = None;
                    self.slashes_fury_scanned_at = Some(now);
                }
                return Some(value);
            }
            self.slashes_fury_label = None;
            self.slashes_fury_label_root = None;
        }
        let scan_interval = if self.slashes_fury_terminal_seen {
            Duration::from_millis(250)
        } else {
            __SCAN_INTERVAL
        };
        if self
            .slashes_fury_scanned_at
            .is_some_and(|scanned_at| now.saturating_duration_since(scanned_at) < scan_interval)
        {
            return recent_fury_counter(
                self.slashes_fury_counter_value,
                self.slashes_fury_counter_observed_at,
                now,
            );
        }
        self.slashes_fury_scanned_at = Some(now);

        if let Some(reader) = &self.slashes_fury_reader {
            reader.request(scope, wide_search);
        }
        recent_fury_counter(
            self.slashes_fury_counter_value,
            self.slashes_fury_counter_observed_at,
            now,
        )
    }

    pub(crate) fn clear_slashes_fury_counter(&mut self) {
        self.slashes_fury_ball = 0;
        self.slashes_fury_label = None;
        self.slashes_fury_label_root = None;
        self.slashes_fury_counter_value = None;
        self.slashes_fury_counter_observed_at = None;
        self.slashes_fury_scope = (0, 0, 0);
        if let Some(reader) = &self.slashes_fury_reader {
            reader.clear();
        }
        self.slashes_fury_scanned_at = None;
        self.slashes_fury_terminal_seen = false;
    }

    pub(crate) fn read_player(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_player: usize,
        now: Instant,
    ) -> Result<Option<PlayerState>, String> {
        if workspace == 0 || local_player == 0 {
            self.player = None;
            return Ok(None);
        }
        if self.workspace != workspace {
            self.reset();
            self.workspace = workspace;
        }
        let player = Instance::new(process, local_player);
        let name = self
            .player
            .as_ref()
            .filter(|cached| cached.local_player == local_player)
            .map(|cached| cached.name.clone())
            .unwrap_or(player.name().map_err(|error| error.to_string())?);
        let direct_model = player.model().ok().flatten();
        let cached_model = self
            .player
            .as_ref()
            .filter(|cached| cached.local_player == local_player)
            .map(|cached| Instance::new(process, cached.model));
        let live_model = direct_model
            .and_then(|model| model_alive_parent(model).map(|parent| (model, parent)))
            .or_else(|| {
                cached_model
                    .and_then(|model| model_alive_parent(model).map(|parent| (model, parent)))
            })
            .or_else(|| self.find_alive_model(process, workspace, &name, now));

        if let Some((model, alive_parent)) = live_model {
            let rebuild = self.player.as_ref().is_none_or(|cached| {
                cached.local_player != local_player
                    || cached.model != model.address
                    || cached.alive_parent != Some(alive_parent)
                    || (cached.root_primitive.is_none() && cached.parry_primitive.is_none())
                    || now
                        .checked_duration_since(cached.validated_at)
                        .is_some_and(|elapsed| elapsed >= __CACHE_VALIDATION)
            });
            if rebuild {
                self.player = Some(build_player_cache(process, player, model, now)?);
            }
        };

        let Some(cached) = self.player.as_mut() else {
            return Ok(Some(PlayerState {
                name,
                model: 0,
                alive: false,
                position: None,
                collider_size: None,
                collider_rotation: None,
                fallback_radius: __FALLBACK_PLAYER_RADIUS,
            }));
        };
        if cached.local_player != local_player {
            self.player = None;
            return Ok(Some(PlayerState {
                name,
                model: 0,
                alive: false,
                position: None,
                collider_size: None,
                collider_rotation: None,
                fallback_radius: __FALLBACK_PLAYER_RADIUS,
            }));
        }
        let model_instance = Instance::new(process, cached.model);
        let parent = model_instance.parent().ok().flatten();
        if cached.alive_parent.is_none()
            && let Some(parent) = parent
            && parent.name().unwrap_or_default() == "Alive"
        {
            cached.alive_parent = Some(parent.address);
        }
        let alive = parent
            .zip(cached.alive_parent)
            .is_some_and(|(parent, alive_parent)| parent.address == alive_parent);
        if !alive {
            return Ok(Some(PlayerState {
                name: cached.name.clone(),
                model: cached.model,
                alive: false,
                position: None,
                collider_size: cached.collider_size,
                collider_rotation: None,
                fallback_radius: cached
                    .collider_size
                    .map(half_diagonal)
                    .unwrap_or(__FALLBACK_PLAYER_RADIUS)
                    .clamp(4.0, 10.0),
            }));
        }
        let position = cached
            .root_primitive
            .and_then(|primitive| {
                read_primitive_vec(process, primitive, offsets::primitive::position())
            })
            .or_else(|| {
                cached.parry_primitive.and_then(|primitive| {
                    read_primitive_vec(process, primitive, offsets::primitive::position())
                })
            });
        let collider_rotation = cached.root_primitive.and_then(|primitive| {
            read_value::<Mat3>(process, primitive + offsets::primitive::rotation())
                .ok()
                .filter(|value| physics::valid_rotation(*value))
        });
        Ok(Some(PlayerState {
            name: cached.name.clone(),
            model: cached.model,
            alive,
            position,
            collider_size: cached.collider_size,
            collider_rotation,
            fallback_radius: cached
                .collider_size
                .map(half_diagonal)
                .unwrap_or(__FALLBACK_PLAYER_RADIUS)
                .clamp(4.0, 10.0),
        }))
    }

    pub(crate) fn find_alive_model<'a>(
        &mut self,
        process: &'a dyn ProcessIo,
        workspace: usize,
        name: &str,
        now: Instant,
    ) -> Option<(Instance<'a>, usize)> {
        if self.last_player_scan.is_some_and(|last| {
            now.checked_duration_since(last)
                .is_some_and(|elapsed| elapsed < __PLAYER_RECOVERY_SCAN)
        }) {
            return None;
        }
        self.last_player_scan = Some(now);

        let cached_folder = self.alive_folder.and_then(|address| {
            let folder = Instance::new(process, address);
            let valid = folder.parent().ok().flatten().is_some_and(|parent| {
                parent.address == workspace && folder.name().unwrap_or_default() == "Alive"
            });
            valid.then_some(folder)
        });
        let folder = cached_folder.or_else(|| {
            Instance::new(process, workspace)
                .find_child("Alive")
                .ok()
                .flatten()
        })?;
        self.alive_folder = Some(folder.address);
        let model = folder.find_child(name).ok().flatten()?;
        Some((model, folder.address))
    }

    pub(crate) fn read_ball(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        local_name: Option<&str>,
        now: Instant,
    ) -> Result<Option<BallState>, String> {
        if workspace == 0 {
            self.reset();
            return Ok(None);
        }
        if self.workspace != workspace {
            self.reset();
            self.workspace = workspace;
        }
        let folder = match self.balls_folder {
            Some(address) => address,
            None => {
                let workspace = Instance::new(process, workspace);
                let Some(folder) = workspace
                    .find_child("Balls")
                    .map_err(|error| error.to_string())?
                else {
                    return Ok(None);
                };
                self.balls_folder = Some(folder.address);
                folder.address
            }
        };

        let mut current = self
            .ball
            .as_mut()
            .and_then(|cached| read_cached_ball(process, cached, now).ok().flatten());
        if current.is_none() {
            self.ball = None;
        }
        let other_target = current.as_ref().is_some_and(|ball| {
            local_name.is_some_and(|name| !ball.target.is_empty() && ball.target != name)
        });
        let mut should_scan = self.ball.is_none()
            || (other_target
                && self.last_ball_scan.is_none_or(|last| {
                    now.checked_duration_since(last)
                        .is_some_and(|elapsed| elapsed >= __OTHER_TARGET_SCAN)
                }));
        if should_scan && let Some(ball) = current.as_ref() {
            let children = Instance::new(process, folder)
                .children()
                .map_err(|error| error.to_string())?;
            if children.len() == 1 && children[0].address == ball.address {
                self.last_ball_scan = Some(now);
                should_scan = false;
            }
        }
        if should_scan {
            self.last_ball_scan = Some(now);
            self.ball = scan_ball(
                process,
                folder,
                local_name,
                now,
                &mut self.ball_candidates,
                &mut self.ball_markers,
            )?;
            current = self
                .ball
                .as_mut()
                .and_then(|cached| read_cached_ball(process, cached, now).ok().flatten());
        }
        Ok(current)
    }

    pub(crate) fn read_signals(
        &mut self,
        process: &dyn ProcessIo,
        workspace: usize,
        model: usize,
        ball: usize,
        local_position: Vec3,
        aerodynamic_enabled: bool,
        now: Instant,
    ) -> SpecialSignals {
        if let Some(cached) = self.signals
            && cached.workspace == workspace
            && cached.model == model
            && cached.ball == ball
            && cached.aerodynamic_enabled == aerodynamic_enabled
            && now
                .checked_duration_since(cached.scanned_at)
                .is_some_and(|elapsed| elapsed < __SIGNAL_SCAN)
        {
            return cached.signals;
        }

        let runtime = find_runtime(process, workspace);
        let tornado = runtime.and_then(|runtime| {
            runtime
                .find_child("Tornado")
                .ok()
                .flatten()
                .map(|instance| instance.address)
        });
        let alive = Instance::new(process, workspace)
            .find_child("Alive")
            .ok()
            .flatten()
            .map(|instance| instance.address);
        self.alive_folder = alive;
        let signals = SpecialSignals {
            singularity: singularity_active(process, model),
            aerodynamic_slash: self.aerodynamic.update(
                process,
                ball,
                tornado,
                aerodynamic_enabled,
                now,
            ),
            phantom: phantom_active(process, runtime),
            pulse: nearest_pulse_active(process, alive, model, local_position),
            ..Default::default()
        };
        self.signals = Some(SignalCache {
            workspace,
            model,
            ball,
            aerodynamic_enabled,
            scanned_at: now,
            signals,
        });
        signals
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FuryCounterCandidate {
    pub(super) value: u8,
    pub(super) score: u16,
    pub(super) strong_context: bool,
    pub(super) decisive: bool,
}

pub(super) fn fury_counter_candidate(
    label: Instance<'_>,
    root: usize,
    root_score: u16,
    text: &str,
) -> Option<FuryCounterCandidate> {
    let value = parse_slashes_fury_counter(text)?;
    let explicit_total = text.trim().ends_with("/35");
    let mut score = root_score + u16::from(explicit_total) * 300;
    let mut named_context = false;
    let mut billboard = false;
    let mut current = Some(label);

    for _ in 0..6 {
        let Some(instance) = current else {
            break;
        };
        let name = instance.name().unwrap_or_default();
        let class = instance.class().unwrap_or_default();
        if fury_counter_name(&name) {
            named_context = true;
            score = score.saturating_add(180);
        }
        if class == "BillboardGui" {
            billboard = true;
            score = score.saturating_add(120);
        }
        if instance.address == root {
            break;
        }
        current = instance.parent().ok().flatten();
    }

    let strong_context = explicit_total || named_context;
    (strong_context || billboard).then_some(FuryCounterCandidate {
        value,
        score,
        strong_context,
        decisive: fury_counter_is_decisive(explicit_total, named_context, billboard),
    })
}

fn fury_counter_is_decisive(explicit_total: bool, named_context: bool, billboard: bool) -> bool {
    explicit_total || (billboard && named_context)
}

pub(super) fn fury_counter_progressed(
    previous: Option<u8>,
    observed: u8,
    strong_context: bool,
) -> bool {
    strong_context || previous.is_some_and(|previous| observed > previous && observed <= 35)
}

fn fury_counter_name(value: &str) -> bool {
    let normalized = value
        .chars()
        .filter(|value| value.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    ["slash", "fury", "counter", "count", "combo"]
        .iter()
        .any(|token| normalized.contains(token))
}

fn resolve_fury_counter(previous: Option<u8>, observed: Option<u8>) -> Option<u8> {
    match (previous, observed) {
        (Some(previous), Some(observed)) if previous < 35 && observed < previous => Some(previous),
        (Some(35), Some(observed)) => Some(observed),
        (_, Some(observed)) => Some(observed),
        (Some(previous), None) if previous >= 32 => Some(35),
        _ => None,
    }
}

fn recent_fury_counter(
    previous: Option<u8>,
    observed_at: Option<Instant>,
    now: Instant,
) -> Option<u8> {
    const __COUNTER_RECOVERY_AGE: Duration = Duration::from_millis(150);

    match previous {
        Some(value)
            if observed_at.is_some_and(|observed| {
                now.saturating_duration_since(observed) <= __COUNTER_RECOVERY_AGE
            }) =>
        {
            Some(if value >= 32 { 35 } else { value })
        }
        _ => None,
    }
}

pub(crate) fn parse_slashes_fury_counter(value: &str) -> Option<u8> {
    let value = value.trim();
    let counter = value
        .strip_suffix("/35")
        .or_else(|| value.strip_suffix('x'))
        .or_else(|| value.strip_suffix('X'))
        .unwrap_or(value)
        .trim();
    (!counter.is_empty() && counter.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| counter.parse::<u8>().ok())
        .flatten()
        .filter(|value| *value <= 35)
}

#[cfg(test)]
mod tests {
    use super::{
        fury_counter_is_decisive, fury_counter_name, fury_counter_progressed,
        parse_slashes_fury_counter, resolve_fury_counter,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn missing_counter_uses_only_a_recent_nonterminal_read() {
        struct MissingLabel;
        impl crate::process::ProcessIo for MissingLabel {
            fn read_bytes(
                &self,
                _: usize,
                buffer: &mut [u8],
            ) -> Result<(), crate::process::ProcessError> {
                buffer.fill(0);
                Ok(())
            }
        }

        let now = super::Instant::now();
        let mut cache = super::ReadCache {
            slashes_fury_scope: (1, 2, 3),
            slashes_fury_counter_value: Some(1),
            slashes_fury_counter_observed_at: Some(now),
            slashes_fury_scanned_at: Some(now),
            ..Default::default()
        };
        assert_eq!(
            cache.read_slashes_fury_counter(
                &MissingLabel,
                1,
                2,
                3,
                true,
                now + super::Duration::from_millis(50)
            ),
            Some(1)
        );
        assert_eq!(
            cache.read_slashes_fury_counter(
                &MissingLabel,
                1,
                2,
                3,
                true,
                now + super::Duration::from_millis(151)
            ),
            None
        );
        cache.slashes_fury_counter_value = Some(32);
        cache.slashes_fury_counter_observed_at = Some(now + super::Duration::from_millis(170));
        assert_eq!(
            cache.read_slashes_fury_counter(
                &MissingLabel,
                1,
                2,
                3,
                true,
                now + super::Duration::from_millis(180)
            ),
            Some(35)
        );
        cache.clear_slashes_fury_counter();
        assert_eq!(cache.slashes_fury_counter_value, None);
    }

    #[test]
    fn missing_fury_label_never_scans_on_the_control_thread() {
        struct CountingProcess(AtomicUsize);
        impl crate::process::ProcessIo for CountingProcess {
            fn read_bytes(
                &self,
                _: usize,
                buffer: &mut [u8],
            ) -> Result<(), crate::process::ProcessError> {
                self.0.fetch_add(1, Ordering::Relaxed);
                buffer.fill(0);
                Ok(())
            }
        }
        let process = CountingProcess(AtomicUsize::new(0));
        let mut cache = super::ReadCache::default();
        assert_eq!(
            cache.read_slashes_fury_counter(
                &process,
                0x1000,
                0x2000,
                0x3000,
                true,
                super::Instant::now()
            ),
            None
        );
        assert_eq!(
            process.0.load(Ordering::Relaxed),
            0,
            "counter discovery blocked the control thread with remote reads"
        );
    }

    #[test]
    fn fury_counter_accepts_only_a_plain_bounded_number() {
        assert_eq!(parse_slashes_fury_counter(" 34 "), Some(34));
        assert_eq!(parse_slashes_fury_counter("35"), Some(35));
        assert_eq!(parse_slashes_fury_counter("34/35"), Some(34));
        assert_eq!(parse_slashes_fury_counter("34x"), Some(34));
        assert_eq!(parse_slashes_fury_counter("36"), None);
        assert_eq!(parse_slashes_fury_counter("36/35"), None);
        assert_eq!(parse_slashes_fury_counter("Level 7"), None);
    }

    #[test]
    fn fury_counter_context_rejects_unrelated_numeric_labels() {
        assert!(fury_counter_name("FuryCounter"));
        assert!(fury_counter_name("slashes combo"));
        assert!(!fury_counter_name("Ability"));
        assert!(!fury_counter_name("Cooldown"));
    }

    #[test]
    fn fury_counter_requires_context_or_live_progress() {
        assert!(!fury_counter_progressed(None, 0, false));
        assert!(!fury_counter_progressed(Some(0), 0, false));
        assert!(fury_counter_progressed(Some(0), 4, false));
        assert!(fury_counter_progressed(None, 0, true));
    }

    #[test]
    fn fury_counter_only_short_circuits_on_exact_context() {
        assert!(fury_counter_is_decisive(true, false, false));
        assert!(fury_counter_is_decisive(false, true, true));
        assert!(!fury_counter_is_decisive(false, true, false));
        assert!(!fury_counter_is_decisive(false, false, true));
    }

    #[test]
    fn fury_counter_disappearance_finishes_the_brake_zone() {
        assert_eq!(resolve_fury_counter(Some(31), None), None);
        assert_eq!(resolve_fury_counter(Some(32), None), Some(35));
        assert_eq!(resolve_fury_counter(Some(34), None), Some(35));
        assert_eq!(resolve_fury_counter(Some(24), Some(7)), Some(24));
        assert_eq!(resolve_fury_counter(Some(35), Some(0)), Some(0));
    }
}
