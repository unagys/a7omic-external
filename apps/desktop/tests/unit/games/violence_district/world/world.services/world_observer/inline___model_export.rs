use super::*;
use std::fmt::Write;

#[test]
#[ignore = "reads the verified live VD target and exports its current model geometry"]
fn export_live_vd_models() {

    let process = TargetProcess::attach(crate::auth_services::AuthService::new(crate::auth::AuthControl::default()))
        .expect("attach verified target");
    let fake: usize = process.read(process.module_base + offsets::fake_data_model::__pointer).unwrap();
    let model: usize = process.read(fake + offsets::fake_data_model::__real_data_model).unwrap();
    let data = Instance::new(&process, model);
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {

        let active = data.find_class("Players").ok().flatten().and_then(|players| players.children().ok()).is_some_and(
            |players| {
                players.iter().any(|player| {

                    let team: usize = process.read(player.address + offsets::player::__team).unwrap_or(0);
                    Instance::new(&process, team).name().ok().as_deref() == Some("Killer")
                        && player.model().ok().flatten().is_some()

                })
            },
        );
        if active {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "no current killer model within capture window"
        );
        std::thread::sleep(Duration::from_millis(500));

    }
    let captured_at_ms = crate::shared::time::unix_ms();
    let workspace = data.find_class("Workspace").unwrap().unwrap();
    let scan = scan_world(&process, workspace.address).expect("scan VD map");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("work/vd_model_capture");
    std::fs::create_dir_all(&root).unwrap();
    let mut receipt = Vec::new();
    let mut entities = Vec::new();
    let mut ids = Vec::new();
    for (id, kind) in [
        ("generator", WorldEntityKind::Generator),
        ("pallet", WorldEntityKind::Pallet),
        ("hook", WorldEntityKind::Hook),
        ("exit_gate", WorldEntityKind::ExitGate),
        ("window", WorldEntityKind::Window),
    ] {
        if let Some(entity) = scan.entities.iter().find(|entity| entity.kind == kind && !entity.geometry.is_empty()) {

            entities.push(entity.clone());
            ids.push(id.to_string());

        }
    }
    if let Some(players) = data.find_class("Players").unwrap() {
        for player in players.children().unwrap() {

            let Some(character) = player.model().unwrap_or(None) else {
                continue;
            };
            let team: usize = process.read(player.address + offsets::player::__team).unwrap_or(0);
            let team_name = Instance::new(&process, team).name().unwrap_or_default();
            let attributes = character.typed_attributes().ok().flatten();
            eprintln!(
                "actor {:?} team={team_name:?} attributes={attributes:?}",
                player.name()
            );
            let id = if team_name == "Killer" {
                "killer"
            } else if team_name == "Survivors" {
                "survivor"
            } else {
                continue;
            };
            if ids.iter().any(|candidate| candidate == id) {
                continue;
            }
            let (geometry, occlusion_parts) = match actor_geometry(&process, character) {

                Ok(geometry) => geometry,
                Err(error) => {

                    eprintln!("{id} geometry: {error}");
                    continue;

                }

            };
            if geometry.is_empty() {
                continue;
            }
            ids.push(id.to_string());
            entities.push(WorldEntityObservation {
                address: character.address,
                kind: WorldEntityKind::Hook,
                name: id.to_string(),
                position: entity_position(character).unwrap_or_default(),
                geometry,
                occlusion_parts,
                generator_activity: Default::default(),
                generator_progress: None,
                pallet_state: None,
            });

        }
    }
    let mut meshes = Meshes::spawn(process.try_clone_reader().unwrap()).unwrap();
    if let Err(error) = meshes.wait_for_meshes(&mut entities, Duration::from_secs(45)) {
        eprintln!("mesh capture: {error}");
    }
    let mut failures = WorldObservation::default();
    meshes.record_issues(&mut failures);
    eprintln!("mesh issues: {:?}", failures.issues);
    for (id, entity) in ids.iter().zip(&entities) {

        let unresolved = entity.geometry.iter().filter(|part| part.mesh.is_none()).count();
        for part in entity.geometry.iter().filter(|part| part.mesh.is_none()) {

            let instance = Instance::new(&process, part.address);
            eprintln!(
                "{id} missing {:?} {:?} mesh={:?}",
                instance.name(),
                instance.class(),
                part.mesh_id
            );

        }
        let mut text = String::new();
        let mut vertices = 0usize;
        let mut triangles = 0usize;
        for (index, part) in entity.geometry.iter().enumerate() {

            let Some(mesh) = part.mesh.as_ref() else {
                continue;
            };
            let Some(model) = super::super::world_overlay::mesh_model(part, mesh.center, mesh.extent) else {
                continue;
            };
            let name = Instance::new(&process, part.address).name().unwrap_or_else(|_| format!("part_{index}"));
            writeln!(text, "o {}", name.replace(['\n', '\r'], "_")).unwrap();
            let m = model.data;
            for vertex in mesh.render_vertices.iter() {

                let [x, y, z] = vertex.position;
                let point = [
                    m[0] * x + m[1] * y + m[2] * z + m[3],
                    m[4] * x + m[5] * y + m[6] * z + m[7],
                    m[8] * x + m[9] * y + m[10] * z + m[11],
                ];
                assert!(point.iter().all(|value| value.is_finite()));
                writeln!(text, "v {:.6} {:.6} {:.6}", point[0], point[1], point[2]).unwrap();
                let [nx, ny, nz] = vertex.normal;
                let sx = m[0] * m[0] + m[4] * m[4] + m[8] * m[8];
                let sy = m[1] * m[1] + m[5] * m[5] + m[9] * m[9];
                let sz = m[2] * m[2] + m[6] * m[6] + m[10] * m[10];
                let normal = [
                    m[0] * nx / sx + m[1] * ny / sy + m[2] * nz / sz,
                    m[4] * nx / sx + m[5] * ny / sy + m[6] * nz / sz,
                    m[8] * nx / sx + m[9] * ny / sy + m[10] * nz / sz,
                ];
                let length = normal.iter().map(|value| value * value).sum::<f32>().sqrt();
                assert!(length.is_finite() && length > 0.00001);
                writeln!(
                    text,
                    "vn {:.6} {:.6} {:.6}",
                    normal[0] / length,
                    normal[1] / length,
                    normal[2] / length
                )
                    .unwrap();

            }
            for face in mesh.render_indices.chunks_exact(3) {

                assert!(
                    face.iter()
                        .all(|index| (*index as usize) < mesh.render_vertices.len())
                );
                let a = vertices + face[0] as usize + 1;
                let b = vertices + face[1] as usize + 1;
                let c = vertices + face[2] as usize + 1;
                writeln!(text, "f {a}//{a} {b}//{b} {c}//{c}").unwrap();
                triangles += 1;

            }
            vertices += mesh.render_vertices.len();

        }
        receipt.push(serde_json::json!({"id": id, "source_name": entity.name, "parts": entity.geometry.len(), "unresolved_parts": unresolved, "vertices": vertices, "triangles": triangles}));
        if unresolved == 0 && triangles > 0 {

            std::fs::write(root.join(format!("{id}.obj")), text).unwrap();
            let record = serde_json::json!({"captured_at_ms": captured_at_ms, "model": receipt.last().unwrap(), "surface": "untextured native and cached mesh geometry"});
            std::fs::write(root.join(format!("{id}.manifest.json")), serde_json::to_vec_pretty(&record).unwrap())
                .unwrap();

        }

    }
    let manifest = serde_json::json!({"captured_at_ms": captured_at_ms, "source": "verified live Violence District target", "surface": "untextured native and cached mesh geometry", "models": receipt, "scan_issues": scan.issues});
    std::fs::write(root.join("manifest.json"), serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    eprintln!("{manifest}");
    assert!(
        ["killer", "survivor"]
            .iter()
            .all(|id| receipt.iter().any(|record| record["id"] == *id
                && record["unresolved_parts"] == 0
                && record["triangles"].as_u64().is_some_and(|count| count > 0))),
        "current role models are incomplete"
    );

}

fn actor_geometry(
    process: &TargetProcess,
    character: Instance<'_>,
) -> Result<(Vec<WorldPartGeometry>, Vec<usize>), String> {

    let mut geometry = Vec::new();
    for (part, _) in character.descendants_complete(8_192, 16).map_err(|error| error.to_string())? {

        let class = part.class().map_err(|error| error.to_string())?;
        if !is_base_part_class(&class) {
            continue;
        }
        let transparency: f32 =
            process.read(part.address + offsets::base_part::__transparency).map_err(|error| error.to_string())?;
        if !transparency.is_finite() || !(0.0..=1.0).contains(&transparency) {
            return Err("invalid actor transparency".into());
        }
        if transparency >= 0.999 || part.name().ok().as_deref() == Some("HumanoidRootPart") {
            continue;
        }
        let mut shape = read_part_geometry(process, part, &class).ok_or("actor geometry changed during capture")?;
        if shape.mesh.is_none() && shape.mesh_id.is_none() {
            if let Some(mesh) = part.find_class("SpecialMesh").ok().flatten() {

                let mut uri = crate::sdk::read_string(process, mesh.address + offsets::special_mesh::__mesh_id)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if uri.is_empty()
                    && part.name().ok().as_deref() == Some("Head")
                    && std::path::Path::new(&process.executable_path)
                        .parent()
                        .and_then(|path| path.file_name())
                        .and_then(|name| name.to_str())
                        == Some("version-e7d81637d42c4b23")
                    && process.read::<u32>(mesh.address + 0x148).ok() == Some(0)
                {
                    // this capture verified head=0 against five file meshes=5 at 0x148.
                    uri = "rbxasset://avatar/heads/head.mesh".into();
                }
                eprintln!("builtin candidate {:?}: {uri:?}", part.name());
                if let Some(relative) = uri.strip_prefix("rbxasset://") {

                    let relative = std::path::Path::new(relative);
                    if relative.components().all(|part| matches!(part, std::path::Component::Normal(_))) {

                        let path = std::path::Path::new(&process.executable_path)
                            .parent()
                            .unwrap()
                            .join("content")
                            .join(relative);
                        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
                        let asset = crate::games::universal::engine::scene::assets::mesh::parse_mesh(&bytes)?;
                        shape.mesh = Some(Arc::new(build_mesh_geometry(asset)?));
                        shape.authored_scale = process.read(mesh.address + offsets::special_mesh::__scale).ok();

                    }

                }

            }
        }
        geometry.push(shape);
        if geometry.len() > 512 {
            return Err("actor has more than 512 visible parts".into());
        }

    }
    Ok((geometry, Vec::new()))

}
