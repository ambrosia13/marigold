use std::{num::NonZeroU64, sync::Arc};

use bevy_ecs::{
    resource::Resource,
    system::{Commands, NonSendMut, Res},
};
use egui::Context;
use egui_winit::EventResponse;
use vulkano::{buffer::Buffer, pipeline::GraphicsPipeline};
use winit::{event::WindowEvent, window::Window};

use crate::vk::{GpuHandle, SurfaceState};

/// non-send resource
pub struct Egui {
    state: egui_winit::State,
    painter: Painter,

    frame_started: bool,
}

impl Egui {
    pub fn init(mut commands: Commands, surface_state: Res<SurfaceState>) {
        let ctx = Context::default();

        let egui_state = egui_winit::State::new(
            ctx,
            egui::viewport::ViewportId::ROOT,
            &surface_state.window,
            Some(surface_state.window.scale_factor() as f32),
            None,
            Some(2 * 1024),
        );
    }

    pub fn ctx(&self) -> &Context {
        self.state.egui_ctx()
    }

    pub fn on_window_event(
        &mut self,
        surface_state: &SurfaceState,
        event: WindowEvent,
    ) -> EventResponse {
        self.state.on_window_event(&surface_state.window, &event)
    }

    pub fn paint() {}
}

struct Painter {
    gpu: GpuHandle,

    pipeline: Arc<GraphicsPipeline>,

    index_buffer: Arc<Buffer>,
    vertex_buffer: Arc<Buffer>,
    index_buffer_address: NonZeroU64,
    vertex_buffer_address: NonZeroU64,
}
