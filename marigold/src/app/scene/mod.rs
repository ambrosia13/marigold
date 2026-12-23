use std::fmt::Write;
use std::{num::NonZeroU64, path::PathBuf, sync::Arc};

use crate::app::input::Input;
use crate::{
    util,
    vk::{FrameRecord, SurfaceState},
    window::schedules::SystemResult,
};
use bevy_ecs::query::Has;
use bevy_ecs::system::Res;
use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{Added, With, Without},
    system::{Commands, NonSendMut, Query, ResMut, Single},
};
use bvh::BoundingVolume;
use gltf_loading::GltfScenes;
use mesh_interface::{Scene, UnserializedMesh};
use vulkano::buffer::{Buffer, BufferCreateInfo, BufferUsage};
use winit::keyboard::KeyCode;

/// attached to the model entity that is active
#[derive(Component)]
#[component(storage = "SparseSet")]
pub struct ActiveModel;

#[derive(Component)]
pub struct ModelInfo {
    pub name: String,
    pub path: PathBuf,
    pub active_scene: usize,
}

/// the cpu-side loaded model
#[derive(Component)]
pub struct ModelData {
    pub meshes: Vec<UnserializedMesh>,
    pub scenes: Vec<Scene>,
}

/// the gpu-side loaded model
#[derive(Component)]
pub struct UploadedModel {
    /// (vertex_buffer, index_buffer)
    pub mesh_buffers: Vec<(Arc<Buffer>, Arc<Buffer>)>,
    /// (vertex_buffer, index_buffer)
    pub mesh_addresses: Vec<(NonZeroU64, NonZeroU64)>,

    pub instance_buffers: Vec<Arc<Buffer>>,
    pub instance_addresses: Vec<NonZeroU64>,
}

/// system to enumerate all scenes
pub fn enumerate_models(mut commands: Commands) -> SystemResult {
    let model_dir_root_path = util::get_asset_path("models");

    log::info!(
        "Model directory resolves to {}",
        model_dir_root_path.to_string_lossy()
    );

    if !std::fs::exists(&model_dir_root_path).unwrap_or(false) {
        log::warn!("assets/models directory does not exist, here be dragons");
    }

    // keep track of the first model so we can mark it as the default active
    let mut first_model = true;

    for entry in std::fs::read_dir(&model_dir_root_path)? {
        let entry = entry?;
        assert!(entry.file_type()?.is_dir());

        let model_dir_name = entry.file_name();
        let model_name = model_dir_name.to_string_lossy();

        log::info!("Found model file '{}'", model_name);

        let mut mesh_entity = commands.spawn(ModelInfo {
            name: model_name.into_owned(),
            path: entry.path(),
            active_scene: 0,
        });

        if first_model {
            mesh_entity.insert(ActiveModel);
            first_model = false;
        }
    }

    Ok(())
}

/// system that loads active model data to the cpu
#[allow(clippy::type_complexity)]
pub fn load_active_model(
    mut commands: Commands,
    query: Single<(Entity, &ModelInfo), (With<ActiveModel>, Without<ModelData>)>,
) {
    let (entity, info) = *query;

    log::info!("Loading model {}'s data to the CPU", info.name);

    let gltf = GltfScenes::load(&info.path);
    let (meshes, scenes) = gltf.into_meshes_and_scenes();

    commands.entity(entity).insert(ModelData { meshes, scenes });
}

/// system that uploads active model data to the gpu
pub fn upload_active_model(
    mut surface_state: ResMut<SurfaceState>,
    mut frame: NonSendMut<FrameRecord>,
    mut commands: Commands,
    query: Single<(Entity, &ModelInfo, &ModelData), Added<ActiveModel>>,
) -> SystemResult {
    // workaround because rust-analyzer isn't giving intellisense for Res<T>
    // let surface_state: &mut SurfaceState = &mut surface_state;

    let (entity, info, data) = *query;

    log::info!("Uploading model {}'s data to the GPU", info.name);

    let mut mesh_buffers = Vec::with_capacity(data.meshes.len());
    let mut mesh_addresses = Vec::with_capacity(data.meshes.len());

    let mut instance_buffers = Vec::with_capacity(data.scenes.len());
    let mut instance_addresses = Vec::with_capacity(data.scenes.len());

    for (index, mesh) in data.meshes.iter().enumerate() {
        let vertex_buffer_ci = BufferCreateInfo {
            usage: BufferUsage::SHADER_DEVICE_ADDRESS
                | BufferUsage::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY
                | BufferUsage::TRANSFER_DST,
            ..Default::default()
        };

        let index_buffer_ci = BufferCreateInfo {
            usage: BufferUsage::SHADER_DEVICE_ADDRESS
                | BufferUsage::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY
                | BufferUsage::TRANSFER_DST,
            ..Default::default()
        };

        let vertex_buffer = frame.upload_buffer(
            &mut surface_state,
            &mesh.vertices,
            &vertex_buffer_ci,
            Some(&format!(
                "model {}; mesh #{} vertex buffer",
                info.name, index
            )),
        )?;

        let index_buffer = frame.upload_buffer(
            &mut surface_state,
            &mesh.triangles,
            &index_buffer_ci,
            Some(&format!(
                "model {}; mesh #{} index buffer",
                info.name, index
            )),
        )?;

        mesh_addresses.push((
            vertex_buffer.device_address(),
            index_buffer.device_address(),
        ));

        mesh_buffers.push((vertex_buffer, index_buffer));
    }

    for (index, instance) in data.scenes[info.active_scene].instances.iter().enumerate() {
        let instance_buffer_ci = BufferCreateInfo {
            usage: BufferUsage::SHADER_DEVICE_ADDRESS
                | BufferUsage::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY
                | BufferUsage::TRANSFER_DST,
            ..Default::default()
        };

        let instance_buffer = frame.upload_buffer(
            &mut surface_state,
            &[instance.transform],
            &instance_buffer_ci,
            Some(&format!("model {}; instance #{}", info.name, index)),
        )?;

        instance_addresses.push(instance_buffer.device_address());
        instance_buffers.push(instance_buffer);
    }

    commands.entity(entity).insert(UploadedModel {
        mesh_buffers,
        mesh_addresses,
        instance_buffers,
        instance_addresses,
    });

    Ok(())
}

