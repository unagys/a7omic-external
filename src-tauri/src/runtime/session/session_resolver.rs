use super::*;

pub(super) fn resolve_addresses(
    process: &dyn ProcessIo,
    base: usize,
) -> Result<ResolvedAddresses, ProcessError> {
    let fake: usize = read_value(process, base + offsets::fake_data_model::POINTER)?;
    let data_model: usize = read_value(process, fake + offsets::fake_data_model::REAL_DATA_MODEL)?;
    let mut render_engine: usize = read_value(process, base + offsets::visual_engine::POINTER)?;
    if render_engine == 0 {
        let first: usize = read_value(process, data_model + offsets::data_model::TO_RENDER_VIEW_1)?;
        let second: usize = read_value(process, first + offsets::data_model::TO_RENDER_VIEW_2)?;
        let view: usize = read_value(process, second + offsets::data_model::TO_RENDER_VIEW_3)?;
        render_engine = read_value(process, view + offsets::render_view::VISUAL_ENGINE)?;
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
    let lighting = data
        .find_class("Lighting")?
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
        read_value(process, players + offsets::player::LOCAL_PLAYER)?
    } else {
        0
    };
    if workspace == 0 || players == 0 || local_player == 0 {
        return Err(ProcessError::InvalidString);
    }
    Ok(ResolvedAddresses {
        network_client: data
            .find_class("NetworkClient")?
            .map(|item| item.address)
            .unwrap_or(0),
        user_input_service: data
            .find_class("UserInputService")?
            .map(|item| item.address)
            .unwrap_or(0),
        data_model,
        render_engine,
        lighting,
        workspace,
        players,
        local_player,
        ping_item,
    })
}

pub(super) fn require_connection(process: &dyn ProcessIo, client: usize) -> Result<(), String> {
    if client == 0 {
        return Err("Roblox game connection is unavailable".to_string());
    }
    let children = Instance::new(process, client)
        .children()
        .map_err(|error| format!("Roblox game connection is unreadable: {error}"))?;
    if children.is_empty() {
        return Err("Roblox game connection ended or is still loading".to_string());
    }
    Ok(())
}

pub(super) fn read_user_id(process: &TargetProcess, player: usize) -> Option<u64> {
    process
        .read::<u64>(player + offsets::player::USER_ID)
        .ok()
        .filter(|value| *value != 0)
}

pub(super) fn humanoid(process: &TargetProcess, player: usize) -> Result<usize, String> {
    let character = Instance::new(process, player)
        .model()
        .map_err(string_error)?
        .ok_or_else(|| "player character is unavailable".to_string())?;
    character
        .find_class("Humanoid")
        .map_err(string_error)?
        .map(|instance| instance.address)
        .ok_or_else(|| "player humanoid is unavailable".to_string())
}

pub(super) fn text_input(process: &dyn ProcessIo, service: usize) -> Result<bool, String> {
    if service == 0 {
        return Err("Roblox text input state is unavailable".to_string());
    }
    let window = read_value::<usize>(
        process,
        service + offsets::user_input_service::WINDOW_INPUT_STATE,
    )
    .map_err(|_| "Roblox text input state is unreadable".to_string())?;
    if window < 0x1_0000 || window % std::mem::align_of::<usize>() != 0 {
        return Err("Roblox text input state is unavailable".to_string());
    }
    read_value::<usize>(
        process,
        window + offsets::window_input_state::CURRENT_TEXT_BOX,
    )
    .map(|textbox| textbox != 0)
    .map_err(|_| "Roblox text input focus is unreadable".to_string())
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
    let address = item + offsets::stats_item::VALUE;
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
