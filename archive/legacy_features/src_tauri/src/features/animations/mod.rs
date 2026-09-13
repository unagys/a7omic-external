#![allow(non_upper_case_globals)]

use crate::offsets;
use crate::sdk::{Instance, read_string};
use crate::settings::AppSettings;

use super::{EngineSession, string_error};

const __idle_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921315373",
    "http://www.roblox.com/asset/?id=10921316709",
    "http://www.roblox.com/asset/?id=10921344533",
    "http://www.roblox.com/asset/?id=10921345304",
    "http://www.roblox.com/asset/?id=656117400",
    "http://www.roblox.com/asset/?id=656118341",
    "http://www.roblox.com/asset/?id=616136790",
    "http://www.roblox.com/asset/?id=616138447",
    "http://www.roblox.com/asset/?id=616006778",
    "http://www.roblox.com/asset/?id=616008087",
    "http://www.roblox.com/asset/?id=616136790",
    "http://www.roblox.com/asset/?id=616138447",
    "http://www.roblox.com/asset/?id=742637544",
    "http://www.roblox.com/asset/?id=742638445",
    "http://www.roblox.com/asset/?id=616111295",
    "http://www.roblox.com/asset/?id=616113536",
    "http://www.roblox.com/asset/?id=845397899",
    "http://www.roblox.com/asset/?id=845400520",
    "http://www.roblox.com/asset/?id=782841498",
    "http://www.roblox.com/asset/?id=782845736",
    "http://www.roblox.com/asset/?id=5319828216",
    "http://www.roblox.com/asset/?id=5319831086",
    "http://www.roblox.com/asset/?id=10921144709",
];

const __run_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921320299",
    "http://www.roblox.com/asset/?id=616163682",
    "http://www.roblox.com/asset/?id=656118852",
    "http://www.roblox.com/asset/?id=616140816",
    "http://www.roblox.com/asset/?id=616010382",
    "http://www.roblox.com/asset/?id=616140816",
    "http://www.roblox.com/asset/?id=742638842",
    "http://www.roblox.com/asset/?id=616117076",
    "http://www.roblox.com/asset/?id=845386501",
    "http://www.roblox.com/asset/?id=782842708",
    "http://www.roblox.com/asset/?id=5319844329",
    "http://www.roblox.com/asset/?id=10921148209",
];

const __walk_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921326949",
    "http://www.roblox.com/asset/?id=616168032",
    "http://www.roblox.com/asset/?id=656121766",
    "http://www.roblox.com/asset/?id=616146177",
    "http://www.roblox.com/asset/?id=616013216",
    "http://www.roblox.com/asset/?id=616146177",
    "http://www.roblox.com/asset/?id=742640026",
    "http://www.roblox.com/asset/?id=616122287",
    "http://www.roblox.com/asset/?id=845403856",
    "http://www.roblox.com/asset/?id=782843345",
    "http://www.roblox.com/asset/?id=5319847204",
    "http://www.roblox.com/asset/?id=10921152678",
];

const __jump_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921322186",
    "http://www.roblox.com/asset/?id=616161997",
    "http://www.roblox.com/asset/?id=656117878",
    "http://www.roblox.com/asset/?id=616139451",
    "http://www.roblox.com/asset/?id=616008936",
    "http://www.roblox.com/asset/?id=616139451",
    "http://www.roblox.com/asset/?id=742637942",
    "http://www.roblox.com/asset/?id=616115533",
    "http://www.roblox.com/asset/?id=845398858",
    "http://www.roblox.com/asset/?id=782847020",
    "http://www.roblox.com/asset/?id=5319841935",
    "http://www.roblox.com/asset/?id=10921149743",
];

const __fall_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921321317",
    "http://www.roblox.com/asset/?id=616157476",
    "http://www.roblox.com/asset/?id=656115606",
    "http://www.roblox.com/asset/?id=616134815",
    "http://www.roblox.com/asset/?id=616005863",
    "http://www.roblox.com/asset/?id=616134815",
    "http://www.roblox.com/asset/?id=742637151",
    "http://www.roblox.com/asset/?id=616118211",
    "http://www.roblox.com/asset/?id=845396048",
    "http://www.roblox.com/asset/?id=782846423",
    "http://www.roblox.com/asset/?id=5319839762",
    "http://www.roblox.com/asset/?id=10921148939",
];

const __climb_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921318401",
    "http://www.roblox.com/asset/?id=616161575",
    "http://www.roblox.com/asset/?id=656121578",
    "http://www.roblox.com/asset/?id=616138447",
    "http://www.roblox.com/asset/?id=616008936",
];

const __swim_animations: &[&str] = &[
    "http://www.roblox.com/asset/?id=10921327147",
    "http://www.roblox.com/asset/?id=616159375",
    "http://www.roblox.com/asset/?id=656121397",
    "http://www.roblox.com/asset/?id=616137002",
    "http://www.roblox.com/asset/?id=616009220",
];

impl EngineSession {
    pub fn tick_animations(&mut self, settings: &AppSettings) -> Result<(), String> {
        if !settings.exploits.animation_changer {
            return self.restore_animations();
        }
        let animate_address = {
            let local = Instance::new(&self.process, self.addresses.local_player);
            let Some(character) = local.model().map_err(string_error)? else {
                return Ok(());
            };
            let Some(animate) = character.find_child("Animate").map_err(string_error)? else {
                return Ok(());
            };
            animate.address
        };

        /* self.set_animation(
            animate_address, -- ID
            &["idle", "Animation1"],
            __idle_animations,
            settings.exploits.idle_animation,
        )?; */

        self.set_animation(
            animate_address,
            &["idle", "Animation2"],
            __idle_animations,
            settings.exploits.idle_animation,
        )?;
        self.set_animation(
            animate_address,
            &["run", "RunAnim"],
            __run_animations,
            settings.exploits.run_animation,
        )?;
        self.set_animation(
            animate_address,
            &["walk", "WalkAnim"],
            __walk_animations,
            settings.exploits.walk_animation,
        )?;
        self.set_animation(
            animate_address,
            &["jump", "JumpAnim"],
            __jump_animations,
            settings.exploits.jump_animation,
        )?;
        self.set_animation(
            animate_address,
            &["fall", "FallAnim"],
            __fall_animations,
            settings.exploits.fall_animation,
        )?;
        self.set_animation(
            animate_address,
            &["climb", "ClimbAnim"],
            __climb_animations,
            settings.exploits.climb_animation,
        )?;
        self.set_animation(
            animate_address,
            &["swim", "Swim"],
            __swim_animations,
            settings.exploits.swim_animation,
        )?;
        Ok(())
    }

    fn set_animation(
        &mut self,
        root: usize,
        path: &[&str],
        choices: &[&str],
        index: u8,
    ) -> Result<(), String> {
        let mut current = Instance::new(&self.process, root);
        for name in path {
            let Some(next) = current.find_child(name).map_err(string_error)? else {
                return Ok(());
            };
            current = next;
        }
        let Some(value) = choices.get(index as usize) else {
            return Ok(());
        };
        let address = current.address + offsets::misc::ANIMATION_ID;
        if !self.animation_restore.contains_key(&address) {
            let original = read_string(&self.process, address).map_err(string_error)?;
            self.animation_restore.insert(address, original);
        }
        self.process
            .write_string(address, value)
            .map_err(string_error)
    }

    pub(super) fn restore_animations(&mut self) -> Result<(), String> {
        for (address, value) in &self.animation_restore {
            self.process
                .write_string(*address, value)
                .map_err(string_error)?;
        }
        self.animation_restore.clear();
        Ok(())
    }
}
