from collections import defaultdict
import csv
from difflib import SequenceMatcher
import hashlib
from pathlib import Path
import re
import subprocess


root = Path(__file__).resolve().parents[1]
manifest = root / "docs/architecture/source_disposition.csv"
old_roots = {
    "v2_ui_beta/src/": "apps/frontend/src/", "src-tauri/src/": "apps/desktop/src/",
    "v2_ui_beta/": "apps/frontend/", "src-tauri/": "apps/desktop/",
}
frontend_groups = {
    "bladeball/combat": ["__assist.tsx", "__combat.tsx", "__spam.tsx", "__trigger.tsx", "__parry_trace.tsx"],
    "universal/server": ["__server.tsx", "__server_browser.tsx"],
    "universal/luavm": ["__luavm.tsx", "__luavm_types.ts", "__luavm_state.ts", "__luavm_draft.ts", "__luavm_script_list.tsx", "__luavm_display.tsx"],
    "universal/player": ["__player.tsx", "__player_controls.tsx", "__player_list.tsx", "__movement_page.tsx", "__character_page.tsx", "__custom_teams.tsx"],
    "universal/world": ["__world.tsx", "__camera.tsx", "__lighting.tsx"],
    "universal/visuals": ["__visuals.tsx", "__avatar.tsx", "__chams.tsx", "__crosshair.tsx", "__indicators.tsx", "__player_esp.tsx", "__radar.tsx"],
    "universal/visuals/previews": ["previews/__crosshair_preview.tsx", "previews/__radar_preview.tsx"],
}
frontend_rehomes = {
    f"apps/frontend/src/landing/games/{group.split('/')[0]}/{name}":
        f"apps/frontend/src/landing/games/{group}/{Path(name).name}"
    for group, names in frontend_groups.items()
    for name in names
}
frontend_rehomes_inverse = {new: old for old, new in frontend_rehomes.items()}
reviewed_moves = {
    "v2_ui_beta/design-qa.md": "docs/qa/settings_design.md",
    "v2_ui_beta/src/vite-env.d.ts": "apps/frontend/src/vite_env.d.ts",
    "src-tauri/src/app/commands/fflags.rs": "apps/desktop/src/runtime/fastflags.rs",
    "v2_ui_beta/src/landing/__parry_trace.tsx": "apps/frontend/src/landing/games/bladeball/combat/__parry_trace.tsx",
    "v2_ui_beta/src/lib/__universal_presets.ts": "apps/frontend/src/landing/games/universal/__presets.ts",
    "v2_ui_beta/src/landing/__explorer.test.tsx": "apps/frontend/tests/unit/landing/explorer/__explorer.test.tsx",
    "v2_ui_beta/src/landing/__parry_trace.test.tsx": "apps/frontend/tests/unit/landing/games/bladeball/__parry_trace.test.tsx",
    "v2_ui_beta/src/landing/__notification_page.tsx": "apps/frontend/src/landing/notifications/__notification_page.tsx",
    "v2_ui_beta/src/components/__window_controls.tsx": "apps/frontend/src/landing/shell/__window_controls.tsx",
    "src-tauri/src/platform/glass_bitmap.rs": "apps/desktop/src/platform/glass/bitmap.rs",
    "src-tauri/src/app/v2_home/roblox.rs": "apps/desktop/src/app/home/roblox.rs",
    "src-tauri/src/app/web_bridge/http.rs": "apps/desktop/src/app/bridge/http.rs",
    "src-tauri/src/platform/platform_input/cursor.rs": "apps/desktop/src/platform/input/output/cursor.rs",
    "src-tauri/src/platform/platform_input/keyboard.rs": "apps/desktop/src/platform/input/output/keyboard.rs",
    "src-tauri/src/platform/platform_input/pulse.rs": "apps/desktop/src/platform/input/output/pulse.rs",
    "src-tauri/src/platform/platform_input/release.rs": "apps/desktop/src/platform/input/output/release.rs",
    "src-tauri/src/runtime/cadence.rs": "apps/desktop/src/runtime/presentation/cadence.rs",
    "src-tauri/src/runtime/system_telemetry.rs": "apps/desktop/src/runtime/system_telemetry.rs",
    "src-tauri/src/runtime/universal_keys.rs": "apps/desktop/src/runtime/keys/universal_keys.rs",
    "src-tauri/src/runtime/violence_district_keys.rs": "apps/desktop/src/runtime/keys/violence_district_keys.rs",
    "src-tauri/src/platform/offsets.rs": "apps/desktop/src/platform/roblox/offsets.rs",
    "src-tauri/src/architecture_contract.rs": "apps/desktop/tests/architecture_contract.rs",
    "src-tauri/src/security_contract.rs": "apps/desktop/tests/security_contract.rs",
    "src-tauri/src/app/v2_window_state_behavior_tests.rs": "apps/desktop/tests/unit/app/windows/state/behavior.rs",
    "src-tauri/src/app/v2_window_state_geometry_tests.rs": "apps/desktop/tests/unit/app/windows/state/geometry.rs",
    "src-tauri/src/app/web_bridge_tests.rs": "apps/desktop/tests/unit/app/bridge/tests.rs",
    "src-tauri/src/platform/__exact_overlay_cache_tests.rs": "apps/desktop/tests/unit/platform/overlay/exact/cache/tests.rs",
    "src-tauri/src/platform/exact_overlay_tests.rs": "apps/desktop/tests/unit/platform/overlay/exact/tests.rs",
    "src-tauri/src/platform/platform_input/__input_worker_tests.rs": "apps/desktop/tests/unit/platform/input/output/worker/tests.rs",
    "src-tauri/src/platform/platform_input/platform_input_tests.rs": "apps/desktop/tests/unit/platform/input/output/tests.rs",
    "src-tauri/src/platform/process/__account_tests.rs": "apps/desktop/tests/unit/platform/process/account/tests.rs",
    "src-tauri/src/platform/process/memory/__pages_tests.rs": "apps/desktop/tests/unit/platform/process/memory/pages/tests.rs",
    "src-tauri/src/platform/process/memory_tests.rs": "apps/desktop/tests/unit/platform/process/memory/tests.rs",
    "src-tauri/src/platform/roblox/__children_tests.rs": "apps/desktop/tests/unit/platform/roblox/children/tests.rs",
    "src-tauri/src/platform/roblox_tests.rs": "apps/desktop/tests/unit/platform/roblox/tests.rs",
    "src-tauri/src/runtime/__presentation_tests.rs": "apps/desktop/tests/unit/runtime/presentation/worker/tests.rs",
    "src-tauri/src/runtime/__trace_tests.rs": "apps/desktop/tests/unit/runtime/trace/tests.rs",
    "src-tauri/src/runtime/metrics_tests.rs": "apps/desktop/tests/unit/runtime/metrics/tests.rs",
}
unregistered_test_candidates = {
    "src-tauri/src/app/v2_home/tests.rs": "apps/desktop/tests/unit/app/home/tests.rs",
    "src-tauri/src/platform/overlay/__error_tests.rs": "apps/desktop/tests/unit/platform/overlay/errors.rs",
    "src-tauri/src/platform/overlay/__icon_tests.rs": "apps/desktop/tests/unit/platform/overlay/icons.rs",
    "src-tauri/src/platform/overlay/__text_tests.rs": "apps/desktop/tests/unit/platform/overlay/text.rs",
    "src-tauri/src/runtime/__presentation_worker_tests.rs": "apps/desktop/tests/unit/runtime/presentation/worker_tests.rs",
    "src-tauri/src/runtime/__requests_tests.rs": "apps/desktop/tests/unit/runtime/requests/tests.rs",
    "src-tauri/src/runtime/session/__input_capture_tests.rs": "apps/desktop/tests/unit/runtime/session/__input_capture_tests.rs",
    "src-tauri/src/runtime/session/__input_menu_tests.rs": "apps/desktop/tests/unit/runtime/session/__input_menu_tests.rs",
    "src-tauri/src/runtime/session/session_tests.rs": "apps/desktop/tests/unit/runtime/session/session_tests.rs",
}
reviewed_splits = {
    "src-tauri/src/games/bladeball/combat/__cursor_clash.rs": "apps/desktop/src/games/bladeball/combat/__cursor_clash.rs",
    "src-tauri/src/games/universal/engine/combat_v2/state_update.rs": "apps/desktop/src/games/universal/engine/combat_v2/state_update.rs",
    "src-tauri/src/games/universal/engine/exact_scene_geometry.rs": "apps/desktop/src/games/universal/engine/exact_scene_geometry.rs",
    "src-tauri/src/games/universal/engine/control/silent.rs": "apps/desktop/src/games/universal/engine/control/silent.rs",
    "src-tauri/src/platform/glass.rs": "apps/desktop/src/platform/glass/mod.rs",
    "src-tauri/src/platform/roblox.rs": "apps/desktop/src/platform/roblox/mod.rs",
    "v2_ui_beta/src/components/__home.tsx": "apps/frontend/src/landing/home/__home.tsx",
    "v2_ui_beta/src/landing/__app.tsx": "apps/frontend/src/landing/shell/__app.tsx",
    "v2_ui_beta/src/landing/__esp_preview.tsx": "apps/frontend/src/landing/previews/__esp_preview.tsx",
    "v2_ui_beta/src/landing/__explorer.tsx": "apps/frontend/src/landing/explorer/__explorer.tsx",
    "v2_ui_beta/src/landing/__features.tsx": "apps/frontend/src/landing/__features.tsx",
    "v2_ui_beta/src/landing/__settings.tsx": "apps/frontend/src/landing/settings/__settings.tsx",
    "v2_ui_beta/src/landing/__settings_pages.tsx": "apps/frontend/src/landing/settings/__settings_pages.tsx",
    "v2_ui_beta/src/landing/__universal_npcs.tsx": "apps/frontend/src/landing/games/universal/__npcs.tsx",
    "v2_ui_beta/src/landing/__universal_utilities.tsx": "apps/frontend/src/landing/games/universal/__utilities.tsx",
    "v2_ui_beta/src/landing/__violence_district_preview.tsx": "apps/frontend/src/landing/previews/__violence_district_preview.tsx",
}
reviewed_archives = {
    "src-tauri/src/services/players.services.rs": "archive/native_legacy/services/players_services.rs",
    "src-tauri/src/services/players.tests.rs": "archive/native_legacy/services/tests/players_tests.rs",
    "src-tauri/src/platform/glass.services.rs": "archive/native_legacy/platform/glass_services.rs",
    "src-tauri/src/platform/__raw_input.rs": "archive/native_legacy/platform/input/raw/mod.rs",
    "src-tauri/src/platform/__raw_input/__aim.rs": "archive/native_legacy/platform/input/raw/aim.rs",
    "src-tauri/src/platform/__raw_input/__observe.rs": "archive/native_legacy/platform/input/raw/observe.rs",
    "src-tauri/src/platform/__world_overlay.rs": "archive/native_legacy/platform/overlay/world/mod.rs",
    "src-tauri/src/platform/__world_overlay.wgsl": "archive/native_legacy/platform/overlay/world/shader.wgsl",
    "src-tauri/src/platform/__world_overlay/__bundles.rs": "archive/native_legacy/platform/overlay/world/bundles.rs",
    "src-tauri/src/platform/__world_overlay/__clip.rs": "archive/native_legacy/platform/overlay/world/clip.rs",
    "src-tauri/src/platform/__world_overlay/__pipeline.rs": "archive/native_legacy/platform/overlay/world/pipeline.rs",
    "src-tauri/src/platform/__world_overlay/__upload.rs": "archive/native_legacy/platform/overlay/world/upload.rs",
    "src-tauri/src/platform/__world_overlay_tests.rs": "archive/native_legacy/platform/overlay/world/tests/tests.rs",
    "src-tauri/src/platform/__depth_reuse_tests.rs": "archive/native_legacy/platform/overlay/depth_reuse_tests.rs",
}
archived_current_only = {
    "archive/native_legacy/platform/overlay/world/tests/clip/__inline_tests.rs",
}
frontend_unreferenced = {
    "apps/frontend/src/components/controls/__button.tsx",
    "apps/frontend/src/components/controls/__range_slider.tsx",
    "apps/frontend/src/landing/shell/__session.tsx",
}
native_owner_moves = {
    "app/app_state.rs": "app/state/app_state.rs",
    "app/commands.rs": "app/commands/mod.rs",
    "app/__notification_game.rs": "app/notifications/game.rs",
    "app/__profile.rs": "app/profile.rs",
    "app/__radar_bridge.rs": "app/radar/bridge.rs",
    "app/__radar_commands.rs": "app/radar/commands.rs",
    "app/__radar_window.rs": "app/radar/window.rs",
    "app/__shortcut_capture.rs": "app/shortcut_capture.rs",
    "app/bootstrap_health.rs": "app/bootstrap/health.rs",
    "app/notification_transaction.rs": "app/notifications/transaction.rs",
    "app/notifications.rs": "app/notifications/mod.rs",
    "app/state.rs": "app/state/mod.rs",
    "app/v2_home.rs": "app/home/mod.rs",
    "app/v2_home/__custom_teams.rs": "app/home/custom_teams.rs",
    "app/v2_home/__overlay_data.rs": "app/home/overlay_data.rs",
    "app/v2_window_native.rs": "app/windows/native.rs",
    "app/v2_window_state.rs": "app/windows/state.rs",
    "app/web_bridge.rs": "app/bridge/mod.rs",
    "app/web_bridge_explorer.rs": "app/bridge/explorer.rs",
    "app/web_bridge_observer.rs": "app/bridge/observer.rs",
    "app/windows.rs": "app/windows/mod.rs",
    "platform/__depth_view.rs": "platform/overlay/depth_view.rs",
    "platform/__exact_overlay_cache.rs": "platform/overlay/exact/cache.rs",
    "platform/__shell.rs": "platform/shell.rs",
    "platform/exact_overlay.rs": "platform/overlay/exact/mod.rs",
    "platform/exact_overlay.wgsl": "platform/overlay/exact/shader.wgsl",
    "platform/exact_overlay/__bundles.rs": "platform/overlay/exact/bundles.rs",
    "platform/exact_overlay/__renderer.rs": "platform/overlay/exact/renderer.rs",
    "platform/exact_overlay/__uploads.rs": "platform/overlay/exact/uploads.rs",
    "platform/exact_overlay_pipeline.rs": "platform/overlay/exact/pipeline.rs",
    "platform/overlay.rs": "platform/overlay/mod.rs",
    "platform/overlay/__composition.rs": "platform/overlay/composition.rs",
    "platform/overlay/__images.rs": "platform/overlay/images.rs",
    "platform/platform_input.rs": "platform/input/output/mod.rs",
    "platform/platform_input/__hold.rs": "platform/input/output/hold.rs",
    "platform/platform_input/__input_worker.rs": "platform/input/output/worker.rs",
    "platform/platform_input/__mouse.rs": "platform/input/output/mouse.rs",
    "platform/platform_input/__mouse_release.rs": "platform/input/output/mouse_release.rs",
    "platform/platform_input/__primary.rs": "platform/input/output/primary.rs",
    "platform/platform_input/__replay.rs": "platform/input/output/replay.rs",
    "platform/platform_input/__state.rs": "platform/input/output/state.rs",
    "platform/platform_input/types.rs": "platform/input/output/types.rs",
    "platform/process/__account.rs": "platform/process/account.rs",
    "platform/process/memory.rs": "platform/process/memory/mod.rs",
    "platform/process/memory/__debug.rs": "platform/process/memory/debug.rs",
    "platform/process/memory/__pages.rs": "platform/process/memory/pages.rs",
    "platform/process_session.rs": "platform/roblox/session.rs",
    "platform/roblox.rs": "platform/roblox/mod.rs",
    "platform/roblox/__attributes.rs": "platform/roblox/attributes.rs",
    "platform/roblox/__children.rs": "platform/roblox/children.rs",
    "platform/roblox/__string.rs": "platform/roblox/string.rs",
    "platform/streamproof/mod.rs": "platform/streamproof.rs",
    "runtime.rs": "runtime/mod.rs",
    "runtime/__metrics_types.rs": "runtime/metrics/types.rs",
    "runtime/__trace_context.rs": "runtime/trace/context.rs",
    "runtime/control.rs": "runtime/control/mod.rs",
    "runtime/metrics.rs": "runtime/metrics/mod.rs",
    "runtime/presentation.rs": "runtime/presentation/mod.rs",
    "runtime/presentation_worker.rs": "runtime/presentation/worker.rs",
    "runtime/requests.rs": "runtime/requests/mod.rs",
    "runtime/requests/__cleanup.rs": "runtime/requests/cleanup.rs",
    "runtime/requests/__observer.rs": "runtime/requests/observer.rs",
    "runtime/run.rs": "runtime/run/mod.rs",
    "runtime/trace.rs": "runtime/trace/mod.rs",
    "settings/application_keybinds.rs": "settings/application/keybinds.rs",
    "settings/application_types.rs": "settings/application/types.rs",
    "settings/application_validation.rs": "settings/application/validation.rs",
    "settings/universal_apply.rs": "settings/universal/apply.rs",
    "settings/universal_apply_legacy.rs": "settings/universal/legacy/apply.rs",
    "settings/universal_apply_runtime.rs": "settings/universal/runtime.rs",
    "settings/universal_legacy_types.rs": "settings/universal/legacy/types.rs",
    "settings/universal_patches.rs": "settings/universal/patches.rs",
    "settings/universal_types.rs": "settings/universal/types.rs",
    "settings/universal_visual_apply.rs": "settings/universal/visuals.rs",
}
inactive_native_owners = {
    "app/app_state.rs",
    "app/__notification_game.rs", "app/notification_transaction.rs",
    "app/commands.services.rs",
    "app/__radar_bridge.rs", "app/__radar_commands.rs", "app/__radar_window.rs",
    "app/v2_home/__custom_teams.rs", "app/v2_home/__overlay_data.rs",
    "app/web_bridge.services.rs", "app/windows.services.rs",
    "games/esp.rs", "games/game_runtime.services.rs",
    "games/bladeball/ability_esp.services.rs", "games/bladeball/auto_parry.services.rs",
    "games/universal/session.services.rs", "games/universal/__esp_preview.rs",
    "games/universal/__hypershot.rs",
    "games/universal/backtrack.services.rs", "games/universal/click_tp.services.rs",
    "games/universal/combat.services.rs", "games/universal/desync.services.rs",
    "games/universal/hitbox.services.rs", "games/universal/runtime.services.rs",
    "games/universal/scene.services.rs", "games/universal/target_hovering.services.rs",
    "games/universal/targeting.services.rs", "games/universal/timer.services.rs",
    "games/universal/visuals.services.rs", "games/universal/world_depth.services.rs",
    "platform/__depth_view.rs", "platform/__shell.rs", "platform/overlay/__images.rs",
    "platform/exact_overlay/__bundles.rs", "platform/exact_overlay/__renderer.rs",
    "platform/exact_overlay/__uploads.rs",
    "platform/__raw_input.rs", "platform/__raw_input/__aim.rs", "platform/__raw_input/__observe.rs",
    "platform/__world_overlay.rs", "platform/__world_overlay.wgsl",
    "platform/__world_overlay/__bundles.rs", "platform/__world_overlay/__clip.rs",
    "platform/__world_overlay/__pipeline.rs", "platform/__world_overlay/__upload.rs",
    "runtime/requests/__cleanup.rs", "runtime/requests/__observer.rs",
    "runtime/__input_pause.rs", "runtime/control/__requests.rs", "runtime/hotkeys.rs", "runtime/transition.rs",
    "runtime/lifecycle.services.rs", "runtime/metrics/__types.rs",
    "runtime/session/__freecam.rs", "runtime/session/__input_capture.rs",
    "runtime/session/__input_menu.rs", "runtime/session/__target_hud.rs",
    "runtime/session/__waypoints.rs", "runtime/session/session_resolver.rs",
    "runtime/session/session_engine.rs",
    "runtime/session/player_cache/player_cache_store.rs",
    "runtime/session/player_cache/player_cache_store/__friends.rs",
    "runtime/session/player_cache/player_cache_store/avatar_parts.rs",
    "runtime/session/player_cache/player_cache_store/motion.rs",
    "runtime/session/player_cache/player_cache_store/roster.rs",
    "runtime/session/player_cache/player_cache_store/workers.rs",
    "games/violence_district/profile.services.rs",
    "games/violence_district/runtime/runtime.services.rs",
    "games/violence_district/world/world.services.rs",
    "games/violence_district/actions/crouch.services.rs",
    "games/violence_district/actions/flashlight.services.rs",
    "games/violence_district/actions/generator.services.rs",
    "games/violence_district/actions/interaction.services.rs",
    "games/violence_district/actions/items.services.rs",
    "games/violence_district/actions/sprint.services.rs",
    "games/violence_district/combat/ability.services.rs",
    "games/violence_district/combat/aim.services.rs",
    "games/violence_district/combat/assists.services.rs",
    "games/violence_district/combat/attack.services.rs",
    "games/violence_district/combat/parry.services.rs",
    "games/violence_district/combat/silent.services.rs",
    "games/violence_district/combat/targeting.services.rs",
    "games/violence_district/observation/chase.services.rs",
    "games/violence_district/observation/external.services.rs",
    "games/violence_district/observation/gate.services.rs",
    "games/violence_district/players/mouse_free.rs",
    "games/violence_district/players/player.services.rs",
    "games/violence_district/visuals/effects.services.rs",
    "games/violence_district/visuals/player_esp.services.rs",
    "games/violence_district/visuals/radar.services.rs",
    "games/violence_district/visuals/runtime.services.rs",
    "settings/application_keybinds.rs", "shared/render.rs",
    "settings/__bladeball_apply.rs", "settings/__custom_npcs.rs",
    "settings/__custom_teams.rs", "settings/__vd_actions.rs",
    "settings/__vd_patches.rs", "settings/__vd_radar.rs",
    "settings/bladeball_combat_types.rs", "settings/bladeball_profile_types.rs",
    "settings/bladeball_types.rs", "settings/core.services.rs",
    "settings/settings_apply.rs", "settings/settings_types.rs",
    "settings/violence_district_apply.rs",
    "services/__external_luavm.rs", "services/__luau_decompiler.rs", "services/world.services.rs",
    "services/fastflags.services.rs", "services/player_mods.services.rs",
    "services/player_mods.static.rs", "services/players.services.rs",
}
native_owner_moves = {
    f"src-tauri/src/{old}": f"apps/desktop/src/{new}" for old, new in native_owner_moves.items()
}
inactive_native_owners = {f"src-tauri/src/{old}" for old in inactive_native_owners}
inactive_native_prefixes = (
    "src-tauri/src/services/external_luavm/",
    "src-tauri/src/services/luau_decompiler/",
    "src-tauri/src/shared/render/",
)


