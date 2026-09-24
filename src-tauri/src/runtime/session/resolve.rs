use super::*;

pub(super) fn resolve_addresses(
    process: &dyn ProcessIo,
    base: usize,
) -> Result<ResolvedAddresses, ProcessError> {
    let fake: usize = read_value(process, base + offsets::fake_data_model::pointer())?;
    let data_model: usize = read_value(process, fake + offsets::fake_data_model::real_data_model())?;
    let mut render_engine: usize = read_value(process, base + offsets::visual_engine::pointer())?;
    if render_engine == 0 {
        let first: usize = read_value(process, data_model + offsets::data_model::to_render_view_1())?;
        let second: usize = read_value(process, first + offsets::data_model::to_render_view_2())?;
        let view: usize = read_value(process, second + offsets::data_model::to_render_view_3())?;
        render_engine = read_value(process, view + offsets::render_view::visual_engine())?;
    }
    if fake == 0 || data_model == 0 || render_engine == 0 {
        return Err(ProcessError::InvalidString);
    }
    let data = Instance::new(process, data_model);
    let stats = data.find_class("Stats")?;
    let ping_item = stats
        .and_then(|stats| {
            find_path(stats, &["Network", "ServerStatsItem", "Data Ping"])
                .ok()
                .flatten()
        })
        .map(|item| item.address)
        .unwrap_or(0);
    let workspace = data
        .find_class("Workspace")?
        .map(|item| item.address)
        .unwrap_or(0);
    let players = data
        .find_class("Players")?
        .map(|item| item.address)
        .unwrap_or(0);
    let local_player = if players != 0 {
        read_value(process, players + offsets::player::local_player())?
    } else {
        0
    };
    if workspace == 0 || players == 0 || local_player == 0 {
        return Err(ProcessError::InvalidString);
    }
    Ok(ResolvedAddresses {
        data_model,
        render_engine,
        workspace,
        players,
        local_player,
        ping_item,
    })
}

pub(super) fn read_ranked_elo(
    process: &dyn ProcessIo,
    player: Instance<'_>,
    enabled: bool,
) -> Option<i32> {
    if !enabled {
        return None;
    }
    for name in ["RankedElo", "Elo", "RankedRating", "Rating"] {
        if let Some(value) = player
            .attribute_string(name)
            .ok()
            .flatten()
            .and_then(|value| value.parse::<i32>().ok())
        {
            return Some(value);
        }
        let Some(attribute) = player.attribute_address(name).ok().flatten() else {
            continue;
        };
        let address = attribute + 0x18;
        if let Ok(value) = read_value::<f64>(process, address)
            && value.is_finite()
            && (value == 0.0 || (1.0..=1_000_000.0).contains(&value))
            && value.fract().abs() < 0.001
        {
            return Some(value as i32);
        }
        if let Ok(value) = read_value::<f32>(process, address)
            && value.is_finite()
            && (value == 0.0 || (1.0..=1_000_000.0).contains(&value))
            && value.fract().abs() < 0.001
        {
            return Some(value as i32);
        }
        if let Ok(value) = read_value::<i64>(process, address)
            && (0..=1_000_000).contains(&value)
        {
            return Some(value as i32);
        }
        if let Ok(value) = read_value::<i32>(process, address)
            && (0..=1_000_000).contains(&value)
        {
            return Some(value);
        }
    }
    None
}

fn find_path<'a>(
    mut instance: Instance<'a>,
    path: &[&str],
) -> Result<Option<Instance<'a>>, ProcessError> {
    for name in path {
        let mut next = None;
        for child in instance.children()? {
            if child.name()? == *name {
                next = Some(child);
                break;
            }
        }
        let Some(found) = next else {
            return Ok(None);
        };
        instance = found;
    }
    Ok(Some(instance))
}

pub(super) fn read_metric(process: &dyn ProcessIo, item: usize) -> Option<f32> {
    if item == 0 {
        return None;
    }
    let address = item + offsets::stats_item::value();
    let double = read_value::<f64>(process, address).ok()?;
    if double.is_finite() && (0.0..=100_000.0).contains(&double) && double >= 0.01 {
        return Some(double as f32);
    }
    let integer = read_value::<u64>(process, address).ok()?;
    if (1..=100_000).contains(&integer) {
        return Some(integer as f32);
    }
    let single = read_value::<f32>(process, address).ok()?;
    (single.is_finite() && (0.01..=100_000.0).contains(&single)).then_some(single)
}

pub(super) fn normalize_ping_ms(value: f32) -> Option<f32> {
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    let ping_ms = if value < 1.0 { value * 1_000.0 } else { value };
    (ping_ms.is_finite() && ping_ms <= 2_000.0).then_some(ping_ms)
}

pub(crate) fn string_error(error: ProcessError) -> String {
    error.to_string()
}
