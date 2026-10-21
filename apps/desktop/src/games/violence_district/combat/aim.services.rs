pub(crate) mod aim {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde::{Deserialize, Serialize};

    use crate::games::universal::engine::combat::{
        AimDecision, AimMouse, CombatDecision, CombatFrame, CombatInputOwner, DispatchReceipt,
    };
    use crate::platform::raw_input::AimMotion;
    use crate::services::players::{PlayerLifeState, PlayerSnapshot};
    use crate::settings::{
        UniversalCombatOutputMode, ViolenceDistrictAimActivation, ViolenceDistrictAimMode, ViolenceDistrictAimSettings,
    };
    use crate::shared::shared_math::{Vec2, Vec3, world_to_screen};

    use super::aim_control::{Control, Handoff, Motion};
    use super::aim_solution::{self as prediction, Flight, Identity, Request, Solution};
    use super::aim_weapon as weapon;

    const __max_age: Duration = Duration::from_millis(50);

    mod render {
        use std::time::Instant;

        use crate::games::game_runtime::GameFrameSource;
        use crate::services::players::PlayerKey;
        use crate::shared::frame::{DrawCommand, RenderFrame};
        use crate::shared::shared_math::{Vec2, world_to_screen};

        use super::{Aim, Handoff};

        #[derive(Clone, Copy)]
        pub(crate) struct Highlight {
            pub(crate) key: PlayerKey,
            pub(crate) color: [u8; 4],
        }

        impl Aim {
            pub(crate) fn render(
                &self,
                frame: &mut RenderFrame,
                source: &GameFrameSource,
                settings: crate::settings::ViolenceDistrictAimSettings,
                now: Instant,
                now_ms: u64,
            ) -> Option<Highlight> {

                if source.profile != crate::state::GameProfile::ViolenceDistrict || settings != self.settings() {
                    return None;
                }
                let view = self.view(now)?;
                let identity = view.solution.identity;
                let local = source.local_player.as_deref()?;
                if local.key != identity.local
                    || local.character_address != identity.local_character
                    || frame.width != source.bounds.width
                    || frame.height != source.bounds.height
                    || super::input_error(local, now_ms).is_some()
                    || (local.control.weapon_aiming.is_some() && local.control.weapon_aiming != Some(true))
                {
                    return None;
                }
                let target = source.roster.players.iter().find(|player| {
                    player.key == identity.target
                        && player.character_address == identity.target_character
                        && super::super::player_role::can_act(player)
                        && player.updated_at_ms <= now_ms
                        && now_ms - player.updated_at_ms <= super::__max_age.as_millis() as u64
                })?;
                let (min, max) =
                    crate::games::esp::projected_avatar_bounds(target, source.view_projection, source.bounds)?;
                if max.x <= 0.0 || max.y <= 0.0 || min.x >= frame.width as f32 || min.y >= frame.height as f32 {
                    return None;
                }
                let color = if view.handoff == Handoff::Manual {
                    [255, 202, 93, 165]
                } else {
                    [137, 207, 255, 240]
                };
                if view.prediction {

                    let point = world_to_screen(
                        view.solution.aim_point,
                        source.view_projection,
                        frame.width as f32,
                        frame.height as f32,
                    )
                    .filter(|point| {
                        point.x.is_finite()
                            && point.y.is_finite()
                            && point.x >= 4.0
                            && point.y >= 4.0
                            && point.x <= frame.width as f32 - 4.0
                            && point.y <= frame.height as f32 - 4.0
                    })?;
                    frame.commands.push(DrawCommand::Circle {
                        center: point,
                        radius: 4.0,
                        color: [8, 13, 16, 220],
                        thickness: 3.0,
                    });
                    frame.commands.push(DrawCommand::FilledCircle { center: point, radius: 2.0, color });

                }
                if !view.camera {
                    return None;
                }
                let text = if let Some(key) = view.keybind {
                    if key == 0 {
                        "Set a keybind".to_string()
                    } else {
                        format!("Hold {}", key_name(key))
                    }
                } else {
                    match (view.handoff, view.applied) {

                        (Handoff::Manual, _) => "Manual",
                        (Handoff::Assisting, true) => "Assisting",
                        (Handoff::Aiming, true) => "Aiming",
                        _ => "Ready",

                    }
                    .to_string()
                };
                let width = text.chars().count() as f32 * 7.0 + 18.0;
                if frame.width as f32 <= width + 8.0 || frame.height < 32 {
                    return None;
                }
                let left = (if max.x + width + 12.0 < frame.width as f32 {
                    max.x + 12.0
                } else {
                    min.x - width - 12.0
                })
                .clamp(4.0, frame.width as f32 - width - 4.0);
                let top = ((min.y + max.y) * 0.5 - 12.0).clamp(4.0, frame.height as f32 - 28.0);
                frame.commands.push(DrawCommand::FilledRoundedRect {
                    min: Vec2 { x: left, y: top },
                    max: Vec2 { x: left + width, y: top + 24.0 },
                    radius: 5.0,
                    color: [8, 13, 16, 200],
                });
                crate::shared::render::push_text_with_outline(
                    &mut frame.commands,
                    Vec2 { x: left + width * 0.5, y: top + 17.0 },
                    text,
                    color,
                    true,
                    12.0,
                    true,
                );
                Some(Highlight { key: target.key, color })

            }
        }

        fn key_name(key: u16) -> String {

            let name = match key {

                1 => "Mouse 1",
                2 => "Mouse 2",
                4 => "Mouse 3",
                5 => "Mouse 4",
                6 => "Mouse 5",
                8 => "Backspace",
                9 => "Tab",
                13 => "Enter",
                16 => "Shift",
                17 => "Ctrl",
                18 => "Alt",
                27 => "Esc",
                32 => "Space",
                33 => "Page Up",
                34 => "Page Down",
                35 => "End",
                36 => "Home",
                37 => "Left",
                38 => "Up",
                39 => "Right",
                40 => "Down",
                45 => "Insert",
                46 => "Delete",
                160 => "Left Shift",
                161 => "Right Shift",
                162 => "Left Ctrl",
                163 => "Right Ctrl",
                164 => "Left Alt",
                165 => "Right Alt",
                48..=57 | 65..=90 => return char::from_u32(u32::from(key)).unwrap().to_string(),
                96..=105 => return format!("Num {}", key - 96),
                112..=135 => return format!("F{}", key - 111),
                _ => "bound key",

            };
            name.to_string()

        }
    }
    pub(crate) use render::Highlight;

    #[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
    pub struct State {
        pub weapon: Option<String>,
        pub status: String,
        pub reason: Option<String>,
        pub target_player_address: Option<usize>,
        pub target_generation: Option<u64>,
        pub prediction_at_ms: Option<u64>,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Weapon {
        pub(crate) name: &'static str,
        pub(crate) identity: u64,
        pub(crate) charge: u64,
        pub(crate) captured_at: Instant,
        pub(crate) origin: Vec3,
        pub(crate) flight: Flight,
        pub(crate) camera_origin_verified: bool,
        pub(crate) path_verified: bool,
        pub(crate) aiming: bool,
        pub(crate) solution: Option<Solution>,
        pub(crate) note: Option<&'static str>,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct View {
        pub(crate) solution: Solution,
        pub(crate) handoff: Handoff,
        pub(crate) keybind: Option<u16>,
        pub(crate) camera: bool,
        pub(crate) prediction: bool,
        pub(crate) applied: bool,
    }

    #[derive(Default)]
    pub(crate) struct Aim {
        settings: ViolenceDistrictAimSettings,
        local: Option<Arc<PlayerSnapshot>>,
        physical: Option<AimMotion>,
        control: Control,
        activation: u64,
        active: bool,
        weapon_identity: Option<u64>,
        view: Option<View>,
        state: State,
        source: weapon::Source,
        process: Option<(u32, u64)>,
        worker: Option<weapon::Worker>,
        sampled: weapon::State,
        revision: u64,
    }

    impl Aim {
        pub(crate) fn configure(
            &mut self,
            settings: ViolenceDistrictAimSettings,
            local: Option<Arc<PlayerSnapshot>>,
        ) -> bool {

            let changed = self.settings != settings
                || self.local.as_ref().map(|local| (local.key, local.character_address))
                    != local.as_ref().map(|local| (local.key, local.character_address));
            if changed {
                self.clear();
            }
            self.settings = settings;
            self.local = local;
            changed

        }

        pub(crate) fn clear(&mut self) {

            if let Some(worker) = &self.worker {
                worker.clear();
            }
            self.sampled = weapon::State::default();
            self.revision = self.revision.wrapping_add(1).max(1);
            self.physical = None;
            self.control.clear();
            self.active = false;
            self.weapon_identity = None;
            self.view = None;
            self.state = State::default();

        }

        pub(crate) fn state(&self) -> State {

            self.state.clone()

        }

        pub(crate) fn view(&self, now: Instant) -> Option<View> {

            self.view.filter(|view| {
                view.solution
                    .current(view.solution.identity, now, __max_age)
            })

        }

        pub(crate) fn needed(&self) -> bool {

            self.settings.mode != ViolenceDistrictAimMode::Off || self.settings.show_prediction

        }

        pub(crate) fn settings(&self) -> ViolenceDistrictAimSettings {

            self.settings

        }

        pub(crate) fn set_source(&mut self, data_model: usize, players: usize, workspace: usize) {

            let source = weapon::Source { data_model, players, workspace };
            if self.source != source {

                self.clear();
                self.worker = None;
                self.source = source;

            }

        }

        pub(crate) fn weapon(
            &mut self,
            process: &crate::process::TargetProcess,
            frame: &CombatFrame,
            decision: &CombatDecision,
            physical: Option<AimMotion>,
            now: Instant,
            now_ms: u64,
        ) -> Result<Weapon, String> {

            let identity = (process.pid, process.identity_token());
            if self.process != Some(identity) {

                self.clear();
                self.worker = None;
                self.process = Some(identity);

            }
            let local = self.local.as_ref().ok_or("Local character is unavailable")?;
            if let Some(reason) = input_error(local, now_ms) {
                return Err(reason.into());
            }
            let selected = decision.aim.map(|aim| (aim.key, aim.current_world_point)).or_else(|| {
                decision.silent.and_then(|silent| {

                    let target = frame.players.iter().find(|target| target.key == silent.key)?;
                    Some((silent.key, crate::games::universal::engine::combat::current_part(target, silent.part)?))

                })
            });
            let Some((key, point)) = selected else {

                if let Some(worker) = &self.worker {
                    worker.clear();
                }
                self.sampled = weapon::State::default();
                return Err("No target".into());

            };
            let target_index = frame.players.iter().position(|target| target.key == key).ok_or("No target")?;
            let target = &frame.players[target_index];
            if target.updated_at_ms > now_ms || now_ms - target.updated_at_ms > __max_age.as_millis() as u64 {
                return Err("Target snapshot is stale".into());
            }
            if self.worker.is_none() || self.worker.as_ref().is_some_and(weapon::Worker::finished) {

                self.worker = Some(weapon::Worker::spawn(process)?);
                self.sampled = weapon::State::default();

            }
            let captured_at = now.checked_sub(Duration::from_millis(now_ms - target.updated_at_ms)).unwrap_or(now);
            let worker = self.worker.as_ref().expect("worker was started");
            worker.publish(weapon::Request {
                source: self.source,
                revision: self.revision,
                local: Arc::clone(local),
                players: Arc::clone(&frame.players),
                target_index,
                point,
                camera: frame.camera_position,
                physical,
                captured_at,
            });
            worker.state(&mut self.sampled);
            if self.sampled.revision != self.revision
                || self
                    .sampled
                    .captured_at
                    .is_none_or(|stamp| {
                        now.checked_duration_since(stamp)
                            .is_none_or(|age| age > __max_age)
                    })
            {
                return Err("Reading weapon and trajectory".into());
            }
            if let Some(error) = &self.sampled.error {
                return Err(error.clone());
            }
            let mut weapon = self.sampled.weapon.ok_or("Reading weapon and trajectory")?;
            if weapon.charge != weapon::charge_id(physical, now) {
                return Err("Reading weapon and trajectory".into());
            }
            weapon.aiming = if weapon.name == "Veil Spear" {
                local.control.weapon_aiming == Some(true)
            } else {
                physical.is_some_and(|motion| motion.right_pressed == Some(true))
            };
            Ok(weapon)

        }

        #[allow(clippy::too_many_arguments)]
        pub(crate) fn prepare(
            &mut self,
            frame: &mut CombatFrame,
            decision: &mut CombatDecision,
            weapon: Result<Weapon, &str>,
            physical: Option<AimMotion>,
            key_held: bool,
            input_allowed: bool,
            now: Instant,
            now_ms: u64,
        ) -> bool {

            let aim = decision.aim.take();
            if matches!(
                decision.owner,
                Some(CombatInputOwner::Camera | CombatInputOwner::RelativeMouse)
            ) {
                decision.owner = None;
            }
            self.view = None;
            self.state = State::default();
            if let Some(local) = self.local.as_deref() {
                self.state.weapon = if local.control.weapon_aiming.is_some() && local.control.spear_passive.is_some() {
                    Some("Veil Spear".to_string())
                } else {
                    local.equipped_tool.clone()
                };
            }
            let delta = self.motion(physical);
            frame.aim_mouse = physical.map(|motion| AimMouse {
                sequence: motion.sequence,
                moved: delta.x != 0.0 || delta.y != 0.0,
                count_limit: Some(0.0),
            });
            if !self.needed() {

                self.release("Off", None);
                return true;

            }
            if !input_allowed {

                self.release("Paused", Some("Aim input or target data is unavailable"));
                return true;

            }
            let Some(local) = self.local.as_deref() else {

                self.release("Unavailable", Some("Local character is unavailable"));
                return true;

            };
            if let Some(reason) = input_error(local, now_ms) {

                self.release("Unavailable", Some(reason));
                return true;

            }
            let camera = self.settings.mode != ViolenceDistrictAimMode::Off;
            let requires_key = self.settings.activation == ViolenceDistrictAimActivation::WeaponAimKeybind;
            let weapon_aiming = weapon.as_ref().map_or_else(
                |_| {
                    local.control.weapon_aiming.unwrap_or_else(|| {
                        matches!(
                            local.equipped_tool.as_deref(),
                            Some("Twist of Fate" | "AWP")
                        )
                            && physical.is_some_and(|motion| motion.right_pressed == Some(true))
                    })
                },
                |weapon| weapon.aiming,
            );
            let active = camera && weapon_aiming && (!requires_key || (self.settings.keybind != 0 && key_held));
            if active && !self.active {
                self.activation = self.activation.wrapping_add(1).max(1);
            } else if !active {
                self.control.clear();
            }
            self.active = active;
            let weapon = match weapon {

                Ok(weapon) => weapon,
                Err(reason) => {

                    self.state.status = match reason {

                        "No target" => "No target",
                        "Reading weapon and trajectory" => "Preparing",
                        "selected target is beyond the spear trajectory" => "Out of range",
                        "Predicted VD weapon path is blocked" => "Blocked",
                        _ => "Unavailable",

                    }
                    .to_string();
                    self.state.reason = Some(reason.to_string());
                    return true;

                }

            };
            if !weapon.aiming {

                self.release("Ready", Some("Aim your weapon"));
                return true;

            }
            if let Some(reason) = decision.drop_reason {

                self.state.status = if reason == crate::games::universal::engine::combat::CombatDropReason::NoTarget {
                    "No target"
                } else {
                    "Paused"
                }
                .to_string();
                self.state.reason = Some("Aim input or target data is unavailable".to_string());
                return true;

            }
            if self.weapon_identity.is_some_and(|previous| previous != weapon.identity) {

                self.control.clear();
                self.activation = self.activation.wrapping_add(1).max(1);

            }
            self.weapon_identity = Some(weapon.identity);
            self.state.weapon = Some(weapon.name.to_string());
            let prediction_available = weapon.flight != Flight::Direct;
            if !camera && !prediction_available {

                self.release("Unavailable", weapon.note);
                return true;

            }
            let selected = aim.map(|aim| (aim.key, aim.part, aim.current_world_point)).or_else(|| {
                decision.silent.and_then(|silent| {

                    let target = frame.players.iter().find(|target| target.key == silent.key)?;
                    let point = crate::games::universal::engine::combat::current_part(target, silent.part)?;
                    Some((silent.key, silent.part, point))

                })
            });
            let Some((key, part, point)) = selected else {

                self.state.status = "No target".to_string();
                return true;

            };
            let Some(target) = frame.players.iter().find(|target| {
                target.key == key
                    && super::player_role::can_act(target)
                    && target.updated_at_ms <= now_ms
                    && now_ms - target.updated_at_ms <= __max_age.as_millis() as u64
            }) else {

                self.state.status = "No target".to_string();
                return true;

            };
            let Some(velocity) = target.root_velocity.or_else(|| (!prediction_available).then(Vec3::default)) else {

                self.state.status = "Unavailable".to_string();
                self.state.reason = Some("Target motion is unavailable".to_string());
                return true;

            };
            let identity = Identity {
                target: key,
                target_character: target.character_address,
                local: local.key,
                local_character: local.character_address,
                weapon: weapon.identity,
                charge: weapon.charge,
            };
            let captured_at = now
                .checked_sub(Duration::from_millis(now_ms - target.updated_at_ms))
                .unwrap_or(now)
                .min(weapon.captured_at);
            let computed = || {
                prediction::solve(
                    Request {
                        identity,
                        captured_at,
                        target: point,
                        velocity,
                        origin: weapon.origin,
                        camera: frame.camera_position,
                        flight: weapon.flight,
                        camera_origin_verified: weapon.camera_origin_verified,
                        path_verified: weapon.path_verified,
                    },
                    now,
                    __max_age,
                )
            };
            let result = match weapon.solution {

                Some(solution) if solution.current(identity, now, __max_age) => Ok(solution),
                Some(_) => Err("Weapon or target snapshot changed"),
                None => computed(),

            };
            let solution = match result {

                Ok(solution) => solution,
                Err(reason) => {

                    self.state.status = "Unavailable".to_string();
                    self.state.reason = Some(reason.to_string());
                    return true;

                }

            };
            self.state.reason = weapon.note.map(str::to_owned);
            let Some(screen) = world_to_screen(
                solution.aim_point,
                frame.matrix,
                frame.bounds.width as f32,
                frame.bounds.height as f32,
            )
            .filter(|point| {
                point.x >= 0.0
                    && point.y >= 0.0
                    && point.x <= frame.bounds.width as f32
                    && point.y <= frame.bounds.height as f32
            }) else {

                self.state.status = "No target".to_string();
                self.state.reason = Some("Predicted aim point is outside the screen".to_string());
                return true;

            };
            self.state.target_player_address = Some(key.player_address);
            self.state.target_generation = Some(key.generation);
            self.state.prediction_at_ms = prediction_available
                .then_some(now_ms.saturating_sub(now.saturating_duration_since(captured_at).as_millis() as u64));
            if !active {

                self.state.status = if camera {
                    if self.settings.keybind == 0 {
                        "Set a keybind"
                    } else {
                        "Hold keybind"
                    }
                } else {
                    "Prediction"
                }
                .to_string();
                self.view = Some(View {
                    solution,
                    handoff: Handoff::Waiting,
                    keybind: camera.then_some(self.settings.keybind),
                    camera,
                    prediction: self.settings.show_prediction && prediction_available,
                    applied: false,
                });
                return true;

            }
            let Some(_) = physical else {

                self.state.status = "Unavailable".to_string();
                self.state.reason = Some("Physical mouse input is unavailable".to_string());
                self.state.target_player_address = None;
                self.state.target_generation = None;
                self.state.prediction_at_ms = None;
                return true;

            };
            let output = self.control.update(
                self.activation,
                key,
                self.settings.mode,
                self.settings.style,
                Vec2 { x: screen.x - frame.anchor.x, y: screen.y - frame.anchor.y },
                Motion { delta },
            );
            frame.aim_mouse.as_mut().expect("physical input was checked").count_limit = output.counts;
            self.view = Some(View {
                solution,
                handoff: output.handoff,
                keybind: None,
                camera,
                prediction: self.settings.show_prediction && prediction_available,
                applied: false,
            });
            self.state.status = match output.handoff {

                Handoff::Aiming => "Aligned",
                Handoff::Assisting => "Ready",
                Handoff::Manual => "Manual",
                Handoff::Waiting => "Ready",

            }
            .to_string();
            if matches!(output.handoff, Handoff::Manual | Handoff::Waiting) {
                return true;
            }
            decision.aim = Some(AimDecision {
                key,
                part,
                current_world_point: point,
                world_point: solution.aim_point,
                screen_point: screen,
                output: UniversalCombatOutputMode::MouseRelative,
            });
            decision.owner = Some(CombatInputOwner::RelativeMouse);
            decision.telemetry.predicted_world_point = prediction_available.then_some(solution.aim_point);
            decision.telemetry.predicted_screen_point = prediction_available.then_some(screen);
            output.target_changed

        }

        pub(crate) fn dispatched(&mut self, receipt: &DispatchReceipt) {

            if receipt.owner != Some(CombatInputOwner::RelativeMouse) {
                return;
            }
            if let Some(error) = &receipt.error {

                self.state.status = "Unavailable".to_string();
                self.state.reason = Some(error.clone());
                self.state.target_player_address = None;
                self.state.target_generation = None;
                self.state.prediction_at_ms = None;
                self.view = None;

            } else if receipt.applied {

                self.state.status = if self.settings.mode == ViolenceDistrictAimMode::Assist {
                    "Assisting"
                } else {
                    "Aiming"
                }
                .to_string();
                if let Some(view) = self.view.as_mut() {
                    view.applied = true;
                }

            }

        }

        fn release(&mut self, status: &str, reason: Option<&str>) {

            self.active = false;
            self.weapon_identity = None;
            self.control.clear();
            self.view = None;
            self.state.status = status.to_string();
            self.state.reason = reason.map(str::to_owned);

        }

        fn motion(&mut self, current: Option<AimMotion>) -> Vec2 {

            let previous = self.physical.take();
            self.physical = current;
            let (Some(previous), Some(current)) = (previous, current) else {
                return Vec2::default();
            };
            if current.epoch != previous.epoch || current.sequence <= previous.sequence {
                return Vec2::default();
            }
            let (Some(x), Some(y)) = (current.x.checked_sub(previous.x), current.y.checked_sub(previous.y)) else {
                return Vec2::default();
            };
            Vec2 { x: x as f32, y: y as f32 }

        }
    }

    pub(crate) fn input_error(local: &PlayerSnapshot, now_ms: u64) -> Option<&'static str> {

        if let Some(reason) = super::silent::input_error(Some(local), now_ms) {
            return Some(reason);
        }
        if local.control.stunned == Some(true)
            || local.control.immobile == Some(true)
            || local.control.carrying == Some(true)
        {
            return Some("Weapon action state is unavailable or blocked");
        }
        let killer = super::player_role::detect_player_role(local) == super::player_role::ViolenceDistrictRole::Killer;
        if !matches!(
            local.life_state,
            PlayerLifeState::Alive | PlayerLifeState::Injured
        )
            && !(killer && local.life_state == PlayerLifeState::Unknown)
        {
            return Some("Character action state is unavailable");
        }
        None

    }

    /**begin vd camera presets */
    pub(crate) fn preset(settings: ViolenceDistrictAimSettings) -> crate::settings::UniversalAimbotSettingsV2 {

        use crate::settings::{
            UniversalAimPart, UniversalFovAnchor, UniversalFovUnit, UniversalSmoothingMethod, ViolenceDistrictAimStyle,
        };

        let mut aim = crate::settings::UniversalAimbotSettingsV2::default();
        aim.binding.enabled = settings.mode != ViolenceDistrictAimMode::Off || settings.show_prediction;
        aim.binding.keybind = 0;
        aim.targeting.fixed_part = UniversalAimPart::UpperTorso;
        aim.targeting.air_part_enabled = false;
        aim.targeting.wallcheck = true;
        aim.targeting.render_bots = false;
        aim.targeting.prediction.enabled = false;
        aim.targeting.fov.circle_visible = false;
        aim.targeting.fov.anchor = UniversalFovAnchor::Crosshair;
        aim.targeting.fov.unit = UniversalFovUnit::Degrees;
        aim.targeting.fov.radius = 6.0;
        aim.targeting.fov.gate_enabled = settings.style == ViolenceDistrictAimStyle::Legit;
        aim.targeting.switch_margin = 1.0;
        aim.targeting.break_dwell_ms = 0;
        aim.targeting.occlusion_break_ms = 0;
        aim.output.smoothing.method = if settings.style == ViolenceDistrictAimStyle::Legit {
            UniversalSmoothingMethod::CriticalSpring
        } else {
            UniversalSmoothingMethod::Snap
        };
        aim

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/combat/aim.services/aim/inline_tests.rs"]
    mod tests;
}

mod aim_control {
    use crate::services::players::PlayerKey;
    use crate::settings::{ViolenceDistrictAimMode, ViolenceDistrictAimStyle};
    use crate::shared::shared_math::Vec2;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) enum Handoff {
        Aiming,
        Assisting,
        Manual,
        Waiting,
    }

    #[derive(Default)]
    pub(crate) struct Control {
        activation: Option<u64>,
        target: Option<PlayerKey>,
        manual: bool,
        credit: f32,
    }

    #[derive(Clone, Copy)]
    pub(crate) struct Motion {
        pub(crate) delta: Vec2,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Output {
        pub(crate) handoff: Handoff,
        pub(crate) counts: Option<f32>,
        pub(crate) target_changed: bool,
    }

    impl Control {
        pub(crate) fn clear(&mut self) {

            *self = Self::default();

        }

        pub(crate) fn update(
            &mut self,
            activation: u64,
            target: PlayerKey,
            mode: ViolenceDistrictAimMode,
            style: ViolenceDistrictAimStyle,
            error: Vec2,
            physical: Motion,
        ) -> Output {

            if self.activation != Some(activation) {

                self.clear();
                self.activation = Some(activation);

            }
            let target_changed = self.target != Some(target);
            self.target = Some(target);
            if target_changed {
                self.credit = 0.0;
            }
            let magnitude = physical.delta.x.hypot(physical.delta.y);
            let error_length = error.x.hypot(error.y);
            if mode == ViolenceDistrictAimMode::Off || !magnitude.is_finite() || !error_length.is_finite() {

                self.clear();
                return Output { handoff: Handoff::Waiting, counts: Some(0.0), target_changed };

            }
            let alignment = if magnitude > 0.0 && error_length > 0.0 {
                (physical.delta.x * error.x + physical.delta.y * error.y) / (magnitude * error_length)
            } else {
                0.0
            };
            let yields = mode == ViolenceDistrictAimMode::Assist || style == ViolenceDistrictAimStyle::Legit;
            if yields && alignment < 0.0 {

                self.manual = true;
                self.credit = 0.0;

            } else if alignment > 0.0 {
                self.manual = false;
            }
            if yields && self.manual {
                return Output { handoff: Handoff::Manual, counts: Some(0.0), target_changed };
            }
            if mode == ViolenceDistrictAimMode::Assist {

                // keep sub-count credit, but spend it only during fresh toward input.
                self.credit += magnitude * alignment.max(0.0) * 0.4;
                let counts = if magnitude > 0.0 && alignment > 0.0 {

                    let counts = self.credit.floor().min(magnitude.floor());
                    self.credit -= counts;
                    counts

                } else {
                    0.0
                };
                return Output {
                    handoff: if counts > 0.0 {
                        Handoff::Assisting
                    } else {
                        Handoff::Waiting
                    },
                    counts: Some(counts),
                    target_changed,
                };

            }
            Output { handoff: Handoff::Aiming, counts: None, target_changed }

        }
    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/combat/aim.services/aim_control/inline_tests.rs"]
    mod tests;
}

mod aim_path {
    use std::collections::{HashSet, VecDeque};
    use std::time::{Duration, Instant};

    use crate::offsets;
    use crate::process::{ProcessIo, read_value};
    use crate::sdk::Instance;
    use crate::shared::shared_math::{Mat3, Vec3};

    const __can_query: u32 = 32;
    const __max_nodes: usize = 100_000;
    const __nodes_per_update: usize = 256;
    const __refresh_interval: Duration = Duration::from_millis(100);

    pub(crate) struct Residuals {
        pub(crate) terrain_present: bool,
        pub(crate) collision_groups_unresolved: bool,
        pub(crate) streaming_unresolved: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Part {
        address: usize,
        position: Vec3,
        rotation: Mat3,
        size: Vec3,
    }

    struct Scan {
        started_at: Instant,
        queue: VecDeque<(usize, Option<usize>)>,
        seen: HashSet<usize>,
        ignored: HashSet<usize>,
        parts: Vec<Part>,
        terrain_present: bool,
    }

    #[derive(Default)]
    pub(crate) struct World {
        workspace: usize,
        ignored: Vec<usize>,
        scan: Option<Scan>,
        parts: Vec<Part>,
        published_at: Option<Instant>,
        terrain_present: bool,
    }

    impl World {
        pub(crate) fn current(&self, now: Instant) -> bool {

            self.ready(now).is_ok()

        }

        pub(crate) fn update(
            &mut self,
            process: &dyn ProcessIo,
            workspace: usize,
            ignored_roots: &[usize],
            now: Instant,
        ) -> Result<bool, String> {

            if workspace == 0 {

                *self = Self::default();
                return Err("VD aim path workspace is unavailable".into());

            }
            let mut ignored = ignored_roots
                .iter()
                .copied()
                .filter(|address| *address != 0 && *address != workspace)
                .collect::<Vec<_>>();
            ignored.sort_unstable();
            ignored.dedup();
            if self.workspace != workspace || self.ignored != ignored {
                *self = Self { workspace, ignored, ..Self::default() };
            }
            if self.scan.is_none()
                && self
                    .published_at
                    .is_some_and(|published| {
                        now.saturating_duration_since(published) < __refresh_interval
                    })
            {
                return Ok(true);
            }
            if self.scan.is_none() {
                self.start(process, now)?;
            }
            match self.step(process) {

                Ok(complete) => Ok(complete),
                Err(error) => {

                    self.scan = None;
                    Err(error)

                }

            }

        }

        pub(crate) fn line(&self, origin: Vec3, end: Vec3, now: Instant) -> Result<bool, &'static str> {

            self.ready(now)?;
            if !valid_point(origin) || !valid_point(end) || origin.distance(end) < 0.0001 {
                return Err("VD aim path segment is invalid");
            }
            Ok(!self.blocked(origin, end))

        }

        pub(crate) fn clear(
            &self,
            origin: Vec3,
            direction: Vec3,
            speed: f64,
            gravity: f64,
            flight_seconds: f64,
            now: Instant,
        ) -> Result<bool, &'static str> {

            self.ready(now)?;
            if !valid_point(origin)
                || !valid_point(direction)
                || !speed.is_finite()
                || !(0.01..=100_000.0).contains(&speed)
                || !gravity.is_finite()
                || !(0.0..=10_000.0).contains(&gravity)
                || !flight_seconds.is_finite()
                || !(0.0001..=5.0).contains(&flight_seconds)
            {
                return Err("VD projectile path is invalid");
            }
            let length = f64::from(direction.x).hypot(f64::from(direction.y)).hypot(f64::from(direction.z));
            if !length.is_finite() || length < 0.0001 {
                return Err("VD projectile direction is invalid");
            }
            let direction = [
                f64::from(direction.x) / length,
                f64::from(direction.y) / length,
                f64::from(direction.z) / length,
            ];
            let segments = (flight_seconds * 120.0).ceil().clamp(1.0, 1_024.0) as usize;
            let point = |time: f64| Vec3 {
                x: (f64::from(origin.x) + direction[0] * speed * time) as f32,
                y: (f64::from(origin.y) + direction[1] * speed * time - gravity * time * time * 0.5) as f32,
                z: (f64::from(origin.z) + direction[2] * speed * time) as f32,
            };
            let mut start = origin;
            for index in 1..=segments {

                let end = point(flight_seconds * index as f64 / segments as f64);
                if !valid_point(end) {
                    return Err("VD projectile path leaves the supported world range");
                }
                if self.blocked(start, end) {
                    return Ok(false);
                }
                start = end;

            }
            Ok(true)

        }

        pub(crate) fn residuals(&self) -> Residuals {

            Residuals {
                terrain_present: self.terrain_present,
                collision_groups_unresolved: true,
                streaming_unresolved: true,
            }

        }

        fn start(&mut self, process: &dyn ProcessIo, now: Instant) -> Result<(), String> {

            if Instance::new(process, self.workspace).class().map_err(|error| error.to_string())? != "Workspace" {
                return Err("VD aim path workspace identity changed".into());
            }
            self.scan = Some(Scan {
                started_at: now,
                queue: VecDeque::from([(self.workspace, None)]),
                seen: HashSet::new(),
                ignored: self.ignored.iter().copied().collect(),
                parts: Vec::with_capacity(self.parts.len()),
                terrain_present: false,
            });
            Ok(())

        }

        fn step(&mut self, process: &dyn ProcessIo) -> Result<bool, String> {

            let scan = self.scan.as_mut().ok_or("VD aim path scan is unavailable")?;
            let mut processed = 0;
            while processed < __nodes_per_update {

                let Some((address, parent)) = scan.queue.pop_front() else {
                    break;
                };
                processed += 1;
                if scan.ignored.contains(&address) {
                    continue;
                }
                if !scan.seen.insert(address) {
                    return Err("VD aim path hierarchy contains a duplicate node".into());
                }
                let instance = Instance::new(process, address);
                parent_matches(instance, parent)?;
                let class = instance.class().map_err(|error| error.to_string())?;
                if class == "Camera" {
                    continue;
                }
                if class == "Terrain" {

                    scan.terrain_present = true;
                    continue;

                }
                let available = __max_nodes.saturating_sub(scan.seen.len() + scan.queue.len());
                let children = instance.children_complete(available.min(8_192)).map_err(|error| error.to_string())?;
                for child in children {
                    scan.queue.push_back((child.address, Some(address)));
                }
                if is_base_part_class(&class)
                    && let Some(part) = read_part(process, instance, &class)?
                {

                    parent_matches(instance, parent)?;
                    scan.parts.push(part);
                    if scan.parts.len() > 25_000 {
                        return Err("VD aim path part limit exceeded".into());
                    }

                }

            }
            if !scan.queue.is_empty() {
                return Ok(false);
            }
            let mut scan = self.scan.take().ok_or("VD aim path scan disappeared")?;
            scan.parts.sort_unstable_by_key(|part| part.address);
            if self.published_at.is_none() || self.parts != scan.parts || self.terrain_present != scan.terrain_present {

                self.parts = scan.parts;
                self.terrain_present = scan.terrain_present;

            }
            self.published_at = Some(scan.started_at);
            Ok(true)

        }

        fn ready(&self, now: Instant) -> Result<(), &'static str> {

            let published = self.published_at.ok_or("VD aim path has no complete scene")?;
            if now.checked_duration_since(published).is_none_or(|age| age > Duration::from_secs(2)) {
                return Err("VD aim path scene is stale");
            }
            Ok(())

        }

    #[rustfmt::skip]
        fn blocked(&self, start: Vec3, end: Vec3) -> bool {

        self.parts.iter().copied().any(|part| segment_intersects(start, end, part))

    }
    }

    fn read_part(process: &dyn ProcessIo, instance: Instance<'_>, class: &str) -> Result<Option<Part>, String> {

        let primitive_field = instance
            .address
            .checked_add(offsets::base_part::__primitive)
            .ok_or("VD aim path primitive field overflow")?;
        let primitive = read_value::<usize>(process, primitive_field).map_err(|error| error.to_string())?;
        if primitive == 0 {
            return Ok(None);
        }
        let flags = read_value::<u32>(
            process,
            primitive.checked_add(offsets::primitive::__flags).ok_or("VD aim path flags field overflow")?,
        )
        .map_err(|error| error.to_string())?;
        let can_query = flags & __can_query != 0;
        let can_collide = flags & offsets::primitive_flags::__can_collide as u32 != 0;
        if !can_query || !can_collide {
            return Ok(None);
        }
        let read = |offset| {
            primitive
                .checked_add(offset)
                .ok_or("VD aim path geometry field overflow")
        };
        let position = read_value(process, read(offsets::primitive::__position)?).map_err(|error| error.to_string())?;
        let rotation = read_value(process, read(offsets::primitive::__rotation)?).map_err(|error| error.to_string())?;
        let size = read_value(process, read(offsets::primitive::__size)?).map_err(|error| error.to_string())?;
        if !valid_geometry(position, rotation, size) {
            return Err("VD aim path part geometry is invalid".into());
        }
        if read_value::<usize>(process, primitive_field).map_err(|error| error.to_string())? != primitive
            || instance.class().map_err(|error| error.to_string())? != class
        {
            return Err("VD aim path part identity changed during the read".into());
        }
        Ok(Some(Part { address: instance.address, position, rotation, size }))

    }

    fn parent_matches(instance: Instance<'_>, expected: Option<usize>) -> Result<(), String> {

        if let Some(expected) = expected {

            let actual = instance.parent().map_err(|error| error.to_string())?.map(|parent| parent.address);
            if actual != Some(expected) {
                return Err("VD aim path hierarchy changed during the scan".into());
            }

        }
        Ok(())

    }

    #[rustfmt::skip]
fn is_base_part_class(class: &str) -> bool {

    matches!(class, "Part" | "MeshPart" | "UnionOperation" | "WedgePart" | "CornerWedgePart" | "TrussPart" | "SpawnLocation" | "Seat" | "VehicleSeat")

}

    fn valid_point(point: Vec3) -> bool {

        [point.x, point.y, point.z].into_iter().all(|value| value.is_finite() && value.abs() <= 100_000.0)

    }

    fn valid_geometry(position: Vec3, rotation: Mat3, size: Vec3) -> bool {

        valid_point(position)
            && rotation.data.into_iter().all(f32::is_finite)
            && [size.x, size.y, size.z]
                .into_iter()
                .all(|value| value.is_finite() && (0.0001..=100_000.0).contains(&value))

    }

    fn segment_intersects(start: Vec3, end: Vec3, part: Part) -> bool {

        let local_start = to_local(start, part);
        let local_end = to_local(end, part);
        let half = [part.size.x * 0.5, part.size.y * 0.5, part.size.z * 0.5];
        let mut minimum = 0.0_f32;
        let mut maximum = 1.0_f32;
        for (origin, delta, extent) in [
            (local_start.x, local_end.x - local_start.x, half[0]),
            (local_start.y, local_end.y - local_start.y, half[1]),
            (local_start.z, local_end.z - local_start.z, half[2]),
        ] {

            if delta.abs() <= f32::EPSILON {

                if origin < -extent || origin > extent {
                    return false;
                }
                continue;

            }
            let first = (-extent - origin) / delta;
            let second = (extent - origin) / delta;
            let near = first.min(second);
            let far = first.max(second);
            minimum = minimum.max(near);
            maximum = maximum.min(far);
            if minimum > maximum {
                return false;
            }

        }
        true

    }

    fn to_local(point: Vec3, part: Part) -> Vec3 {

        let offset = Vec3 {
            x: point.x - part.position.x,
            y: point.y - part.position.y,
            z: point.z - part.position.z,
        };
        Vec3 {
            x: offset.x * part.rotation.data[0] + offset.y * part.rotation.data[3] + offset.z * part.rotation.data[6],
            y: offset.x * part.rotation.data[1] + offset.y * part.rotation.data[4] + offset.z * part.rotation.data[7],
            z: offset.x * part.rotation.data[2] + offset.y * part.rotation.data[5] + offset.z * part.rotation.data[8],
        }

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/combat/aim.services/aim_path/inline_tests.rs"]
    mod tests;
}

pub(crate) mod aim_solution {
    use std::time::{Duration, Instant};

    use crate::services::players::PlayerKey;
    use crate::shared::shared_math::Vec3;

    use super::prediction;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(crate) enum Flight {
        Direct,
        Hitscan,
        Projectile { speed: f64, gravity: f64 },
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    pub(crate) struct Identity {
        pub(crate) target: PlayerKey,
        pub(crate) target_character: usize,
        pub(crate) local: PlayerKey,
        pub(crate) local_character: usize,
        pub(crate) weapon: u64,
        pub(crate) charge: u64,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Request {
        pub(crate) identity: Identity,
        pub(crate) captured_at: Instant,
        pub(crate) target: Vec3,
        pub(crate) velocity: Vec3,
        pub(crate) origin: Vec3,
        pub(crate) camera: Vec3,
        pub(crate) flight: Flight,
        pub(crate) camera_origin_verified: bool,
        pub(crate) path_verified: bool,
    }

    #[derive(Clone, Copy, Debug)]
    pub(crate) struct Solution {
        pub(crate) identity: Identity,
        pub(crate) captured_at: Instant,
        pub(crate) origin: Vec3,
        pub(crate) direction: Vec3,
        pub(crate) aim_point: Vec3,
        pub(crate) impact_point: Vec3,
        pub(crate) flight_seconds: f64,
    }

    impl Solution {
        pub(crate) fn current(self, identity: Identity, now: Instant, max_age: Duration) -> bool {

            self.identity == identity && now.checked_duration_since(self.captured_at).is_some_and(|age| age <= max_age)

        }
    }

    /**begin shared weapon prediction */
    pub(crate) fn solve(request: Request, now: Instant, max_age: Duration) -> Result<Solution, &'static str> {

        let identity = request.identity;
        if identity.target.player_address == 0
            || identity.target.generation == 0
            || identity.target_character == 0
            || identity.local.player_address == 0
            || identity.local.generation == 0
            || identity.local_character == 0
            || identity.weapon == 0
            || identity.target == identity.local
            || now.checked_duration_since(request.captured_at).is_none_or(|age| age > max_age)
        {
            return Err("Weapon or target snapshot is unavailable");
        }
        if !request.camera_origin_verified && request.flight != Flight::Direct {
            return Err("Camera origin is not verified for this view");
        }
        if request.flight == Flight::Direct && request.origin != request.camera {
            return Err("Direct camera guidance must use the current camera origin");
        }
        if !request.path_verified {
            return Err("Projectile path is not verified");
        }
        let array = |point: Vec3| [point.x, point.y, point.z];
        let vector = |point: [f32; 3]| Vec3 { x: point[0], y: point[1], z: point[2] };
        for point in [request.origin, request.camera, request.target, request.velocity] {
            if array(point).iter().any(|value| !value.is_finite() || value.abs() > 100_000.0) {
                return Err("Prediction inputs are unavailable");
            }
        }
        let (direction, aim_point, impact_point, flight_seconds) = match request.flight {

            Flight::Direct | Flight::Hitscan => {

                let delta = Vec3 {
                    x: request.target.x - request.origin.x,
                    y: request.target.y - request.origin.y,
                    z: request.target.z - request.origin.z,
                };
                let length = delta.x.hypot(delta.y).hypot(delta.z);
                if length < 0.01 {
                    return Err("Target is too close");
                }
                let direction = Vec3 {
                    x: delta.x / length,
                    y: delta.y / length,
                    z: delta.z / length,
                };
                let aim = Vec3 {
                    x: request.camera.x + delta.x,
                    y: request.camera.y + delta.y,
                    z: request.camera.z + delta.z,
                };
                (direction, aim, request.target, 0.0)

            }
            Flight::Projectile { speed, gravity } => {

                let value = prediction::intercept(
                    array(request.origin),
                    array(request.target),
                    array(request.velocity),
                    speed,
                    gravity,
                )
                .map_err(prediction::Unavailable::message)?;
                let distance = request.origin.distance(vector(value.impact_point)).max(1.0);
                let direction = vector(value.direction);
                // map the launch ray into camera space; impact height is a different point.
                let aim = Vec3 {
                    x: request.camera.x + direction.x * distance,
                    y: request.camera.y + direction.y * distance,
                    z: request.camera.z + direction.z * distance,
                };
                (direction, aim, vector(value.impact_point), value.flight_seconds)

            }

        };
        Ok(Solution {
            identity,
            captured_at: request.captured_at,
            origin: request.origin,
            direction,
            aim_point,
            impact_point,
            flight_seconds,
        })

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/combat/aim.services/aim_solution/inline_tests.rs"]
    mod tests;
}

mod aim_weapon {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use parking_lot::Mutex;

    use crate::platform::raw_input::AimMotion;
    use crate::process::{ProcessIo, TargetProcess};
    use crate::sdk::Instance;
    use crate::services::players::PlayerSnapshot;
    use crate::shared::shared_math::Vec3;

    use super::aim::Weapon;
    use super::aim_path::World;
    use super::aim_solution::{self, Flight, Identity, Request as SolveRequest, Solution};

    const __max_age: Duration = Duration::from_millis(50);
    const __spear_early_floor: f64 = 1.0;
    const __spear_charge_speed: f64 = 150.0;
    const __spear_mid_speed: f64 = 142.5;
    const __spear_full_speed: f64 = 165.0;
    const __spear_gravity: f64 = 98.1;
    const __veil_id: u64 = 0x5645_494c_5350_4541;
    const __twist_id: u64 = 0x5457_4953_544f_4646;
    const __veil_note: &str = "Veil uses the captured root-relative launch origin and charge trajectory";
    const __veil_early_note: &str = "Veil sub-second charge uses the provisional calibrated 1 stud/s floor";
    const __twist_note: &str =
        "Gun camera aim follows the current target; projectile lead and impact prediction are unavailable";

    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
    pub(crate) struct Source {
        pub(crate) data_model: usize,
        pub(crate) players: usize,
        pub(crate) workspace: usize,
    }

    #[derive(Clone, Debug)]
    pub(crate) struct Request {
        pub(crate) source: Source,
        pub(crate) revision: u64,
        pub(crate) local: Arc<PlayerSnapshot>,
        pub(crate) players: Arc<[PlayerSnapshot]>,
        pub(crate) target_index: usize,
        pub(crate) point: Vec3,
        pub(crate) camera: Vec3,
        pub(crate) physical: Option<AimMotion>,
        pub(crate) captured_at: Instant,
    }

    #[derive(Clone, Default)]
    pub(crate) struct State {
        pub(crate) revision: u64,
        pub(crate) weapon: Option<Weapon>,
        pub(crate) error: Option<String>,
        pub(crate) captured_at: Option<Instant>,
    }

    #[derive(Default)]
    struct Shared {
        request: Mutex<Option<Request>>,
        state: Mutex<State>,
        enabled: AtomicBool,
        stopped: AtomicBool,
    }

    pub(crate) struct Worker {
        shared: Arc<Shared>,
        thread: Option<JoinHandle<()>>,
    }

    impl Worker {
        pub(crate) fn spawn(process: &TargetProcess) -> Result<Self, String> {

            let start = process.prepare_clone(false).map_err(|error| error.to_string())?;
            let shared = Arc::new(Shared::default());
            let owned = Arc::clone(&shared);
            let thread = thread::Builder::new()
                .name("a7omic-vd-aim-weapon".into())
                .spawn(move || {

                    let result =
                        start.open().map_err(|error| error.to_string()).and_then(|process| run(&process, &owned));
                    owned.enabled.store(false, Ordering::Release);
                    if let Err(error) = result
                        && let Some(mut state) = owned.state.try_lock()
                    {

                        state.weapon = None;
                        state.error = Some(error);
                        state.captured_at = Some(Instant::now());

                    }

                })
                .map_err(|error| format!("VD aim weapon worker could not start: {error}"))?;
            Ok(Self { shared, thread: Some(thread) })

        }

        pub(crate) fn publish(&self, request: Request) {

            if let Some(mut slot) = self.shared.request.try_lock() {

                *slot = Some(request);
                self.shared.enabled.store(true, Ordering::Release);

            }
            if let Some(thread) = &self.thread {
                thread.thread().unpark();
            }

        }

        pub(crate) fn clear(&self) {

            self.shared.enabled.store(false, Ordering::Release);
            if let Some(mut slot) = self.shared.request.try_lock() {
                *slot = None;
            }
            if let Some(mut state) = self.shared.state.try_lock() {
                *state = State::default();
            }
            if let Some(thread) = &self.thread {
                thread.thread().unpark();
            }

        }

        pub(crate) fn state(&self, previous: &mut State) {

            if let Some(state) = self.shared.state.try_lock() {
                previous.clone_from(&state);
            }

        }

        pub(crate) fn finished(&self) -> bool {

            self.thread.as_ref().is_none_or(JoinHandle::is_finished)

        }
    }

    impl Drop for Worker {
        fn drop(&mut self) {

            self.shared.stopped.store(true, Ordering::Release);
            self.clear();
            if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                let _ = thread.join();
            }

        }
    }

    #[derive(Clone, Copy)]
    struct Model {
        name: &'static str,
        identity: u64,
        charge: u64,
        origin: Vec3,
        flight: Flight,
        aiming: bool,
        camera_origin_verified: bool,
        pierces_world: bool,
        note: Option<&'static str>,
    }

    enum Evaluation {
        Pending,
        Ready(State),
    }

    /**begin current physical charge identity */
    pub(crate) fn charge_id(physical: Option<AimMotion>, now: Instant) -> u64 {

        let Some(physical) = physical else {
            return 0;
        };
        let elapsed = if physical.pressed == Some(true) {

            let Some(pressed_at) = physical.pressed_at else {
                return 0;
            };
            let Some(elapsed) = now.checked_duration_since(pressed_at) else {
                return 0;
            };
            elapsed

        } else {
            Duration::ZERO
        };
        let band = charge_band(elapsed);
        let mut hash = DefaultHasher::new();
        physical.epoch.hash(&mut hash);
        physical.pressed_at.filter(|_| physical.pressed == Some(true)).hash(&mut hash);
        band.hash(&mut hash);
        hash.finish().max(1)

    }

    fn run(process: &TargetProcess, shared: &Shared) -> Result<(), String> {

        let mut world = World::default();
        let mut current = None;
        while !shared.stopped.load(Ordering::Acquire) {

            if let Some(mut slot) = shared.request.try_lock()
                && slot.is_some()
            {
                current = slot.take();
            }
            if !shared.enabled.load(Ordering::Acquire) {

                current = None;
                thread::park();
                continue;

            }
            let Some(request) = current.as_ref() else {

                thread::park();
                continue;

            };
            let evaluated = evaluate(process, &mut world, request).unwrap_or_else(|error| {
                Evaluation::Ready(failed(
                    State {
                        revision: request.revision,
                        captured_at: Some(request.captured_at),
                        ..State::default()
                    },
                    None,
                    error,
                ))
            });
            match evaluated {

                Evaluation::Pending => continue,
                Evaluation::Ready(state) => {

                    if !superseded(shared, request.revision)
                        && let Some(mut output) = shared.state.try_lock()
                    {
                        output.clone_from(&state);
                    }
                    current = None;

                }

            }

        }
        Ok(())

    }

    fn superseded(shared: &Shared, revision: u64) -> bool {

        !shared.enabled.load(Ordering::Acquire)
            || shared
                .request
                .try_lock()
                .is_some_and(|slot| {
                    slot.as_ref()
                        .is_some_and(|request| request.revision != revision)
                })

    }

    fn evaluate(process: &TargetProcess, world: &mut World, request: &Request) -> Result<Evaluation, String> {

        let now = Instant::now();
        let base = State {
            revision: request.revision,
            captured_at: Some(request.captured_at),
            ..State::default()
        };
        if request.revision == 0 || now.checked_duration_since(request.captured_at).is_none_or(|age| age > __max_age) {
            return Ok(Evaluation::Ready(failed(base, None, "VD aim weapon request is stale")));
        }
        if !valid_point(request.camera) {
            return Ok(Evaluation::Ready(failed(base, None, "VD aim camera position is unavailable")));
        }
        validate_source(process, request.source)?;
        validate_player(process, request.source, &request.local, "local")?;
        let mut model = match resolve_model(process, request, now) {

            Ok(model) => model,
            Err(error) => return Ok(Evaluation::Ready(failed(base, None, error))),

        };
        let mut weapon = build_weapon(model, request.captured_at, false, None);
        if !model.aiming {
            return Ok(Evaluation::Ready(State { weapon: Some(weapon), ..base }));
        }
        let Some(target) = request.players.get(request.target_index) else {
            return Ok(Evaluation::Ready(failed(base, Some(weapon), "No VD aim target is selected")));
        };
        if target.key == request.local.key {
            return Ok(Evaluation::Ready(failed(base, Some(weapon), "VD aim target is the local player")));
        }
        if let Err(error) = validate_player(process, request.source, target, "target") {
            return Ok(Evaluation::Ready(failed(base, Some(weapon), error)));
        }
        if !valid_point(request.point) || !target_point_current(target, request.point) {
            return Ok(Evaluation::Ready(failed(base, Some(weapon), "VD aim target point is stale")));
        }
        let Some(velocity) = target
            .root_velocity
            .filter(|velocity| valid_point(*velocity))
            .or_else(|| (model.flight == Flight::Direct).then(Vec3::default))
        else {
            return Ok(Evaluation::Ready(failed(base, Some(weapon), "VD aim target motion is unavailable")));
        };
        let ignored = ignored_roots(request);
        match world.update(process, request.source.workspace, &ignored, now) {

            Ok(false) if !world.current(now) => return Ok(Evaluation::Pending),
            Ok(false) => {}
            Ok(true) => {}
            Err(error) => return Ok(Evaluation::Ready(failed(base, Some(weapon), error))),

        }
        let identity = Identity {
            target: target.key,
            target_character: target.character_address,
            local: request.local.key,
            local_character: request.local.character_address,
            weapon: model.identity,
            charge: model.charge,
        };
        let solve = SolveRequest {
            identity,
            captured_at: request.captured_at,
            target: request.point,
            velocity,
            origin: model.origin,
            camera: request.camera,
            flight: model.flight,
            camera_origin_verified: model.camera_origin_verified,
            // the exact returned solution is checked against the world below before it can escape.
            path_verified: true,
        };
        let solution = match aim_solution::solve(solve, now, __max_age) {

            Ok(solution) => solution,
            Err(error) => return Ok(Evaluation::Ready(failed(base, Some(weapon), error))),

        };
        let path = if model.pierces_world {
            true
        } else {
            verify_path(world, model.flight, solution, now)?
        };
        if !path {
            return Ok(Evaluation::Ready(failed(base, Some(weapon), "Predicted VD weapon path is blocked")));
        }
        model.note = model.note.or_else(|| (!model.camera_origin_verified).then_some(__twist_note));
        weapon = build_weapon(model, request.captured_at, true, Some(solution));
        Ok(Evaluation::Ready(State { weapon: Some(weapon), ..base }))

    }

    fn resolve_model(process: &TargetProcess, request: &Request, now: Instant) -> Result<Model, &'static str> {

        let character = Instance::new(process, request.local.character_address);
        let attributes = character
            .typed_attributes()
            .map_err(|_| "VD typed weapon state could not be read")?
            .ok_or("VD typed weapon state is unavailable for this client")?;
        // idle actors omit these flags; the complete typed read still has to succeed.
        if ["IsStunned", "Immobile", "IsCarrying", "Knocked", "IsCarried", "IsHooked"]
            .into_iter()
            .any(|name| attributes.boolean(name) == Some(true))
        {
            return Err("Weapon action is blocked");
        }
        if let Some(spear_mode) = attributes.boolean("spearmode") {

            let physical = request.physical.ok_or("Physical spear input is unavailable")?;
            let elapsed = spear_elapsed(physical, now)?;
            let (speed, band) = charge_profile(elapsed);
            let special = attributes.boolean("special") == Some(true);
            let charge = charge_id(Some(physical), now);
            if charge == 0 {
                return Err("Physical spear charge timestamp is unavailable");
            }
            return Ok(Model {
                name: "Veil Spear",
                identity: weapon_identity(__veil_id, request.local.character_address),
                charge,
                origin: spear_origin(character)?,
                flight: Flight::Projectile { speed, gravity: __spear_gravity },
                aiming: spear_mode,
                camera_origin_verified: true,
                pierces_world: special && band == 2,
                note: Some(if band == 0 { __veil_early_note } else { __veil_note }),
            });

        }
        let Some(tool_name) = request.local.equipped_tool.as_deref() else {
            return Err("VD aim weapon data is unavailable");
        };
        if !matches!(tool_name, "Twist of Fate" | "AWP") {
            return Err("Equipped VD weapon is not supported by Camera Aim");
        }
        let item = super::item::read(process, request.local.key.player_address, request.local.character_address)
            .filter(|item| item.name == tool_name)
            .ok_or("Equipped VD weapon identity changed or is unavailable")?;
        let physical = request.physical.ok_or("Physical gun aim input is unavailable")?;
        let aiming = physical.right_pressed.ok_or("Physical gun aim state is unavailable")?;
        Ok(Model {
            name: if tool_name == "AWP" { "AWP" } else { "Twist of Fate" },
            identity: weapon_identity(__twist_id, item.address),
            charge: charge_id(Some(physical), now),
            origin: request.camera,
            flight: Flight::Direct,
            aiming,
            camera_origin_verified: false,
            pierces_world: false,
            note: Some(__twist_note),
        })

    }

    fn validate_source(process: &TargetProcess, source: Source) -> Result<(), String> {

        if [source.data_model, source.players, source.workspace].into_iter().any(|address| address < 0x1000) {
            return Err("VD aim source is unavailable".into());
        }
        let data_model = Instance::new(process, source.data_model);
        let players = Instance::new(process, source.players);
        let workspace = Instance::new(process, source.workspace);
        if data_model.class().map_err(|error| error.to_string())? != "DataModel"
            || players.class().map_err(|error| error.to_string())? != "Players"
            || workspace.class().map_err(|error| error.to_string())? != "Workspace"
            || parent_address(players)? != Some(source.data_model)
            || parent_address(workspace)? != Some(source.data_model)
        {
            return Err("VD aim source identity changed".into());
        }
        Ok(())

    }

    fn validate_player(
        process: &dyn ProcessIo,
        source: Source,
        player: &PlayerSnapshot,
        label: &str,
    ) -> Result<(), String> {

        if player.key.player_address < 0x1000 || player.key.generation == 0 || player.character_address < 0x1000 {
            return Err(format!("VD aim {label} generation is unavailable"));
        }
        let instance = Instance::new(process, player.key.player_address);
        let character = Instance::new(process, player.character_address);
        if instance.class().map_err(|error| error.to_string())? != "Player"
            || parent_address(instance)? != Some(source.players)
            || instance.model().map_err(|error| error.to_string())?.map(|model| model.address)
                != Some(player.character_address)
            || parent_address(character)? != Some(source.workspace)
        {
            return Err(format!("VD aim {label} character identity changed"));
        }
        Ok(())

    }

    fn parent_address(instance: Instance<'_>) -> Result<Option<usize>, String> {

        instance
            .parent()
            .map_err(|error| error.to_string())
            .map(|parent| parent.map(|parent| parent.address))

    }

    fn ignored_roots(request: &Request) -> Vec<usize> {

        let mut roots = Vec::with_capacity(request.players.len() + 1);
        roots.push(request.local.character_address);
        roots.extend(request.players.iter().map(|player| player.character_address));
        roots.retain(|address| *address >= 0x1000);
        roots.sort_unstable();
        roots.dedup();
        roots

    }

    fn spear_elapsed(physical: AimMotion, now: Instant) -> Result<Duration, &'static str> {

        if physical.pressed != Some(true) {
            return Ok(Duration::ZERO);
        }
        let pressed_at = physical.pressed_at.ok_or("Physical spear charge timestamp is unavailable")?;
        now.checked_duration_since(pressed_at).ok_or("Physical spear charge timestamp is in the future")

    }

    fn charge_profile(elapsed: Duration) -> (f64, u8) {

        let seconds = elapsed.as_secs_f64();
        if seconds < 1.0 {
            ((__spear_charge_speed * seconds).max(__spear_early_floor), 0)
        } else if seconds < 2.0 {
            (__spear_mid_speed, 1)
        } else {
            (__spear_full_speed, 2)
        }

    }

    fn charge_band(elapsed: Duration) -> u8 {

        charge_profile(elapsed).1

    }

    fn weapon_identity(kind: u64, character: usize) -> u64 {

        (kind ^ (character as u64).rotate_left(17)).max(1)

    }

    fn build_weapon(model: Model, captured_at: Instant, path_verified: bool, solution: Option<Solution>) -> Weapon {

        Weapon {
            name: model.name,
            identity: model.identity,
            charge: model.charge,
            captured_at,
            origin: model.origin,
            flight: model.flight,
            camera_origin_verified: model.camera_origin_verified,
            path_verified,
            aiming: model.aiming,
            solution,
            note: model.note,
        }

    }

    fn spear_origin(character: Instance<'_>) -> Result<Vec3, &'static str> {

        let root = character
            .find_child("HumanoidRootPart")
            .map_err(|_| "Spear root could not be read")?
            .ok_or("Spear root is unavailable")?;
        if root.parent().ok().flatten().is_none_or(|parent| parent.address != character.address) {
            return Err("Spear root ownership changed");
        }
        let position = root
            .position()
            .map_err(|_| "Spear root position could not be read")?
            .ok_or("Spear root position is unavailable")?;
        let rotation = root
            .rotation()
            .map_err(|_| "Spear root rotation could not be read")?
            .ok_or("Spear root rotation is unavailable")?;
        let x = -rotation.data[2];
        let z = -rotation.data[8];
        let length = x.hypot(z);
        if !valid_point(position) || !length.is_finite() || !(0.5..=1.5).contains(&length) {
            return Err("Spear launch transform is unavailable");
        }
        // captured projectiles start three studs ahead and 1.5 studs above the root.
        Ok(Vec3 {
            x: position.x + x / length * 3.0,
            y: position.y + 1.5,
            z: position.z + z / length * 3.0,
        })

    }

    fn verify_path(world: &World, flight: Flight, solution: Solution, now: Instant) -> Result<bool, String> {

        match flight {

            Flight::Direct | Flight::Hitscan => world
                .line(solution.origin, solution.impact_point, now)
                .map_err(str::to_owned),
            Flight::Projectile { speed, gravity } => world
                .clear(solution.origin, solution.direction, speed, gravity, solution.flight_seconds, now)
                .map_err(str::to_owned),

        }

    }

    fn target_point_current(target: &PlayerSnapshot, point: Vec3) -> bool {

        target.parts.values().chain(target.position.iter()).any(|current| current.distance(point) <= 12.0)

    }

    fn valid_point(point: Vec3) -> bool {

        [point.x, point.y, point.z].into_iter().all(|value| value.is_finite() && value.abs() <= 100_000.0)

    }

    fn failed(mut state: State, weapon: Option<Weapon>, error: impl Into<String>) -> State {

        state.weapon = weapon;
        state.error = Some(error.into());
        state

    }

    #[cfg(test)]
    #[path = "../../../../../tests/unit/games/violence_district/combat/aim.services/aim_weapon/inline_tests.rs"]
    mod tests;
}