def inactive_native_owner(path: str) -> bool:
    return path in inactive_native_owners or path.startswith(inactive_native_prefixes)


current_roots = [
    root / "apps/frontend/src", root / "apps/frontend/tests", root / "apps/frontend/public", root / "apps/frontend/qa",
    root / "apps/desktop/src", root / "apps/desktop/tests", root / "apps/desktop/assets",
    root / "apps/desktop/capabilities", root / "apps/desktop/icons", root / "apps/desktop/icons_v2",
    root / "apps/desktop/build", root / "apps/desktop/offsets", root / "apps/desktop/a7mc-core",
    root / "tools/code_style/src", root / "tools/code_style/tests",
]
root_files = [
    path for directory in [root / "apps/frontend", root / "apps/desktop", root / "tools/code_style"]
    for path in directory.iterdir() if path.is_file()
]
root_files += [root / "scripts/make_source_disposition.py", root / ".github/workflows/a7mc_code_style.yml"]
root_files += [root / path for path in reviewed_moves.values() if path.startswith("docs/")]
root_files += [root / path for path in reviewed_archives.values()]
root_files += [root / path for path in archived_current_only]
tracked_entries = subprocess.check_output(
    ["git", "ls-tree", "-r", "-z", "HEAD", "--", "v2_ui_beta", "src-tauri"],
    cwd=root,
).rstrip(b"\0").split(b"\0")
tracked_hash = {}
for entry in tracked_entries:
    metadata, path = entry.split(b"\t", 1)
    tracked_hash[path.decode("utf-8")] = metadata.rsplit(b" ", 1)[1].decode("ascii")
