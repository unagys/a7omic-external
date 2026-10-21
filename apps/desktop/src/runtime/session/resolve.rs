use super::*;

pub(super) fn data_model(process: &dyn ProcessIo, base: usize) -> Result<usize, ProcessError> {

    let fake_model: usize = read_value(process, add(base, offsets::fake_data_model::pointer())?)?;
    if fake_model == 0 {
        return Err(ProcessError::InvalidString);
    }

    let data_model: usize = read_value(process, add(fake_model, offsets::fake_data_model::real_data_model())?)?;
    if data_model == 0 {
        return Err(ProcessError::InvalidString);
    }

    Ok(data_model)

}

pub(super) fn resolve_addresses(process: &dyn ProcessIo, base: usize) -> Result<ResolvedAddresses, ProcessError> {

    let data_model = data_model(process, base)?;
    let mut render_engine: usize = read_value(process, add(base, offsets::visual_engine::pointer())?)?;
    if render_engine == 0 {

        let first: usize = read_value(process, add(data_model, offsets::data_model::to_render_view_1())?)?;
        let second: usize = read_value(process, add(first, offsets::data_model::to_render_view_2())?)?;
        let view: usize = read_value(process, add(second, offsets::data_model::to_render_view_3())?)?;
        render_engine = read_value(process, add(view, offsets::render_view::visual_engine())?)?;

    }
    if render_engine == 0 {
        return Err(ProcessError::InvalidString);
    }

    let data = Instance::new(process, data_model);
    let workspace = data.find_class("Workspace")?.map(|item| item.address).unwrap_or(0);
    let players = data.find_class("Players")?.map(|item| item.address).unwrap_or(0);
    let local_player = if players != 0 {
        read_value(process, add(players, offsets::player::local_player())?)?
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
        ping: None,
    })

}

pub(super) fn read_ranked_elo(process: &dyn ProcessIo, player: Instance<'_>, enabled: bool) -> Option<i32> {

    if !enabled {
        return None;
    }
    for name in ["RankedElo", "Elo", "RankedRating", "Rating"] {

        if let Some(value) = player.attribute_string(name).ok().flatten().and_then(|value| value.parse::<i32>().ok()) {
            return Some(value);
        }

        let Some(attribute) = player.attribute_address(name).ok().flatten() else {
            continue;
        };
        let address = attribute.checked_add(0x18)?;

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

pub(crate) fn string_error(error: ProcessError) -> String {

    error.to_string()

}

pub(super) fn add(base: usize, offset: usize) -> Result<usize, ProcessError> {

    base.checked_add(offset).ok_or(ProcessError::AddressOverflow { base, offset })

}
