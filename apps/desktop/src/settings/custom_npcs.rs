use super::*;

const __max_custom_npcs: usize = 32;
const __max_name_length: usize = 48;
const __max_path_length: usize = 256;

impl UniversalSettings {
    pub(crate) fn custom_npc(&self, id: &str) -> Option<&UniversalNpcSettings> {

        self.npcs.iter().find(|npc| npc.id == id)

    }

    pub(crate) fn validate_custom_npcs(&self) -> Result<(), String> {

        if self.npcs.len() > __max_custom_npcs {
            return Err("Universal custom NPCs are limited to 32 entries".to_string());
        }
        let mut ids = std::collections::HashSet::with_capacity(self.npcs.len());
        let mut names = std::collections::HashSet::with_capacity(self.npcs.len());
        for npc in &self.npcs {

            let id = uuid::Uuid::parse_str(&npc.id)
                .map_err(|_| "Universal custom NPC ID is invalid".to_string())?
                .hyphenated()
                .to_string();
            if npc.id != id || !ids.insert(id) {
                return Err("Universal custom NPC IDs must be unique canonical UUIDs".to_string());
            }
            let name = normalize_text(&npc.name, __max_name_length, "name")?;
            if name != npc.name || !names.insert(name.to_lowercase()) {
                return Err("Universal custom NPC names must be unique".to_string());
            }
            let path = normalize_text(&npc.path, __max_path_length, "path")?;
            if path != npc.path {
                return Err("Universal custom NPC path is invalid".to_string());
            }
            if npc.path.split(['/', '.']).filter(|part| !part.is_empty()).count() > 32 {
                return Err("Universal custom NPC paths are limited to 32 segments".to_string());
            }
            if !npc.visuals.max_distance.is_finite() || !(10.0..=100_000.0).contains(&npc.visuals.max_distance) {
                return Err("Universal custom NPC visual distance must be between 10 and 100000".to_string());
            }
            if !valid_color(&npc.visuals.color) {
                return Err("Universal custom NPC color must use #RRGGBB".to_string());
            }

        }

        Ok(())

    }
}

fn normalize_text(value: &str, maximum: usize, label: &str) -> Result<String, String> {

    let value = value.trim();
    if value.is_empty() || value.chars().count() > maximum || value.chars().any(char::is_control) {
        return Err(format!(
            "Universal custom NPC {label} must contain 1 to {maximum} visible characters"
        ));
    }

    Ok(value.to_string())

}

fn valid_color(value: &str) -> bool {

    value.len() == 7 && value.starts_with('#') && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)

}

#[cfg(test)]
#[path = "../../tests/unit/settings/custom_npcs/inline_tests.rs"]
mod tests;
