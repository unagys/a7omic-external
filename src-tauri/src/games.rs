pub(crate) mod bladeball;
pub(crate) mod esp;
pub(crate) mod game_observer;
#[path = "games/game_runtime.services.rs"]
pub(crate) mod game_runtime;
pub(crate) mod registry;
pub(crate) mod universal;
#[path = "games/violence_district.rs"]
pub(crate) mod violence_district;

pub(crate) use registry::{GameProfileDescriptorDto, list_profiles, require_available};
