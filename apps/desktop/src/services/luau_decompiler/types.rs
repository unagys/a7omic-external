use super::*;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LuauScriptDto {
    pub(crate) address: String,
    pub(crate) name: String,
    pub(crate) class_name: String,
    pub(crate) path: String,
}

#[derive(Clone, Debug)]
pub(crate) struct LuauScript {
    pub(crate) address: usize,
    pub(crate) name: String,
    pub(crate) class_name: String,
    pub(crate) path: String,
}

impl LuauScript {
    pub(crate) fn dto(&self) -> LuauScriptDto {

        LuauScriptDto {
            address: format!("0x{:x}", self.address),
            name: self.name.clone(),
            class_name: self.class_name.clone(),
            path: self.path.clone(),
        }

    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LuauScriptScanDto {
    pub(crate) scripts: Vec<LuauScriptDto>,
    pub(crate) scanned_nodes: usize,
    pub(crate) skipped_nodes: usize,
    pub(crate) truncated: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct LuauScriptScan {
    pub(crate) scripts: Vec<LuauScript>,
    pub(crate) scanned_nodes: usize,
    pub(crate) skipped_nodes: usize,
    pub(crate) truncated: bool,
}

impl LuauScriptScan {
    pub(crate) fn dto(&self) -> LuauScriptScanDto {

        LuauScriptScanDto {
            scripts: self.scripts.iter().map(LuauScript::dto).collect(),
            scanned_nodes: self.scanned_nodes,
            skipped_nodes: self.skipped_nodes,
            truncated: self.truncated,
        }

    }
}

#[derive(Clone, Debug)]
pub(crate) struct LuauBytecode {
    pub(crate) bytes: Vec<u8>,
    pub(crate) compressed_bytes: usize,
}
