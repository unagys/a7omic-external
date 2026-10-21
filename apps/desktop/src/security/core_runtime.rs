use parking_lot::Mutex;
use wasmi::{Engine, Linker, Module, Store, TypedFunc};
use zeroize::{Zeroize, Zeroizing};

use crate::auth::AuthPermit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub(crate) enum CoreCapability {
    Input = 1,
    MemoryWrite = 2,
}

pub(crate) struct CorePermit {
    auth: AuthPermit,
    capability: CoreCapability,
    result: u64,
}

impl Drop for CorePermit {
    fn drop(&mut self) {

        self.result.zeroize();

    }
}

impl CorePermit {
    #[cfg(debug_assertions)]
    pub(crate) fn for_dev(auth: AuthPermit, capability: CoreCapability) -> Self {

        Self { auth, capability, result: 1 }

    }

    pub(crate) fn run_if_valid<T>(&self, capability: CoreCapability, action: impl FnOnce() -> T) -> Option<T> {

        if self.capability != capability || self.result == 0 {
            return None;
        }
        self.auth.run_if_valid(action)

    }
}

struct CoreState {
    store: Store<()>,
    authorize: TypedFunc<(i32, i64, i64, i64), i64>,
    clear: TypedFunc<(), ()>,
}

pub(crate) struct CoreRuntime {
    state: Mutex<CoreState>,
    key_words: Zeroizing<[u64; 4]>,
}

impl CoreRuntime {
    pub(crate) fn load(bytes: &[u8], bind_key: &[u8; 32]) -> Result<Self, String> {

        let engine = Engine::default();
        let module =
            Module::new(&engine, bytes).map_err(|_| "decrypted A7MC core is not valid WebAssembly".to_string())?;
        let mut store = Store::new(&engine, ());
        let linker = Linker::<()>::new(&engine);
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|_| "decrypted A7MC core has unsupported imports or startup".to_string())?;
        let authorize = instance
            .get_typed_func::<(i32, i64, i64, i64), i64>(&store, "a7mc_authorize")
            .map_err(|_| "decrypted A7MC core ABI is invalid".to_string())?;
        let bind = instance
            .get_typed_func::<(i64, i64, i64, i64), i64>(&store, "a7mc_bind")
            .map_err(|_| "decrypted A7MC core ABI is invalid".to_string())?;
        let clear = instance
            .get_typed_func::<(), ()>(&store, "a7mc_clear")
            .map_err(|_| "decrypted A7MC core ABI is invalid".to_string())?;
        let key_words = Zeroizing::new([
            u64::from_be_bytes(bind_key[0..8].try_into().expect("fixed key chunk")),
            u64::from_be_bytes(bind_key[8..16].try_into().expect("fixed key chunk")),
            u64::from_be_bytes(bind_key[16..24].try_into().expect("fixed key chunk")),
            u64::from_be_bytes(bind_key[24..32].try_into().expect("fixed key chunk")),
        ]);
        let receipt = match bind
            .call(&mut store, (key_words[0] as i64, key_words[1] as i64, key_words[2] as i64, key_words[3] as i64))
        {

            Ok(receipt) => receipt,
            Err(_) => {

                let _ = clear.call(&mut store, ());
                return Err("decrypted A7MC core rejected session binding".to_string());

            }

        };
        if receipt as u64 != bind_receipt(&key_words) {

            let _ = clear.call(&mut store, ());
            return Err("decrypted A7MC core rejected session binding".to_string());

        }
        Ok(Self {
            state: Mutex::new(CoreState { store, authorize, clear }),
            key_words,
        })

    }

    pub(crate) fn authorize(
        &self,
        auth: AuthPermit,
        capability: CoreCapability,
        generation: u64,
        sequence: u64,
    ) -> Result<CorePermit, String> {

        if !auth.is_valid() {
            return Err("authentication expired before core dispatch".to_string());
        }
        let epoch = auth.epoch();
        let mut state = self.state.lock();
        let authorize = state.authorize;
        let result = authorize
            .call(&mut state.store, (capability as i32, generation as i64, sequence as i64, epoch as i64))
            .map_err(|_| "decrypted A7MC core rejected the dispatch".to_string())? as u64;
        if result != authorize_receipt(&self.key_words, capability, generation, sequence, epoch) {
            return Err("decrypted A7MC core denied the dispatch".to_string());
        }
        if !auth.is_valid() {
            return Err("authentication expired during core dispatch".to_string());
        }
        Ok(CorePermit { auth, capability, result })

    }
}

fn bind_receipt(key_words: &[u64; 4]) -> u64 {

    (key_words[0] ^ key_words[1].rotate_left(13) ^ key_words[2].rotate_left(31) ^ key_words[3].rotate_right(17)) | 1

}

fn authorize_receipt(
    key_words: &[u64; 4],
    capability: CoreCapability,
    generation: u64,
    sequence: u64,
    epoch: u64,
) -> u64 {

    (generation.rotate_left(17)
        ^ sequence.rotate_right(29)
        ^ epoch
        ^ key_words[0]
        ^ key_words[1].rotate_left(11)
        ^ key_words[2].rotate_right(23)
        ^ key_words[3]
        ^ (capability as u64).wrapping_mul(4_354_685_564_936_845_355)
        ^ 4_708_316_460_051_849_797)
        | 1

}

impl Drop for CoreRuntime {
    fn drop(&mut self) {

        let state = self.state.get_mut();
        let clear = state.clear;
        let _ = clear.call(&mut state.store, ());

    }
}

#[cfg(test)]
#[path = "../../tests/unit/security/core_runtime/inline_tests.rs"]
mod tests;
