include!("violence_district/actions/crouch.services.rs");
include!("violence_district/actions/flashlight.services.rs");
include!("violence_district/actions/generator.services.rs");
include!("violence_district/actions/interaction.services.rs");
include!("violence_district/actions/items.services.rs");
include!("violence_district/actions/sprint.services.rs");
include!("violence_district/combat/ability.services.rs");
include!("violence_district/combat/aim.services.rs");
include!("violence_district/combat/assists.services.rs");
include!("violence_district/combat/attack.services.rs");
include!("violence_district/combat/parry.services.rs");
include!("violence_district/combat/silent.services.rs");
include!("violence_district/combat/targeting.services.rs");
include!("violence_district/observation/chase.services.rs");
include!("violence_district/observation/external.services.rs");
include!("violence_district/observation/gate.services.rs");
include!("violence_district/players/player.services.rs");
include!("violence_district/runtime/runtime.services.rs");
include!("violence_district/visuals/effects.services.rs");
include!("violence_district/visuals/player_esp.services.rs");
include!("violence_district/visuals/radar.services.rs");
include!("violence_district/visuals/runtime.services.rs");
include!("violence_district/world/world.services.rs");

#[path = "violence_district/players/mouse_free.rs"]
pub(crate) mod __mouse_free;

include!("violence_district/profile.services.rs");
