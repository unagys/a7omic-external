use crate::recorder::RecorderStateDto;
use crate::runtime::RuntimeControl;

#[tauri::command]
pub(crate) fn start_gameplay_recording(runtime: tauri::State<'_, RuntimeControl>) -> Result<RecorderStateDto, String> {

    runtime.start_gameplay_recording()

}

#[tauri::command]
pub(crate) fn stop_gameplay_recording(runtime: tauri::State<'_, RuntimeControl>) -> Result<RecorderStateDto, String> {

    runtime.stop_gameplay_recording()

}

#[tauri::command]
pub(crate) fn get_gameplay_recorder_state(
    runtime: tauri::State<'_, RuntimeControl>,
) -> Result<RecorderStateDto, String> {

    runtime.get_gameplay_recorder_state()

}
