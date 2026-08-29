use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::games::game_runtime::GameModifierHost;
use crate::offsets;
use crate::process::{ProcessIo, TargetProcess, read_value};
use crate::sdk::Instance;
use crate::services::world::{GeneratorProgress, WorldEntityKind, WorldEntityObservation};
use crate::shared::latest_slot::LatestSlot;

const __WORLD_SCAN_INTERVAL: Duration = Duration::from_millis(500);
const __MAX_WORLD_NODES: usize = 4_096;
const __MAX_WORLD_DEPTH: u16 = 12;

#[derive(Debug)]
struct WorldScanRequest {
    workspace: usize,
}

#[derive(Debug, Default)]
struct WorldMailbox {
    request: LatestSlot<WorldScanRequest>,
    result: LatestSlot<Result<Vec<WorldEntityObservation>, String>>,
}

pub(crate) struct WorldObserver {
    mailbox: Arc<WorldMailbox>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    last_request: Option<Instant>,
}

impl WorldObserver {
    pub(crate) fn spawn(process: TargetProcess) -> Result<Self, String> {
        let mailbox = Arc::new(WorldMailbox::default());
        let worker_mailbox = Arc::clone(&mailbox);
        let running = Arc::new(AtomicBool::new(true));
        let worker_running = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("a7omic-violence-world".to_string())
            .spawn(move || {
                while worker_running.load(Ordering::Acquire) {
                    let Some(request) = worker_mailbox.request.wait(Duration::from_millis(50))
                    else {
                        continue;
                    };
                    worker_mailbox
                        .result
                        .publish(scan_world(&process, request.workspace));
                }
            })
            .map_err(|error| {
                format!("violence district world observer could not start: {error}")
            })?;
        Ok(Self {
            mailbox,
            running,
            thread: Some(thread),
            last_request: None,
        })
    }

    pub(crate) fn refresh(
        &mut self,
        host: &dyn GameModifierHost,
        now: Instant,
    ) -> Option<Result<Vec<WorldEntityObservation>, String>> {
        let workspace = host.workspace();
        if workspace != 0
            && self
                .last_request
                .is_none_or(|last| now.saturating_duration_since(last) >= __WORLD_SCAN_INTERVAL)
        {
            self.last_request = Some(now);
            self.mailbox.request.publish(WorldScanRequest { workspace });
        }
        self.mailbox.result.take()
    }
}

impl Drop for WorldObserver {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.mailbox.request.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn scan_world(
    process: &dyn ProcessIo,
    workspace_address: usize,
) -> Result<Vec<WorldEntityObservation>, String> {
    let workspace = Instance::new(process, workspace_address);
    let Some(map) = find_map(workspace)? else {
        return Ok(Vec::new());
    };
    let mut observations = Vec::new();
    let mut seen = HashSet::new();
    for (instance, _) in map
        .descendants(__MAX_WORLD_NODES, __MAX_WORLD_DEPTH)
        .map_err(|error| error.to_string())?
    {
        let name = instance.name().unwrap_or_default();
        let Some(kind) = classify_world_entity(&name) else {
            continue;
        };
        let Some(position) = entity_position(instance) else {
            continue;
        };
        if !seen.insert(instance.address) {
            continue;
        }
        observations.push(WorldEntityObservation {
            address: instance.address,
            kind,
            name,
            position,
            generator_progress: (kind == WorldEntityKind::Generator)
                .then(|| read_generator_progress(process, instance))
                .flatten(),
        });
    }
    Ok(observations)
}

fn find_map(workspace: Instance<'_>) -> Result<Option<Instance<'_>>, String> {
    if let Some(map) = workspace
        .find_child("Map")
        .map_err(|error| error.to_string())?
    {
        return Ok(Some(map));
    }
    workspace
        .find_child("CurrentMap")
        .map_err(|error| error.to_string())
}

fn entity_position(instance: Instance<'_>) -> Option<crate::shared::shared_math::Vec3> {
    instance.position().ok().flatten().or_else(|| {
        instance
            .children()
            .ok()?
            .into_iter()
            .find_map(|child| child.position().ok().flatten())
    })
}

fn classify_world_entity(name: &str) -> Option<WorldEntityKind> {
    let normalized = name
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect::<String>();
    if normalized.contains("generator") {
        Some(WorldEntityKind::Generator)
    } else if normalized.contains("exitgate") || normalized.contains("finishline") {
        Some(WorldEntityKind::ExitGate)
    } else if normalized.contains("hook") {
        Some(WorldEntityKind::Hook)
    } else if normalized.contains("pallet") {
        Some(WorldEntityKind::Pallet)
    } else if normalized.contains("window") {
        Some(WorldEntityKind::Window)
    } else if normalized.contains("hatch") {
        Some(WorldEntityKind::Hatch)
    } else {
        None
    }
}

fn read_generator_progress(
    process: &dyn ProcessIo,
    generator: Instance<'_>,
) -> Option<GeneratorProgress> {
    let current = read_progress_value(process, generator, &["RepairProgress", "Progress"])?;
    let maximum = read_progress_value(
        process,
        generator,
        &["RepairProgressMax", "MaxRepairProgress", "MaxProgress"],
    )?;
    (maximum > 0.0 && current >= 0.0 && current <= maximum)
        .then_some(GeneratorProgress { current, maximum })
}

fn read_progress_value(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
    names: &[&str],
) -> Option<f32> {
    let child = names
        .iter()
        .find_map(|name| instance.find_child(name).ok().flatten())?;
    let address = child.address.checked_add(offsets::stats_item::VALUE)?;
    let double = read_value::<f64>(process, address)
        .ok()
        .filter(|value| value.is_finite() && (0.0..=100_000.0).contains(value))
        .map(|value| value as f32);
    double.or_else(|| {
        read_value::<f32>(process, address)
            .ok()
            .filter(|value| value.is_finite() && (0.0..=100_000.0).contains(value))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_violence_district_world_entities_from_names() {
        assert_eq!(
            classify_world_entity("Generator_01"),
            Some(WorldEntityKind::Generator)
        );
        assert_eq!(
            classify_world_entity("Pallet-2"),
            Some(WorldEntityKind::Pallet)
        );
        assert_eq!(
            classify_world_entity("WindowFrame"),
            Some(WorldEntityKind::Window)
        );
        assert_eq!(
            classify_world_entity("Exit_Gate_A"),
            Some(WorldEntityKind::ExitGate)
        );
        assert_eq!(classify_world_entity("Hook_3"), Some(WorldEntityKind::Hook));
        assert_eq!(classify_world_entity("Hatch"), Some(WorldEntityKind::Hatch));
    }

    #[test]
    fn ignores_names_without_a_world_kind() {
        assert_eq!(classify_world_entity("Map"), None);
        assert_eq!(classify_world_entity("FinishPlatform"), None);
    }
}
