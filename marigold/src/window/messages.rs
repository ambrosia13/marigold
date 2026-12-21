use bevy_ecs::{
    message::{Message, Messages},
    system::ResMut,
    world::World,
};
use derived_deref::{Deref, DerefMut};

use crate::window::schedules::Schedules;

pub fn schedule_systems(schedules: &mut Schedules) {
    schedules.message_init.add_systems((
        init_message_type::<MouseMotionMessage>,
        init_message_type::<KeyInputMessage>,
        init_message_type::<MouseInputMessage>,
        init_message_type::<ExitMessage>,
    ));

    schedules.message_update.add_systems((
        update_message_type::<MouseMotionMessage>,
        update_message_type::<KeyInputMessage>,
        update_message_type::<MouseInputMessage>,
        update_message_type::<ExitMessage>,
    ));
}

fn init_message_type<T: Message>(world: &mut World) {
    world.insert_resource(Messages::<T>::default());
}

fn update_message_type<T: Message>(mut messages: ResMut<Messages<T>>) {
    messages.update();
}

#[derive(Message, Deref, DerefMut)]
pub struct MouseMotionMessage(pub glam::DVec2);

#[derive(Message, Deref, DerefMut)]
pub struct KeyInputMessage(pub winit::event::KeyEvent);

#[derive(Message)]
pub struct MouseInputMessage {
    pub state: winit::event::ElementState,
    pub button: winit::event::MouseButton,
}

#[derive(Message)]
pub struct ExitMessage;
