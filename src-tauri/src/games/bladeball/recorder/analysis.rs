use super::*;

pub(super) fn analyze(
    session_id: &str,
    samples: &VecDeque<RecorderSample>,
    parries: &[InputEvent],
) -> LearnedProfileDto {
    let mut distances = Vec::new();
    let mut impacts = Vec::new();
    let mut targeted = 0;
    let mut preparries = 0;
    let mut panic_repeats = 0;
    let mut estimated_successes = 0;
    let mut accepted = 0;
    let mut previous = None;
    let mut bands = [Vec::new(), Vec::new(), Vec::new()];
    let mut band_impacts = [Vec::new(), Vec::new(), Vec::new()];
    let mut learned_passes = HashSet::new();
    let mut ability_contexts: HashMap<String, (usize, usize, usize, Vec<f32>)> = HashMap::new();

    for event in parries {
        let sample = samples
            .iter()
            .rev()
            .find(|sample| sample.at_ms <= event.at_ms)
            .or_else(|| {
                samples
                    .iter()
                    .min_by_key(|sample| sample.at_ms.abs_diff(event.at_ms))
            });
        let Some(sample) = sample else {
            continue;
        };
        let closing = sample.ball.closing_speed.unwrap_or_default();
        let targeted_attack = sample.focused
            && sample.ball.local_alive
            && sample.ball.real_ball
            && sample.ball.local_target
            && sample.ball.distance.is_some_and(|value| value.is_finite())
            && (closing > 5.0
                || (sample.ball.closing_speed.is_none()
                    && sample.ball.approach_dot.unwrap_or_default() > 0.10));
        let nearby_enemy = sample
            .world
            .players
            .iter()
            .any(|player| player.distance <= 18.0);
        let rapid_repeat = previous.is_some_and(|at| event.at_ms.saturating_sub(at) <= 350);
        previous = Some(event.at_ms);
        if rapid_repeat {
            panic_repeats += 1;
        }
        if !targeted_attack && !nearby_enemy {
            continue;
        }
        let pass = (
            sample.ball.ball_id.clone().unwrap_or_default(),
            sample.ball.pass_generation,
        );
        if targeted_attack && !learned_passes.insert(pass) {
            continue;
        }
        accepted += 1;
        if targeted_attack && parry_succeeded(samples, sample, event.at_ms) {
            estimated_successes += 1;
        }
        if let Some(enemy) = sample
            .world
            .players
            .iter()
            .filter(|player| player.distance <= 40.0)
            .min_by(|left, right| left.distance.total_cmp(&right.distance))
            && let Some(ability) = enemy
                .equipped_ability
                .as_deref()
                .filter(|ability| !ability.is_empty())
        {
            let entry = ability_contexts
                .entry(ability.to_string())
                .or_insert_with(|| (0, 0, 0, Vec::new()));
            entry.0 += 1;
            entry.1 += usize::from(sample.ball.local_target);
            entry.2 += usize::from(!sample.ball.local_target);
            entry.3.push(enemy.distance);
        }
        if targeted_attack {
            targeted += 1;
            let speed = sample
                .ball
                .stable_speed
                .or(sample.ball.speed)
                .unwrap_or_default();
            if let Some(distance) = sample.ball.distance.filter(|value| value.is_finite()) {
                distances.push(distance);
                let band = speed_band(speed);
                bands[band].push(distance);
            }
            if let Some(impact) = sample
                .ball
                .time_to_impact_ms
                .filter(|value| value.is_finite() && *value >= 0.0)
            {
                impacts.push(impact);
                let band = speed_band(speed);
                band_impacts[band].push(impact);
            }
        } else if nearby_enemy {
            preparries += 1;
        }
    }

    let speed_bands = ["normal", "fast", "extreme"]
        .into_iter()
        .enumerate()
        .map(|(index, label)| SpeedBandDto {
            label: label.to_string(),
            samples: bands[index].len().max(band_impacts[index].len()),
            median_distance: quantile(&mut bands[index], 0.5),
            median_time_to_impact_ms: quantile(&mut band_impacts[index], 0.5),
        })
        .collect();
    let mut ability_contexts = ability_contexts
        .into_iter()
        .map(
            |(ability, (parries, targeted_parries, preparries, mut distances))| AbilityContextDto {
                ability,
                parries,
                targeted_parries,
                preparries,
                median_enemy_distance: quantile(&mut distances, 0.5),
            },
        )
        .collect::<Vec<_>>();
    ability_contexts.sort_by(|left, right| {
        right
            .parries
            .cmp(&left.parries)
            .then_with(|| left.ability.cmp(&right.ability))
    });
    LearnedProfileDto {
        session_id: session_id.to_string(),
        generated_at_ms: unix_ms(),
        sample_count: samples.len(),
        parry_count: accepted,
        targeted_parries: targeted,
        preparries,
        panic_repeats,
        estimated_successes,
        median_distance: quantile(&mut distances.clone(), 0.5),
        distance_low: quantile(&mut distances.clone(), 0.25),
        distance_high: quantile(&mut distances, 0.75),
        median_time_to_impact_ms: quantile(&mut impacts, 0.5),
        speed_bands,
        ability_contexts,
        notes: vec![
            "Timing samples are limited to the first plausible input in each physical ball pass."
                .to_string(),
            "Panic repeats are counted separately and never shift learned timing bands."
                .to_string(),
            "Action labels are allowlisted; chat text, microphone, and network traffic are not recorded."
                .to_string(),
        ],
    }
}

