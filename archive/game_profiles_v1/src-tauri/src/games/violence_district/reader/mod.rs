mod animation;
mod cache;
mod map;
pub(crate) mod qte;
mod role;

pub(crate) use cache::ReaderCache;
pub(crate) use qte::QteSnapshot;

use crate::process::TargetProcess;
use crate::sdk::Instance;

pub(crate) fn local_character<'a>(
    process: &'a TargetProcess,
    local_player: usize,
) -> Option<Instance<'a>> {
    Instance::new(process, local_player).model().ok().flatten()
}

pub(crate) fn equipped_tool(process: &TargetProcess, local_player: usize) -> Option<String> {
    local_character(process, local_player)?
        .children()
        .ok()?
        .into_iter()
        .find(|child| child.class().ok().as_deref() == Some("Tool"))
        .and_then(|tool| tool.name().ok())
        .filter(|name| !name.trim().is_empty())
}
