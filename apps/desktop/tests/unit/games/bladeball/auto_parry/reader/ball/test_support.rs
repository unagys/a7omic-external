use super::*;

#[cfg(test)]
pub(crate) fn scan_ball(
    process: &dyn ProcessIo,
    folder: usize,
    local_name: Option<&str>,
    now: Instant,
    candidates: &mut std::collections::HashMap<usize, CachedBall>,
    markers: &mut std::collections::HashMap<usize, Option<crate::sdk::AttributeCache>>,
) -> Result<Option<CachedBall>, String> {

    let children = Instance::new(process, folder).children().map_err(|error| error.to_string())?;
    Ok(scan_ball_children(process, folder, children, local_name, now, candidates, markers))

}
