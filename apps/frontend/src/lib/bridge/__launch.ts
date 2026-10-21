import { has_backend, invoke_backend } from "./__bridge";

/**begin report launch ready */
export async function report_launch_ready() {

  if (!has_backend()) return false;

  return invoke_backend<boolean>("report_launch_ready");

}