tracked = list(tracked_hash)
current = sorted(
    path.relative_to(root).as_posix()
    for directory in current_roots
    for path in directory.rglob("*")
    if path.is_file()
) + sorted(path.relative_to(root).as_posix() for path in root_files if path.is_file())
current_set = set(current)
by_name = defaultdict(list)
for path in current:
    by_name[Path(path).name].append(path)

test_owners = defaultdict(list)
for source in current:
    if not source.endswith(".rs"):
        continue
    content = (root / source).read_text(encoding="utf-8", errors="replace")
    for relative in re.findall(r'#\s*\[\s*path\s*=\s*"[^"\n]*tests/unit/([^"\n]+)"\s*\]', content):
        test_owners[f"apps/desktop/tests/unit/{relative}"].append(source)

reviewed_nested_tests = {
    "apps/desktop/tests/unit/games/bladeball/auto_parry/tests/__camera.rs": "apps/desktop/tests/unit/games/bladeball/auto_parry/tests/mod.rs",
    "apps/desktop/tests/unit/games/bladeball/auto_parry/tests/__near_loss.rs": "apps/desktop/tests/unit/games/bladeball/auto_parry/tests/mod.rs",
    "apps/desktop/tests/unit/games/bladeball/auto_parry/tests/fixtures/__near_loss.json": "apps/desktop/tests/unit/games/bladeball/auto_parry/tests/__near_loss.rs",
    "apps/desktop/tests/unit/games/bladeball/combat/tests/__continuous.rs": "apps/desktop/tests/unit/games/bladeball/combat/tests.rs",
    "apps/desktop/tests/unit/services/players/publication_retention_bench.rs": "apps/desktop/tests/unit/services/players/publication_bench.rs",
}
for child, parent in reviewed_nested_tests.items():
    test_owners[child].append(parent)

