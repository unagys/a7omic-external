use crate::process::TargetProcess;

#[derive(Clone, Debug, Default)]
pub(crate) struct ResolvedAddresses {
    pub(crate) data_model: usize,
    pub(crate) render_engine: usize,
    pub(crate) workspace: usize,

    pub(crate) players: usize,
    pub(crate) local_player: usize,
    pub(crate) ping: Option<PingAddresses>,
}

#[derive(Clone, Debug)]
pub(crate) struct PingAddresses {
    pub(crate) ancestry: [usize; 5],
    pub(crate) vtable: usize,
    pub(crate) average: usize,

    pub(crate) parent_offset: usize,
    pub(crate) data_model_slot: usize,
    pub(crate) data_model_offset: usize,
}

pub(crate) struct ProcessSession {
    pub(crate) process: TargetProcess,
    pub(crate) addresses: ResolvedAddresses,
}
