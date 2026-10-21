#![allow(non_upper_case_globals)]

mod __bytecode;
mod __emit;
mod __opcode;
mod __quality;

pub const __attribution: &str = "A7OMIC Luau Decompiler";

/**begin decompile */
pub fn decompile(bytecode: &[u8]) -> Result<String, String> {

    let chunk = __bytecode::parse(bytecode)?;
    let map = __opcode::detect(&chunk)?;
    let options = luau_lifter::DecompileOptions {
        control_flow_policy: luau_lifter::ControlFlowOutputPolicy::StrictNoSyntheticControl,
        ..Default::default()
    };
    let structured = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        luau_lifter::try_decompile_bytecode_with_options(bytecode, map.decode_key(), None, options)
    }))
    .map_err(|_| "primary structured decompiler panicked".to_string())
    .and_then(|result| result);
    if let Ok(source) = structured
        && __quality::accept(&source, chunk.protos.len()).is_ok()
    {
        return Ok(__quality::brand(&source));
    }

    let secondary = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        luau_core::decompile(bytecode).map_err(|error| error.to_string())
    }))
    .map_err(|_| "secondary structured decompiler panicked".to_string())
    .and_then(|result| result);
    match secondary {

        Ok(source) if __quality::accept(&source, chunk.protos.len()).is_ok() => {
            Ok(__quality::brand(&source))
        }
        Ok(_) | Err(_) => __emit::emit(&chunk, map),

    }

}