new_frontend_owners = {
    "apps/frontend/src/lib/__runtime_performance.ts": "shared runtime telemetry transport; consumed by live metrics and performance diagnostics",
    "apps/frontend/tests/unit/lib/__runtime_performance.test.tsx": "shared telemetry lifecycle and request ownership tests; Vitest test glob",
    "apps/frontend/src/landing/games/bladeball/__assist.tsx": "new Blade Ball Assist page; lazy feature catalog entry",
    "apps/frontend/src/landing/games/universal/__avatar.tsx": "new Universal Avatar page; imported by Universal visuals",
    "apps/frontend/tests/unit/landing/games/bladeball/__assist.test.tsx": "new Blade Ball Assist test; Vitest test glob",
    "apps/frontend/tests/unit/landing/games/universal/__avatar.test.tsx": "new Universal Avatar test; Vitest test glob",
}
new_frontend_owners = {frontend_rehomes.get(path, path): note for path, note in new_frontend_owners.items()}
new_native_owners = {
    "apps/desktop/src/games/bladeball/combat/slashes_fury/lifecycle.rs": "slashes fury state lifecycle methods; extracted from slashes_fury.rs",
    "apps/desktop/src/games/bladeball/combat/slashes_fury/signals.rs": "slashes fury telemetry signal predicates; extracted from slashes_fury.rs",
    "apps/desktop/src/games/bladeball/combat/__cursor_clash/tracking.rs": "cursor clash turn tracking; extracted from __cursor_clash.rs",
    "apps/desktop/src/games/bladeball/combat/__cursor_clash/outbound.rs": "cursor clash outbound and preclick logic; extracted from __cursor_clash.rs",
    "apps/desktop/src/games/bladeball/combat/engine/actions/execution.rs": "per-tick combat actions and state publication; extracted from engine/actions.rs",
    "apps/desktop/src/games/bladeball/auto_parry/reader/__parry_reader/worker.rs": "Parry reader worker loop and lifecycle; extracted from __parry_reader.rs",
    "apps/desktop/src/security/auth_service/flow/login.rs": "auth login handshake; extracted from security/auth_service/flow.rs",
    "apps/desktop/src/games/bladeball/auto_parry/input/press.rs": "Auto Parry normal and curved press dispatch; extracted from input.rs",
    "apps/desktop/src/runtime/window/publication.rs": "runtime state and staff notice publication; extracted from runtime/window.rs",
    "apps/desktop/src/settings/universal/prediction_types.rs": "Universal projectile and prediction settings; extracted from settings/universal/types.rs",
    "apps/desktop/src/services/player_mods/collision.rs": "player collision lease and noclip operations; extracted from services/player_mods/engine.rs",
    "apps/desktop/src/settings/types/assist.rs": "Assist cue and settings types; extracted from settings/types/features.rs",
    "apps/desktop/src/settings/universal/legacy/aimbot.rs": "legacy Universal Aimbot migration and patch validation; extracted from universal/legacy/apply.rs",
    "apps/desktop/src/configs/read.rs": "config format reader and legacy migration; extracted from configs/store.rs",
    "apps/desktop/src/settings/universal/targeting.rs": "Universal targeting patch and legacy migration; extracted from settings/universal/apply.rs",
    "apps/desktop/src/settings/universal/combat_v2_patches.rs": "Universal Combat V2 patch DTOs; extracted from settings/universal/patches.rs",
    "apps/desktop/src/app/commands/auth.rs": "auth command owner; extracted from app/commands/mod.rs",
    "apps/desktop/src/app/bridge/dispatch.rs": "local bridge command dispatch and payload types; extracted from app/bridge/mod.rs",
    "apps/desktop/src/app/commands/config.rs": "config command owner; declared by app/commands/mod.rs",
    "apps/desktop/src/app/commands/preview.rs": "preview command owner; declared by app/commands/mod.rs",
    "apps/desktop/src/app/commands/recording.rs": "recording command owner; declared by app/commands/mod.rs",
    "apps/desktop/src/app/commands/settings.rs": "settings command owner; declared by app/commands/mod.rs",
    "apps/desktop/src/app/commands/window.rs": "window command owner; declared by app/commands/mod.rs",
    "apps/desktop/src/app/home/actions.rs": "home player action command owner; extracted from app/home/mod.rs",
    "apps/desktop/src/app/home/modifiers.rs": "home modifier command owner; declared by app/home/mod.rs",
    "apps/desktop/src/app/notifications/receipt.rs": "notification receipt contract and state publication; extracted from app/notifications/mod.rs",
    "apps/desktop/src/app/notifications/window.rs": "native notification window operations; extracted from app/notifications/mod.rs",
    "apps/desktop/src/app/state/shared.rs": "shared app state owner; extracted from app/state/mod.rs",
    "apps/desktop/src/app/state/persistence.rs": "bounded latest-only settings persistence worker; declared by app/state/mod.rs",
    "apps/desktop/src/runtime/keys/toggle_delta.rs": "runtime key toggle deltas applied to current settings; declared by runtime/keys.rs",
    "apps/desktop/src/runtime/keys/feature_state.rs": "Blade Ball feature toggle and settings revision update; extracted from runtime/keys.rs",
    "apps/desktop/src/app/windows/placement.rs": "window placement operations; extracted from app/windows/mod.rs",
    "apps/desktop/src/app/windows/privacy.rs": "window privacy operations; extracted from app/windows/mod.rs",
    "apps/desktop/src/app/windows/visibility.rs": "dock visibility and refresh cadence worker; extracted from app/windows/mod.rs",
    "apps/desktop/src/games/bladeball/assist.rs": "current-only Blade Ball Assist owner; declared by bladeball/mod.rs",
    "apps/desktop/src/games/bladeball/assist/audio.rs": "bounded Assist audio worker and WAV generation; extracted from assist.rs",
    "apps/desktop/src/games/bladeball/assist/decision.rs": "Assist cue and threat decisions; extracted from assist.rs",
    "apps/desktop/src/games/bladeball/assist/hotbar.rs": "Assist hotbar discovery, cooldown cache, and reader worker; extracted from assist.rs",
    "apps/desktop/src/games/bladeball/assist/presentation.rs": "Assist timing cue drawing; extracted from assist.rs",
    "apps/desktop/src/games/bladeball/assist/types.rs": "Assist cue and state DTOs; extracted from assist.rs",
    "apps/desktop/src/games/bladeball/auto_parry/latency/state.rs": "Auto Parry pending curve, restore, geometry, and command state; extracted from latency.rs",
    "apps/desktop/src/games/bladeball/auto_parry/input/spam.rs": "Auto Parry spam and hold input dispatch; extracted from input.rs",
    "apps/desktop/src/games/bladeball/auto_parry/input/release.rs": "Auto Parry held input ownership and release worker; extracted from input.rs",
    "apps/desktop/src/games/bladeball/auto_parry/reader/cache/fury.rs": "Auto Parry Slashes Fury counter cache and parsing; extracted from reader/cache.rs",
    "apps/desktop/src/games/bladeball/ability_esp/icon_cache/runtime.rs": "Ability ESP art cache worker, download, decode, and disk cache; extracted from icon_cache.rs",
    "apps/desktop/src/games/universal/engine/exact_scene/build.rs": "exact avatar scene construction; extracted from exact_scene.rs",
    "apps/desktop/src/games/violence_district/runtime/update.rs": "Violence District observation and input update; extracted from runtime.rs",
    "apps/desktop/src/games/bladeball/auto_parry/engine/pass/command.rs": "Auto Parry command evidence and pass transitions; extracted from engine/pass.rs",
    "apps/desktop/src/games/bladeball/ranked_tracker/tracker/webhook.rs": "Ranked tracker bounded webhook worker and event delivery; extracted from tracker.rs",
    "apps/desktop/src/games/bladeball/combat/__action_ledger/completion.rs": "Blade Ball action result and status bookkeeping; extracted from combat/__action_ledger.rs",
    "apps/desktop/src/games/bladeball/combat/__action_ledger/reservation.rs": "Blade Ball action reservation and retry rules; extracted from combat/__action_ledger.rs",
    "apps/desktop/src/games/bladeball/combat/rules/clash.rs": "Blade Ball spatial, inbound, terminal, and outbound clash predicates; extracted from combat/rules/spam.rs",
    "apps/desktop/src/games/bladeball/auto_parry/rules/impact.rs": "Blade Ball Auto Parry impact timing rules; extracted from auto_parry/rules.rs",
    "apps/desktop/src/games/bladeball/auto_parry/rules/math.rs": "Blade Ball Auto Parry geometry and motion math rules; extracted from auto_parry/rules.rs",
    "apps/desktop/src/games/bladeball/combat/engine/revalidate.rs": "Blade Ball input dispatch revalidation; extracted from combat/engine/dispatch.rs",
    "apps/desktop/src/games/bladeball/combat/engine/cps.rs": "Blade Ball CPS spam dispatch; extracted from combat/engine/__auto_spam.rs",
    "apps/desktop/src/games/bladeball/auto_parry/reader/cache/signals.rs": "Blade Ball special signal reads and cache; extracted from auto_parry/reader/cache.rs",
    "apps/desktop/src/games/bladeball/auto_parry/__dribble/reducer.rs": "Blade Ball Dribble reducer state, assessment, and local math; extracted from __dribble.rs",
    "apps/desktop/src/games/bladeball/auto_parry/__dribble/reducer/update.rs": "Blade Ball Dribble reducer update; extracted from __dribble.rs",
    "apps/desktop/src/games/bladeball/auto_parry/engine/__origin/predictive.rs": "Blade Ball predictive return synchronization; extracted from engine/__origin.rs",
    "apps/desktop/src/games/bladeball/auto_parry/engine/__origin/physical.rs": "Blade Ball cooldown and motion return synchronization; extracted from engine/__origin.rs",
    "apps/desktop/src/games/bladeball/auto_parry/engine/camera.rs": "current-only curve camera owner; declared by auto_parry/engine.rs",
    "apps/desktop/src/games/bladeball/auto_parry/reader/__parry_reader.rs": "current-only parry reader owner; declared by auto_parry/reader.rs",
    "apps/desktop/src/games/universal/__avatar_visuals.services.rs": "current-only avatar visuals owner; declared by universal/mod.rs",
    "apps/desktop/src/platform/input/output/dispatch.rs": "Windows input dispatch and claim coordination; extracted from platform/input/output/mod.rs",
    "apps/desktop/src/platform/input/output/helpers.rs": "Windows input packet and SendInput helpers; extracted from platform/input/output/mod.rs",
    "apps/desktop/src/platform/input/output/input_sink.rs": "input sink trait implementation; extracted from platform/input/output/mod.rs",
    "apps/desktop/src/platform/input/output/teardown.rs": "Windows input release worker teardown; extracted from platform/input/output/mod.rs",
    "apps/desktop/src/platform/input/output/primary/blocker.rs": "primary input blocker claim methods; extracted from platform/input/output/primary.rs",
    "apps/desktop/src/platform/overlay/render.rs": "overlay frame preparation, submission, and presentation; extracted from platform/overlay/mod.rs",
    "apps/desktop/src/platform/overlay/setup.rs": "overlay backend and surface initialization; extracted from platform/overlay/mod.rs",
    "apps/desktop/src/platform/overlay/exact/draw.rs": "exact overlay depth and occluded avatar passes; extracted from platform/overlay/exact/mod.rs",
    "apps/desktop/src/platform/overlay/exact/mesh_upload.rs": "exact overlay mesh uploads and depth texture ownership; extracted from platform/overlay/exact/mod.rs",
    "apps/desktop/src/platform/process/memory/access.rs": "process handle drop and memory read-write traits; extracted from platform/process/memory/mod.rs",
    "apps/desktop/src/platform/process/memory/target.rs": "target attachment, identity, and window bounds; extracted from platform/process/memory/mod.rs",
    "apps/desktop/src/services/players/service/motion.rs": "player motion commit and change publication; extracted from services/players/service.rs",
    "apps/desktop/src/runtime/keys/player_mods.rs": "Blade Ball player modifier key activity; extracted from runtime/keys.rs",
    "apps/desktop/src/runtime/control/types.rs": "runtime request, feature key, and startup option types; extracted from runtime/control/mod.rs",
    "apps/desktop/src/runtime/control/requests.rs": "runtime control request methods; extracted from runtime/control/mod.rs",
    "apps/desktop/src/runtime/session/engine/observations.rs": "session observations, metrics, and ranked snapshot; extracted from runtime/session/engine.rs",
    "apps/desktop/src/runtime/session/engine/profile.rs": "session profile suspension, restoration, and updates; extracted from runtime/session/engine.rs",
    "apps/desktop/src/runtime/session/home/lookup.rs": "Home player keys, liveness checks, and instance lookup; extracted from runtime/session/home.rs",
    "apps/desktop/src/runtime/session/home/player_actions.rs": "Home teleport, spectate, and track actions; extracted from runtime/session/home.rs",
    "apps/desktop/src/runtime/session/home/snapshot.rs": "Home snapshot projection and fallback player reads; extracted from runtime/session/home.rs",
    "apps/desktop/src/runtime/session/player_cache/cache/roster/avatar.rs": "roster avatar part reads and mesh ownership checks; extracted from cache/roster.rs",
    "apps/desktop/src/runtime/notices.rs": "runtime notification delivery; extracted from runtime/mod.rs",
    "apps/desktop/src/runtime/metrics/collector.rs": "runtime metrics collection and bounded samples; extracted from runtime/metrics/mod.rs",
    "apps/desktop/src/runtime/presentation/update.rs": "presentation update path; extracted from runtime/presentation/mod.rs",
    "apps/desktop/src/runtime/presentation/mailbox.rs": "latest-frame mailbox; extracted from runtime/presentation/worker.rs",
    "apps/desktop/src/runtime/requests/dispatch.rs": "active runtime request dispatch; extracted from runtime/requests/mod.rs",
    "apps/desktop/src/runtime/requests/profile_lifecycle.rs": "active profile cleanup and disconnect; extracted from runtime/requests/mod.rs",
    "apps/desktop/src/runtime/requests/target.rs": "runtime request target checks and input restore; extracted from runtime/requests/mod.rs",
    "apps/desktop/src/runtime/run/refresh.rs": "runtime target refresh and status recovery; extracted from runtime/run/mod.rs",
    "apps/desktop/src/runtime/run/worker.rs": "runtime control worker; extracted from runtime/run/mod.rs",
    "apps/desktop/src/runtime/session/ping.rs": "current-only ping owner; declared by runtime/session/mod.rs",
    "apps/desktop/src/runtime/trace/events.rs": "trace event submission and redaction; extracted from runtime/trace/mod.rs",
    "apps/desktop/src/runtime/trace/writer.rs": "bounded trace file writer and lifecycle; extracted from runtime/trace/mod.rs",
    "apps/desktop/src/security/auth/lease.rs": "auth lease activation, failure, and snapshot transitions; extracted from security/auth.rs",
    "apps/desktop/src/settings/application/patches.rs": "application patch DTOs; extracted from settings/application/types.rs",
    "apps/desktop/src/settings/application/apply.rs": "application patch application; extracted from settings/application/validation.rs",
    "apps/desktop/src/settings/application/preferences.rs": "application preference settings DTOs; extracted from settings/application/types.rs",
}


