use crate::process::TargetProcess;

#[derive(Clone, Debug, Default)]
pub(crate) struct ResolvedAddresses {
    pub(crate) data_model: usize,
    pub(crate) network_client: usize,
    pub(crate) render_engine: usize,
    pub(crate) lighting: usize,
    pub(crate) workspace: usize,
    pub(crate) players: usize,
    pub(crate) local_player: usize,
    pub(crate) ping_item: usize,
    pub(crate) user_input_service: usize,
    pub(crate) mouse_service: usize,
}

pub(crate) struct ProcessSession {
    pub(crate) process: TargetProcess,
    pub(crate) addresses: ResolvedAddresses,
}