pub(super) fn parry_succeeded(
    samples: &VecDeque<RecorderSample>,
    sample: &RecorderSample,
    event_at_ms: u64,
) -> bool {
    let mut departed_samples = 0_u8;
    for next in samples
        .iter()
        .filter(|next| next.at_ms > event_at_ms && next.at_ms <= event_at_ms + 900)
    {
        if !next.ball.local_alive {
            return false;
        }
        if next.ball.ball_id != sample.ball.ball_id {
            return true;
        }
        if !next.ball.local_target {
            departed_samples = departed_samples.saturating_add(1);
            if departed_samples >= 2 {
                return true;
            }
        } else {
            departed_samples = 0;
        }
    }
    false
}

pub(super) fn speed_band(speed: f32) -> usize {
    if speed < 180.0 {
        0
    } else if speed < 420.0 {
        1
    } else {
        2
    }
}

pub(super) fn quantile(values: &mut Vec<f32>, quantile: f32) -> Option<f32> {
    values.retain(|value| value.is_finite());
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    let index = ((values.len() - 1) as f32 * quantile).round() as usize;
    values.get(index).copied()
}

pub(super) fn recordings_dir() -> Result<PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "LOCALAPPDATA is unavailable".to_string())?;
    let directory = local.join("Fatomic").join("diagnostics").join("recordings");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory)
}

pub(super) fn write_workspace(path: &Path, workspace: &WorkspaceSnapshot) -> Result<(), String> {
    write_json(path, workspace)
}

pub(super) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    fs::write(path, bytes).map_err(|error| error.to_string())
}

pub(super) fn write_row(
    writer: &mut BufWriter<File>,
    row: &impl Serialize,
    bytes_written: &mut u64,
) -> Result<(), String> {
    let bytes = serde_json::to_vec(row).map_err(|error| error.to_string())?;
    writer
        .write_all(&bytes)
        .map_err(|error| error.to_string())?;
    writer.write_all(b"\n").map_err(|error| error.to_string())?;
    *bytes_written += bytes.len() as u64 + 1;
    Ok(())
}

pub(super) fn key_down(key: u16) -> bool {
    unsafe { GetAsyncKeyState(key as i32) as u16 & 0x8000 != 0 }
}

pub(super) fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