/// system that unloads gpu model data on inactive models
pub fn unload_inactive_models(
    mut surface_state: ResMut<SurfaceState>,
    mut commands: Commands,
    query: Query<(Entity, &ModelInfo, &UploadedModel), Without<ActiveModel>>,
) -> SystemResult {
    for (entity, info, model) in query {
        log::info!(
            "Unloading model {}'s data from the GPU because it's no longer active",
            info.name
        );

        for instance_buffer in &model.instance_buffers {
            // these assertions are to ensure that after this system executes, the only remaining
            // reference is the reference in our deletion queue (accessed via keep_alive()) and after
            // the deletion queue cycles, the object's GPU memory is properly reclaimed and we don't
            // leave stale data on the GPU
            assert_eq!(Arc::strong_count(instance_buffer), 1);

            surface_state.keep_alive(instance_buffer.clone());
        }

        for (vertex_buffer, index_buffer) in &model.mesh_buffers {
            // these assertions are to ensure that after this system executes, the only remaining
            // reference is the reference in our deletion queue (accessed via keep_alive()) and after
            // the deletion queue cycles, the object's GPU memory is properly reclaimed and we don't
            // leave stale data on the GPU
            assert_eq!(Arc::strong_count(vertex_buffer), 1);
            assert_eq!(Arc::strong_count(index_buffer), 1);

            surface_state.keep_alive(vertex_buffer.clone());
            surface_state.keep_alive(index_buffer.clone());
        }

        // should remove all remaining references to vulkan objects except for the deletion queue
        commands.entity(entity).remove::<UploadedModel>();
    }

    Ok(())
}

pub fn switch_active_model(
    mut commands: Commands,
    query: Query<(Entity, &ModelInfo, Has<ActiveModel>)>,
    input: Res<Input>,
) {
    // only run this logic if a switch was requested in the first place
    if !(input.keys.just_pressed(KeyCode::BracketLeft)
        || input.keys.just_pressed(KeyCode::BracketRight))
    {
        return;
    }

    log::info!("Switching active model due to user input");

    let mut all_models = query.iter().collect::<Vec<_>>();
    all_models.sort_by_key(|(_, info, _)| &info.name); // for a stable order

    let print_model_state = |prefix: &str, all_models: &Vec<(Entity, &ModelInfo, bool)>| {
        let mut msg = prefix.to_owned();
        for (_, info, active) in all_models.iter() {
            if *active {
                write!(&mut msg, "['{}'] ", info.name).unwrap();
            } else {
                write!(&mut msg, "'{}' ", info.name).unwrap();
            }
        }
        log::info!("{}", msg);
    };

    print_model_state("Before: ", &all_models);

    let old_active_index = all_models
        .iter()
        .position(|(_, _, active)| *active)
        .expect("at least one model should be active");

    let new_active_index = if input.keys.just_pressed(KeyCode::BracketLeft) {
        if old_active_index == 0 {
            all_models.len() - 1 // circle around to end
        } else {
            old_active_index - 1
        }
    } else if input.keys.just_pressed(KeyCode::BracketRight) {
        if old_active_index == all_models.len() - 1 {
            0 // circle around to beginning
        } else {
            old_active_index + 1
        }
    } else {
        // we checked for this earlier
        unreachable!()
    };

    // perform the switch
    // mark it in the local array just so we can print the after state
    all_models[old_active_index].2 = false;
    all_models[new_active_index].2 = true;

    print_model_state("After: ", &all_models);

    commands
        .entity(all_models[old_active_index].0)
        .remove::<ActiveModel>();
    commands
        .entity(all_models[new_active_index].0)
        .insert(ActiveModel);

    log::info!("finished switch");
}