def owner(path: str) -> str:
    parts = Path(path).parts
    if path.startswith("apps/frontend/"):
        if path.startswith("apps/frontend/tests/unit/"):
            index = 4
        elif path.startswith("apps/frontend/src/"):
            index = 3
        else:
            return "/".join(("frontend",) + parts[2:-1]) if len(parts) > 3 else "frontend/root"
        depth = 3 if parts[index:index + 2] == ("landing", "games") else 2
        return "/".join(("frontend",) + parts[index:index + depth])
    if path.startswith("apps/desktop/"):
        if path.startswith("apps/desktop/tests/unit/"):
            index = 4
        elif path.startswith("apps/desktop/src/"):
            index = 3
        else:
            return "/".join(("desktop",) + parts[2:-1]) if len(parts) > 3 else "desktop/root"
        depth = 3 if parts[index:index + 1] == ("games",) else 2
        return "/".join(("desktop",) + parts[index:index + depth])
    if path.startswith("tools/code_style/"):
        return "tools/code_style"
    if path.startswith("archive/native_legacy/"):
        return "archive/native_legacy"
    if path.startswith("scripts/"):
        return "scripts"
    if path.startswith("docs/"):
        return "/".join(parts[:2])
    if path.startswith(".github/workflows/"):
        return "repo/workflows"
    return "unresolved"


