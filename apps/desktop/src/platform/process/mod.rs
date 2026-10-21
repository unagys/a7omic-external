mod discovery;
mod identity;
mod memory;
#[cfg(test)]
#[path = "../../../tests/unit/platform/process/memory/tests.rs"]
mod memory_tests;
mod selection;

pub(crate) use memory::*;
pub(crate) use discovery::{find_processes, process_path};
pub(crate) use selection::{target_foreground_window, target_version};

#[allow(non_upper_case_globals)]
const target_exe: &str = "RobloxPlayerBeta.exe";

pub(crate) fn child_module(child: &mut std::process::Child) -> Result<(usize, usize), ProcessError> {

    if child
        .try_wait()
        .map_err(|_| ProcessError::Identity("owned child status is unavailable".into()))?
        .is_some()
    {
        return Err(ProcessError::NotFound);
    }
    let module = discovery::find_module(child.id(), target_exe)?;
    if child
        .try_wait()
        .map_err(|_| ProcessError::Identity("owned child status is unavailable".into()))?
        .is_some()
    {
        return Err(ProcessError::NotFound);
    }
    Ok(module)

}
