use super::*;

pub(super) fn entity_position(instance: Instance<'_>) -> Option<crate::shared::shared_math::Vec3> {
    base_part_position(instance).or_else(|| {
        instance
            .descendants(__MAX_ENTITY_POSITION_NODES, __MAX_ENTITY_POSITION_DEPTH)
            .ok()?
            .into_iter()
            .find_map(|(child, _)| base_part_position(child))
    })
}

pub(super) fn base_part_position(
    instance: Instance<'_>,
) -> Option<crate::shared::shared_math::Vec3> {
    let class = instance.class().ok()?;
    if !is_base_part_class(&class) {
        return None;
    }
    instance
        .position()
        .ok()
        .flatten()
        .filter(position_is_finite)
}

pub(super) fn position_is_finite(position: &crate::shared::shared_math::Vec3) -> bool {
    position.x.is_finite() && position.y.is_finite() && position.z.is_finite()
}

pub(super) fn is_world_entity_class(kind: WorldEntityKind, class: &str) -> bool {
    class == "Model" || (kind == WorldEntityKind::Pallet && class == "MeshPart")
}

pub(super) fn classify_world_entity(name: &str) -> Option<WorldEntityKind> {
    let normalized = normalize_world_name(name)?;
    let numbered_generator = normalized.strip_prefix("generator").is_some_and(|suffix| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    });
    let lettered_exit_gate = normalized.strip_prefix("exitgate").is_some_and(|suffix| {
        suffix.len() == 1 && suffix.bytes().all(|byte| byte.is_ascii_alphabetic())
    });
    if normalized == "generator" || numbered_generator {
        Some(WorldEntityKind::Generator)
    } else if normalized == "gate" || normalized == "exitgate" || lettered_exit_gate {
        Some(WorldEntityKind::ExitGate)
    } else if normalized == "hook" {
        Some(WorldEntityKind::Hook)
    } else if normalized == "palletwrong" || normalized == "palletmodel" {
        Some(WorldEntityKind::Pallet)
    } else if normalized == "window" || normalized == "windowframe" {
        Some(WorldEntityKind::Window)
    } else if normalized == "hatch" {
        Some(WorldEntityKind::Hatch)
    } else {
        None
    }
}

fn normalize_world_name(name: &str) -> Option<String> {
    let mut normalized = String::with_capacity(name.len());
    let mut separated = false;

    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            normalized.push(character.to_ascii_lowercase());
            separated = false;
        } else if matches!(character, '_' | '-' | ' ') && !normalized.is_empty() && !separated {
            separated = true;
        } else {
            return None;
        }
    }

    (!normalized.is_empty() && !separated).then_some(normalized)
}

pub(super) fn read_pallet(instance: Instance<'_>, map: usize) -> Option<(PalletState, Vec3)> {
    let parent = instance.parent().ok().flatten()?;
    let name = instance.name().ok()?;
    let class = instance.class().ok()?;
    let collection = parent.name().ok()?.eq_ignore_ascii_case("Pallets");
    pallet_scope(parent, map)?;
    let (state, interaction_position) =
        if class == "MeshPart" && name.eq_ignore_ascii_case("PalletModel") {
            // a mesh inside Palletwrong is geometry, not another gameplay entity.
            if !collection && parent.address != map {
                return None;
            }
            (
                pallet_part_state(instance, parent.address)?,
                base_part_position(instance)?,
            )
        } else if class == "Model" && name.eq_ignore_ascii_case("Palletwrong") {
            if !collection && parent.address != map {
                return None;
            }
            let primary = if collection {
                None
            } else {
                Some(instance.primary_part().ok().flatten()?.address)
            };
            let mut primary_seen = primary.is_none();
            let mut seen = [false; 2];
            let mut state = None;
            let mut interaction_position = None;
            for child in instance
                .children_complete(__MAX_ENTITY_POSITION_NODES)
                .ok()?
            {
                let name = child.name().ok()?;
                let index = if name.eq_ignore_ascii_case("HumanoidRootPart") {
                    0
                } else if name.eq_ignore_ascii_case("PrimaryPartPallet") {
                    1
                } else {
                    continue;
                };
                if seen[index] {
                    return None;
                }
                seen[index] = true;
                primary_seen |= primary == Some(child.address);
                let next = pallet_part_state(child, instance.address)?;
                if state.is_some_and(|state| state != next) {
                    return None;
                }
                if child.name().ok()? != name {
                    return None;
                }
                state = Some(next);
                let position = base_part_position(child)?;
                if index == 1 || interaction_position.is_none() {
                    interaction_position = Some(position);
                }
            }
            if !primary_seen
                || primary.is_some_and(|primary| {
                    instance
                        .primary_part()
                        .ok()
                        .flatten()
                        .map(|part| part.address)
                        != Some(primary)
                })
            {
                return None;
            }
            (state?, interaction_position?)
        } else {
            return None;
        };
    if instance.parent().ok()?.map(|parent| parent.address) != Some(parent.address)
        || instance.name().ok()? != name
        || instance.class().ok()? != class
        || (collection && !parent.name().ok()?.eq_ignore_ascii_case("Pallets"))
    {
        return None;
    }
    pallet_scope(parent, map)?;
    Some((state, interaction_position))
}

