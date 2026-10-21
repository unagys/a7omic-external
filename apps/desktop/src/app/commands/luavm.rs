use super::*;
use crate::services::external_luavm::{self, ExternalLuaVmControl, *};
use crate::services::luau_decompiler::LuauScriptScanDto;

#[tauri::command]
pub(crate) fn get_external_luavm_capabilities(
    auth: tauri::State<'_, AuthControl>,
) -> Result<ExternalLuaVmCapabilitiesDto, String> {

    auth.require_active()?;
    Ok(external_luavm_capabilities())

}

#[tauri::command]
pub(crate) fn get_external_luavm_state(
    auth: tauri::State<'_, AuthControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
) -> Result<ExternalLuaVmStateDto, String> {

    auth.require_active()?;
    Ok(luavm.snapshot())

}

#[tauri::command]
pub(crate) async fn get_external_luavm_ui(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmUiPoll,
) -> Result<ExternalLuaVmUiSnapshot, String> {

    auth.require_active()?;
    runtime.external_luavm_target(request.target_generation.clone()).await?;
    let snapshot = external_luavm::wait_external_luavm_ui(&request).await;
    auth.require_active()?;
    runtime.external_luavm_target(request.target_generation).await?;
    Ok(snapshot)

}

#[tauri::command]
pub(crate) async fn set_external_luavm_ui(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmUiRequest,
) -> Result<(), String> {

    auth.require_active()?;
    runtime.external_luavm_target(request.target_generation.clone()).await?;
    external_luavm::set_external_luavm_ui(request)

}

#[tauri::command]
pub(crate) async fn submit_external_luavm_script(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
    request: ExternalLuaVmRunRequestDto,
) -> Result<ExternalLuaVmRunDto, String> {

    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation.clone()).await?;
    luavm.submit(request, target)

}

#[tauri::command]
pub(crate) fn cancel_external_luavm_script(
    auth: tauri::State<'_, AuthControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
    run_id: String,
) -> Result<ExternalLuaVmRunDto, String> {

    auth.require_active()?;
    luavm.cancel(run_id.trim())

}

#[tauri::command]
pub(crate) fn clear_external_luavm_history(
    auth: tauri::State<'_, AuthControl>,
    luavm: tauri::State<'_, ExternalLuaVmControl>,
) -> Result<ExternalLuaVmStateDto, String> {

    auth.require_active()?;
    Ok(luavm.clear_history())

}

#[tauri::command]
pub(crate) async fn list_external_luavm_scripts(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptScanRequestDto,
) -> Result<LuauScriptScanDto, String> {

    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation).await?;
    tauri::async_runtime::spawn_blocking(move || target.scripts())
        .await
        .map_err(|error| format!("external LuaVM script scan worker failed: {error}"))?

}

#[tauri::command]
pub(crate) async fn get_external_luavm_script_bytecode(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptRequestDto,
) -> Result<ExternalLuaVmBytecodeDto, String> {

    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation).await?;
    tauri::async_runtime::spawn_blocking(move || target.bytecode(&request.script_address))
        .await
        .map_err(|error| format!("external LuaVM bytecode worker failed: {error}"))?

}

#[tauri::command]
pub(crate) async fn get_external_luavm_script_hash(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptRequestDto,
) -> Result<ExternalLuaVmHashDto, String> {

    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation).await?;
    tauri::async_runtime::spawn_blocking(move || target.hash(&request.script_address))
        .await
        .map_err(|error| format!("external LuaVM hash worker failed: {error}"))?

}

#[tauri::command]
pub(crate) async fn decompile_external_luavm_script(
    auth: tauri::State<'_, AuthControl>,
    runtime: tauri::State<'_, RuntimeControl>,
    request: ExternalLuaVmScriptRequestDto,
) -> Result<ExternalLuaVmDecompileDto, String> {

    auth.require_active()?;
    let target = runtime.external_luavm_target(request.target_generation).await?;
    tauri::async_runtime::spawn_blocking(move || target.decompile(&request.script_address))
        .await
        .map_err(|error| format!("external LuaVM decompile worker failed: {error}"))?

}
