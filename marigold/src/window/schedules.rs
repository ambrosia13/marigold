use bevy_ecs::schedule::{IntoScheduleConfigs, Schedule, ScheduleLabel, SingleThreadedExecutor};

use crate::{
    app::{camera, input, scene, time},
    render::{self, geometry},
    window::messages,
};

pub type SystemResult = bevy_ecs::error::Result<()>;

// allows us to create schedules very easily
macro_rules! create_schedules {
    ($($(#[$attr:meta])* $name:ident),* $(,)?) => {
        $(
            $(#[$attr])*
            #[derive(ScheduleLabel, Eq, PartialEq, Copy, Clone, Hash, Debug)]
            struct $name;
        )*
    };
}

create_schedules! {
    MessageInitSchedule,
    MessageUpdateSchedule,
    InitPreGpuSchedule,
    InitPostGpuSchedule,
    UpdatePreFrameSchedule,
    UpdateRenderSchedule,
    UpdatePostFrameSchedule,
    ResizeSchedule,

    /// systems that run indiscriminately on any winit window event. this is used for egui, which has its own
    /// winit integration that handles events for us
    WindowEventSchedule,
}

pub struct Schedules {
    pub message_init: Schedule,
    pub message_update: Schedule,

    // startup schedules
    /// app setup functionality/logic that does not need the GPU; it can run before GPU initialization
    pub init_pre_gpu: Schedule,
    /// app setup functionality/logic that depends on the GPU and thus runs after it is initialized
    pub init_post_gpu: Schedule,

    // per-frame schedules
    /// per-frame logic that should run before rendering happens
    pub update_pre_frame: Schedule,
    /// per-frame rendering logic
    pub update_render: Schedule,
    /// per-frame logic that should run after rendering happens, such as cleanup
    pub update_post_frame: Schedule,

    // event-driven schedules
    /// logic run every time the window is resized
    pub resize: Schedule,
    /// logic run indiscriminately on every winit window event
    pub window_event: Schedule,
}

impl Default for Schedules {
    fn default() -> Self {
        let mut message_init = Schedule::new(MessageInitSchedule);
        let mut message_update = Schedule::new(MessageUpdateSchedule);

        // startup schedules
        let mut init_pre_gpu = Schedule::new(InitPreGpuSchedule);
        let mut init_post_gpu = Schedule::new(InitPostGpuSchedule);

        // per-frame schedules
        let mut update_pre_frame = Schedule::new(UpdatePreFrameSchedule);
        let mut update_render = Schedule::new(UpdateRenderSchedule);
        let mut update_post_frame = Schedule::new(UpdatePostFrameSchedule);

        // event-driven schedules
        let mut resize = Schedule::new(ResizeSchedule);
        let mut window_event = Schedule::new(WindowEventSchedule);

        if crate::util::get_env_flag("ECS_SINGLE_THREADED") {
            log::info!("using single threaded ECS system execution due to environment variable");

            message_init.set_executor(SingleThreadedExecutor::default());
            message_update.set_executor(SingleThreadedExecutor::default());

            init_post_gpu.set_executor(SingleThreadedExecutor::default());
            init_pre_gpu.set_executor(SingleThreadedExecutor::default());

            update_pre_frame.set_executor(SingleThreadedExecutor::default());
            update_render.set_executor(SingleThreadedExecutor::default());
            update_post_frame.set_executor(SingleThreadedExecutor::default());

            resize.set_executor(SingleThreadedExecutor::default());
            window_event.set_executor(SingleThreadedExecutor::default());
        }

        let mut schedules = Self {
            message_init,
            message_update,

            init_post_gpu,
            init_pre_gpu,

            update_pre_frame,
            update_render,
            update_post_frame,

            resize,
            window_event,
        };

        // app setup
        schedules.init_pre_gpu.add_systems(
            (
                time::Time::init, // time init runs before everything else
                (
                    time::FpsCounter::init,
                    input::Input::init,
                    camera::Camera::init,
                    scene::enumerate_models,
                ),
            )
                .chain(),
        );

        // render setup
        schedules
            .init_post_gpu
            .add_systems(geometry::GeometryPass::init);

        // per-frame update
        schedules.update_pre_frame.add_systems((
            input::handle_keyboard_input_event,
            input::handle_mouse_input_event,
        ));

        schedules.update_render.add_systems(
            (
                (
                    camera::Camera::update,
                    (
                        scene::load_active_model,
                        scene::switch_active_model,
                        scene::upload_active_model,
                        scene::unload_inactive_models,
                    )
                        .chain(),
                ),
                render::draw,
            )
                .chain(),
        );

        schedules
            .update_post_frame
            .add_systems(input::Input::update);

        // on-demand updates
        schedules
            .resize
            .add_systems((camera::Camera::on_resize, geometry::GeometryPass::on_resize));

        // messages are self contained, so we can contain their scheduling within the messages module for tidiness
        messages::schedule_systems(&mut schedules);

        schedules
    }
}