#[cfg(test)]
pub(super) fn read_pallet_state(instance: Instance<'_>, map: usize) -> Option<PalletState> {
    read_pallet(instance, map).map(|(state, _)| state)
}

pub(super) fn pallet_scope(mut parent: Instance<'_>, map: usize) -> Option<()> {
    if map == 0 {
        return None;
    }
    for _ in 0..=__MAX_WORLD_DEPTH {
        if parent.address == map {
            return Some(());
        }
        let name = parent.name().ok()?;
        if name.eq_ignore_ascii_case("Palletwrong") || name.eq_ignore_ascii_case("PalletModel") {
            return None;
        }
        parent = parent.parent().ok().flatten()?;
    }
    None
}

pub(super) fn pallet_part_state(part: Instance<'_>, parent: usize) -> Option<PalletState> {
    let class = part.class().ok()?;
    if !is_base_part_class(&class)
        || part.parent().ok()?.map(|parent| parent.address) != Some(parent)
    {
        return None;
    }
    let primitive = part.primitive().ok().flatten()?;
    let rotation = part.rotation().ok().flatten()?;
    let up_length = rotation.data[1].powi(2) + rotation.data[4].powi(2) + rotation.data[7].powi(2);

    if !rotation.data.into_iter().all(f32::is_finite)
        || !(0.99..=1.01).contains(&up_length)
        || part.primitive().ok()? != Some(primitive)
        || part.parent().ok()?.map(|parent| parent.address) != Some(parent)
        || part.class().ok()? != class
    {
        return None;
    }
    Some(if rotation.data[4].abs() >= 0.65 {
        PalletState::Available
    } else {
        PalletState::Dropped
    })
}

pub(super) fn read_generator_progress(
    process: &dyn ProcessIo,
    generator: Instance<'_>,
) -> Option<GeneratorProgress> {
    let typed = generator.typed_attributes().ok().flatten();
    let current = typed
        .as_ref()
        .and_then(|attributes| attributes.number("RepairProgress"))
        .or_else(|| {
            typed
                .is_none()
                .then(|| generator.attribute_number("RepairProgress").ok().flatten())
                .flatten()
        })
        .filter(|value| value.is_finite() && (0.0..=100.0).contains(value));
    if let Some(current) = current {
        return Some(GeneratorProgress {
            current: current as f32,
            maximum: 100.0,
        });
    }

    let current = read_progress_value(process, generator, &["RepairProgress", "Progress"])?;
    let maximum = read_progress_value(
        process,
        generator,
        &["RepairProgressMax", "MaxRepairProgress", "MaxProgress"],
    )?;
    (maximum > 0.0 && current >= 0.0 && current <= maximum)
        .then_some(GeneratorProgress { current, maximum })
}

pub(super) fn read_progress_value(
    process: &dyn ProcessIo,
    instance: Instance<'_>,
    names: &[&str],
) -> Option<f32> {
    let children = instance
        .children_complete(4_096)
        .ok()?
        .into_iter()
        .map(|child| child.name().map(|name| (child, name)))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    for name in names {
        let mut candidates = children
            .iter()
            .filter(|(_, actual)| actual.as_str() == *name);
        let Some((child, _)) = candidates.next() else {
            continue;
        };
        if candidates.next().is_some()
            || child.parent().ok()?.map(|parent| parent.address) != Some(instance.address)
        {
            return None;
        }
        let class = child.class().ok()?;
        let (offset, integer) = match class.as_str() {
            "NumberValue" | "DoubleConstrainedValue" => (offsets::misc::VALUE, false),
            "IntValue" | "IntConstrainedValue" => (offsets::misc::VALUE, true),
            "StatsItem" | "IntValueInstance" | "DoubleValueInstance" => {
                (offsets::stats_item::VALUE, false)
            }
            _ => return None,
        };
        let address = child.address.checked_add(offset)?;
        let value = if integer {
            read_value::<i64>(process, address).ok()? as f64
        } else {
            read_value::<f64>(process, address).ok()?
        };
        if !value.is_finite()
            || !(0.0..=100_000.0).contains(&value)
            || child.parent().ok()?.map(|parent| parent.address) != Some(instance.address)
            || child.class().ok()? != class
            || child.name().ok()? != *name
        {
            return None;
        }
        return Some(value as f32);
    }
    None
}