def entry(path: str) -> str:
    name = Path(path).name
    if path.endswith(("/main.tsx", "/main.rs", "/lib.rs", "/build.rs", "/index.html")):
        return "entry"
    if ".test." in name or name.endswith("_tests.rs") or path.startswith("apps/frontend/tests/") or path.startswith("apps/desktop/tests/"):
        return "test"
    if path.startswith("apps/frontend/public/"):
        return "public URL asset"
    if path.startswith(("apps/frontend/src/assets/", "apps/desktop/assets/", "apps/desktop/icons/", "apps/desktop/icons_v2/")):
        return "bundled/native asset"
    if name.endswith((".wgsl", ".luau")):
        return "asset/include review"
    if path.endswith(".rs") and path in current_set:
        source = (root / path).read_text(encoding="utf-8", errors="replace")
        if re.search(r"\binclude(?:_str|_bytes)?!\s*\(|#\s*\[\s*path\s*=", source):
            return "include/path review"
    return ""


def blob_hash(path: str) -> str:
    content = (root / path).read_bytes()
    blob = b"blob " + str(len(content)).encode("ascii") + b"\0" + content
    return hashlib.sha1(blob).hexdigest()


def line_similarity(old: str, new: str) -> float:
    before = subprocess.check_output(["git", "cat-file", "blob", tracked_hash[old]], cwd=root).decode("utf-8", "replace")
    after = (root / new).read_text(encoding="utf-8", errors="replace")
    left = [line.strip() for line in before.splitlines() if line.strip()]
    right = [line.strip() for line in after.splitlines() if line.strip()]
    return SequenceMatcher(None, left, right, autojunk=False).ratio()


def frontend_owner_move(old: str) -> str:
    if not old.startswith("v2_ui_beta/src/"):
        return ""
    relative = old.removeprefix("v2_ui_beta/src/")
    if relative == "__test_setup.ts":
        return "apps/frontend/tests/setup.ts"

    folder, _, name = relative.rpartition("/")
    stem = name.split(".", 1)[0]
    suffix = name[len(stem):]
    component = {
        "__laser_effect": ("components/effects", "__laser"),
        "__live_metrics": ("components/feedback", "__metrics"),
        "__loader_panel": ("components/feedback", "__loader"),
        "__lua_console": ("landing/scripting", "__console"),
        "__lua_editor": ("landing/scripting", "__editor"),
        "__notification_v2_glassed": ("components/feedback", "__glass"),
        "__settings_controls": ("components/controls/settings", "__controls"),
        "__snow_effect": ("components/effects", "__snow"),
    }
    shared = {
        "__dev_performance": ("lib/diagnostics", "__performance"),
        "__explorer": ("landing/explorer", "__api"),
        "__icon_services": ("lib/icons", "__services"),
        "__lua_completion": ("landing/scripting", "__completion"),
        "__lua_layout": ("landing/scripting", "__layout"),
        "__settings_receipts": ("lib/settings", "__receipts"),
        "__settings_state": ("lib/settings", "__store"),
    }
    landing = {
        "__universal_crosshair_preview": ("landing/games/universal/previews", "__crosshair_preview"),
        "__universal_radar_preview": ("landing/games/universal/previews", "__radar_preview"),
        "__vd_radar_page": ("landing/radar", "__page"),
    }
    if folder == "components":
        target = component.get(stem)
    elif folder == "lib":
        target = shared.get(stem)
    elif folder == "landing" and stem in landing:
        target = landing[stem]
    elif folder == "landing" and stem.startswith("__bladeball_"):
        target = ("landing/games/bladeball", "__" + stem.removeprefix("__bladeball_"))
    elif folder == "landing" and stem.startswith("__universal_"):
        target = ("landing/games/universal", "__" + stem.removeprefix("__universal_"))
    elif folder == "landing" and stem.startswith("__vd_"):
        target = ("landing/games/violence_district", "__" + stem.removeprefix("__vd_"))
    elif folder == "landing" and stem == "__violence_district":
        target = ("landing/games/violence_district", "__profile")
    elif folder == "landing" and stem == "__violence_district_application":
        target = ("landing/games/violence_district", "__application")
    elif folder == "landing" and stem == "__explorer_script":
        target = ("landing/explorer", "__script")
    else:
        target = None
    if not target:
        return ""
    destination = "tests/unit" if suffix.startswith(".test.") else "src"
    mapped = f"apps/frontend/{destination}/{target[0]}/{target[1]}{suffix}"
    return frontend_rehomes.get(mapped, mapped)


reserved = set()
for old in tracked:
    root_prefix = next(prefix for prefix in old_roots if old.startswith(prefix))
    direct = old_roots[root_prefix] + old[len(root_prefix):]
    direct = frontend_rehomes.get(direct, direct)
    for target in (direct, reviewed_moves.get(old), reviewed_splits.get(old), reviewed_archives.get(old),
                   unregistered_test_candidates.get(old), native_owner_moves.get(old), frontend_owner_move(old)):
        if target in current_set:
            reserved.add(target)

rows = []
claimed = set()
for old in tracked:
    root_prefix = next(prefix for prefix in old_roots if old.startswith(prefix))
    relative = old[len(root_prefix):]
    direct = old_roots[root_prefix] + relative
    direct = frontend_rehomes.get(direct, direct)
    test_move = ""
    if old.startswith("v2_ui_beta/src/") and ".test." in Path(old).name:
        test_move = "apps/frontend/tests/unit/" + relative
    elif old.startswith("src-tauri/src/") and ("/tests/" in old or Path(old).stem.endswith("tests")):
        test_move = "apps/desktop/tests/unit/" + relative

    reviewed = reviewed_moves.get(old)
    split_target = reviewed_splits.get(old)
    archived = reviewed_archives.get(old)
    test_candidate = unregistered_test_candidates.get(old)
    native_move = native_owner_moves.get(old)
    frontend_move = frontend_owner_move(old)
    if reviewed in current_set:
        new, status, note = reviewed, "move", "reviewed active owner migration"
    elif split_target in current_set:
        new, status, note = split_target, "split_after_move", "route composition retained; source extracted into adjacent owner files"
    elif archived in current_set:
        new, status, note = archived, "archived", "inactive native owner is absent from the active module graph"
    elif test_candidate in current_set:
        new, status, note = test_candidate, "inactive_unregistered_test", "test content mapped; no active test module registration; preserve for owner review"
    elif native_move in current_set:
        new = native_move
        if inactive_native_owner(old):
            status, note = "inactive_unreachable", "source path mapped; no active module path from lib.rs; preserve for archival review"
        else:
            status, note = "move", "reviewed native owner relocation"
    elif frontend_move in current_set and frontend_move not in claimed:
        new, status, note = frontend_move, "move", "reviewed frontend owner path; content may include later edits"
    elif direct in current_set:
        new = direct
        if inactive_native_owner(old):
            status, note = "inactive_unreachable", "source path mapped; no active module path from lib.rs; preserve for archival review"
        else:
            status, note = "move", "root relocation; relative owner unchanged"
    elif test_move in current_set:
        new, status, note = test_move, "move", "test moved outside production src"
    else:
        candidates = [path for path in by_name[Path(old).name] if path not in claimed and path not in reserved]
        if len(candidates) == 1:
            new = candidates[0]
            same_content = blob_hash(new) == tracked_hash[old]
            if same_content:
                status, note = "move", "exact content hash"
            elif old.startswith("v2_ui_beta/src/") and line_similarity(old, new) >= 0.85:
                if new in frontend_unreferenced:
                    status, note = "inactive_unreferenced", "content origin confirmed; no current frontend import; preserve for owner review"
                else:
                    status, note = "move", "reviewed frontend content origin and owner path"
            else:
                status, note = "candidate", "unique filename only; content and ownership review pending"
        else:
            new, status, note = "", "unresolved", f"{len(candidates)} filename candidates; map manually"
    if new:
        claimed.add(new)
    rows.append({
        "old_path": old, "new_path": new, "owner": owner(new) if new else "unresolved",
        "status": status, "consumers": "", "entry_or_include": entry(new or old),
        "tests": "", "notes": note,
    })

inactive_sources = {row["new_path"] for row in rows if row["status"].startswith("inactive_")}
for row in rows:
    if not row["new_path"].startswith("apps/desktop/tests/unit/"):
        continue
    owners = test_owners.get(row["new_path"], [])
    row["consumers"] = "; ".join(owners)
    if owners and all(source in inactive_sources for source in owners):
        row["status"] = "inactive_unregistered_test"
        row["notes"] = "test declared only by inactive source owners; preserve for owner review"

for path in current:
    if path in claimed:
        continue
    split_origin = {
        "apps/desktop/src/games/bladeball/auto_parry/reader/__parry_reader/target.rs": "apps/desktop/src/games/bladeball/auto_parry/reader/__parry_reader.rs",
        "apps/desktop/src/games/bladeball/auto_parry/reader/__parry_reader/signals.rs": "apps/desktop/src/games/bladeball/auto_parry/reader/__parry_reader.rs",
        "apps/desktop/src/games/bladeball/combat/__cursor_clash/engine_adapter.rs": "src-tauri/src/games/bladeball/combat/__cursor_clash.rs",
        "apps/frontend/src/landing/__feature_catalog.ts": "v2_ui_beta/src/landing/__features.tsx",
        "apps/frontend/src/landing/__game_notice.tsx": "v2_ui_beta/src/landing/__features.tsx",
        "apps/frontend/src/landing/explorer/__layout.ts": "v2_ui_beta/src/landing/__explorer.tsx",
        "apps/frontend/src/landing/explorer/__tree_node.tsx": "v2_ui_beta/src/landing/__explorer.tsx",
        "apps/frontend/src/landing/previews/__esp_preview_scene.ts": "v2_ui_beta/src/landing/__esp_preview.tsx",
        "apps/frontend/src/landing/previews/__esp_preview_hud.tsx": "v2_ui_beta/src/landing/__esp_preview.tsx",
        "apps/frontend/src/landing/previews/__vd_preview_models.ts": "v2_ui_beta/src/landing/__violence_district_preview.tsx",
        "apps/frontend/src/landing/previews/__vd_preview_overlay.tsx": "v2_ui_beta/src/landing/__violence_district_preview.tsx",
        "apps/frontend/src/landing/previews/__vd_preview_scene.ts": "v2_ui_beta/src/landing/__violence_district_preview.tsx",
        "apps/frontend/src/landing/games/universal/__luavm_script_list.tsx": "v2_ui_beta/src/landing/__universal_luavm.tsx",
        "apps/frontend/src/landing/games/universal/__luavm_state.ts": "v2_ui_beta/src/landing/__universal_luavm.tsx",
        "apps/frontend/src/landing/games/universal/__luavm_types.ts": "v2_ui_beta/src/landing/__universal_luavm.tsx",
        "apps/frontend/src/landing/games/universal/__luavm_draft.ts": "v2_ui_beta/src/landing/__universal_luavm.tsx",
        "apps/frontend/src/landing/games/universal/__luavm_display.tsx": "v2_ui_beta/src/landing/__universal_luavm.tsx",
        "apps/frontend/src/landing/games/universal/__npc_source_modal.tsx": "v2_ui_beta/src/landing/__universal_npcs.tsx",
        "apps/frontend/src/landing/games/universal/server/__use_server_state.ts": "v2_ui_beta/src/landing/__universal_utilities.tsx",
        "apps/frontend/src/landing/games/universal/__player_list.tsx": "v2_ui_beta/src/landing/__universal_player.tsx",
        "apps/frontend/src/landing/games/universal/__player_controls.tsx": "v2_ui_beta/src/landing/__universal_player.tsx",
        "apps/frontend/src/landing/games/universal/__movement_page.tsx": "v2_ui_beta/src/landing/__universal_player.tsx",
        "apps/frontend/src/landing/games/universal/__character_page.tsx": "v2_ui_beta/src/landing/__universal_player.tsx",
        "apps/frontend/src/landing/games/violence_district/__profile_rows.tsx": "v2_ui_beta/src/landing/__violence_district.tsx",
        "apps/frontend/src/landing/games/violence_district/__profile_preview.tsx": "v2_ui_beta/src/landing/__violence_district.tsx",
        "apps/frontend/src/landing/games/violence_district/__profile_defaults.ts": "v2_ui_beta/src/landing/__violence_district.tsx",
        "apps/frontend/src/landing/games/bladeball/__use_bladeball.ts": "v2_ui_beta/src/lib/__bladeball.ts",
        "apps/frontend/src/landing/shell/__motion.ts": "v2_ui_beta/src/landing/__app.tsx",
        "apps/frontend/src/landing/shell/__pages.tsx": "v2_ui_beta/src/landing/__app.tsx",
        "apps/frontend/src/landing/shell/__shell_state.ts": "v2_ui_beta/src/landing/__app.tsx",
        "apps/frontend/src/landing/shell/__use_hotkeys.ts": "v2_ui_beta/src/landing/__app.tsx",
        "apps/frontend/src/landing/settings/__use_auth_state.ts": "v2_ui_beta/src/landing/__settings_pages.tsx",
        "apps/frontend/src/landing/settings/__use_settings_draft.ts": "v2_ui_beta/src/landing/__settings.tsx",
        "apps/desktop/src/games/universal/engine/exact_scene_geometry/depth_mesh.rs": "src-tauri/src/games/universal/engine/exact_scene_geometry.rs",
        "apps/desktop/src/games/universal/engine/control/silent_target.rs": "src-tauri/src/games/universal/engine/control/silent.rs",
        "apps/desktop/src/games/universal/engine/combat_v2/motion_state.rs": "src-tauri/src/games/universal/engine/combat_v2/state_update.rs",
        "apps/desktop/src/app/notifications/test_server.rs": "src-tauri/src/app/notifications.rs",
        "apps/desktop/src/platform/glass/resources.rs": "src-tauri/src/platform/glass.rs",
        "apps/desktop/src/platform/glass/region.rs": "src-tauri/src/platform/glass.rs",
        "apps/desktop/src/platform/glass/capture.rs": "src-tauri/src/platform/glass.rs",
        "apps/desktop/src/platform/glass/appearance.rs": "src-tauri/src/platform/glass.rs",
        "apps/desktop/src/platform/glass/live.rs": "src-tauri/src/platform/glass.rs",
    }.get(frontend_rehomes_inverse.get(path, path))
    if path.startswith("apps/frontend/src/landing/home/"):
        split_origin = split_origin or "v2_ui_beta/src/components/__home.tsx"
    if path in {
        "apps/frontend/src/components/controls/settings/__actions.tsx",
        "apps/frontend/src/components/controls/settings/__feedback.tsx",
        "apps/frontend/src/components/controls/settings/__inputs.tsx",
        "apps/frontend/src/components/controls/settings/__menus.tsx",
        "apps/frontend/src/components/controls/settings/__shared.ts",
    }:
        split_origin = "v2_ui_beta/src/components/__settings_controls.tsx"
    if path == "apps/frontend/src/lib/players/__roster.ts":
        split_origin = "v2_ui_beta/src/components/__home.tsx"
    if path in {
        "apps/frontend/src/landing/settings/__fflags_modals.tsx",
        "apps/frontend/src/landing/settings/__fflags_values.ts",
        "apps/frontend/src/landing/settings/__settings_about.tsx",
        "apps/frontend/src/landing/settings/__settings_common.tsx",
        "apps/frontend/src/landing/settings/__settings_configuration.tsx",
        "apps/frontend/src/landing/settings/__settings_fflags.tsx",
        "apps/frontend/src/landing/settings/__settings_notifications.tsx",
        "apps/frontend/src/landing/settings/__settings_performance.tsx",
        "apps/frontend/src/landing/settings/__settings_preferences.tsx",
        "apps/frontend/src/landing/settings/__settings_profile.tsx",
        "apps/frontend/src/landing/settings/__settings_types.ts",
        "apps/frontend/src/landing/settings/__use_fflags_values.ts",
    }:
        split_origin = "v2_ui_beta/src/landing/__settings_pages.tsx"
    new_tool = path.startswith("tools/code_style/") or path in {
        "scripts/make_source_disposition.py", ".github/workflows/a7mc_code_style.yml", "apps/desktop/rustfmt.toml",
    }
    test_owner = test_owners.get(path, []) if path.startswith("apps/desktop/tests/unit/") else []
    inactive_test = bool(test_owner) and all(source in inactive_sources for source in test_owner)
    rows.append({
        "old_path": "", "new_path": path, "owner": owner(path),
        "status": "archived" if path in archived_current_only else
            "split_after_move" if split_origin else "inactive_unregistered_test" if inactive_test else
            "keep" if new_tool or test_owner or path in new_frontend_owners or path in new_native_owners else "unresolved",
        "consumers": "; ".join(test_owner), "entry_or_include": entry(path), "tests": "",
        "notes": "inactive native test archived with its owner" if path in archived_current_only else
            f"extracted from {split_origin}" if split_origin else
            "new cleanup tooling" if new_tool else
            "path declared only by inactive source owner; preserve for review" if inactive_test else
            "path declared by source owner; active reachability requires review" if test_owner else
            new_frontend_owners[path] if path in new_frontend_owners else
            new_native_owners[path] if path in new_native_owners else
            "current-only file; verify new source or prior untracked owner",
    })

mapped = [row["new_path"] for row in rows if row["old_path"] and row["new_path"]]
if len(mapped) != len(set(mapped)):
    raise ValueError("source disposition assigned multiple old paths to one destination")

with manifest.open("w", encoding="utf-8", newline="") as handle:
    writer = csv.DictWriter(handle, fieldnames=["old_path", "new_path", "owner", "status", "consumers", "entry_or_include", "tests", "notes"])
    writer.writeheader()
    writer.writerows(rows)

print(f"tracked inputs: {len(tracked)}; current paths: {len(current)}; rows: {len(rows)}")
print(f"unresolved tracked: {sum(row['status'] == 'unresolved' and row['old_path'] != '' for row in rows)}")
print(f"current-only: {sum(row['old_path'] == '' for row in rows)}")
