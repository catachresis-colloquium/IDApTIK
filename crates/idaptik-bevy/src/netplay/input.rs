//! Queue role-specific keyboard edges until the shared lockstep driver samples them.
use super::plugin::NetplayState;
use crate::driver::CommandQueue;
use bevy::prelude::*;
use idaptik_net::envelope::Role;

pub(crate) fn capture_lockstep_input(
    mut state: ResMut<NetplayState>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut queue: ResMut<CommandQueue>,
    mut exit: MessageWriter<AppExit>,
) {
    if !state.live {
        if state.in_lobby && keyboard.just_pressed(KeyCode::Enter) {
            state
                .ready
                .store(true, std::sync::atomic::Ordering::Release);
        }
        if keyboard.just_pressed(KeyCode::Escape) {
            exit.write(AppExit::Success);
        }
        return;
    }
    match state.role {
        Role::Hacker => crate::keymap::decode_hacker(&keyboard, &mut queue),
        Role::Infiltrator => crate::keymap::decode_infiltrator(&keyboard, &mut queue),
    }
    if std::mem::take(&mut state.reconcile_buttons) && state.role == Role::Infiltrator {
        crate::keymap::reconcile_infiltrator(&keyboard, &mut queue);
    }
    if crate::keymap::decode_session(&keyboard, &mut queue) {
        exit.write(AppExit::Success);
    }
    for command in queue.pending.drain(..) {
        let _ = state.commands.send(command);
    }
}

#[cfg(test)]
mod tests {
    use super::super::connection::Update as SeatUpdate;
    use super::*;
    use idaptik_core::scenario::command::{Button, Command};
    use idaptik_net::live::LiveStatus;

    #[test]
    fn enter_confirms_the_gui_lobby_without_sending_gameplay() {
        use std::sync::atomic::Ordering;
        let (mut app, inputs, frames) = super::super::plugin::input_test_app(Role::Hacker);
        frames
            .send(SeatUpdate::Live(LiveStatus::Lobby {
                local_ready: false,
                peer_ready: true,
            }))
            .unwrap();
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::Digit2);
            keys.press(KeyCode::Enter);
        }
        app.update();
        assert!(
            app.world()
                .resource::<NetplayState>()
                .ready
                .load(Ordering::Acquire)
        );
        assert!(inputs.try_recv().is_err());
    }

    #[test]
    fn a_release_during_peer_loss_is_applied_on_resume() {
        let (mut app, inputs, frames) = super::super::plugin::input_test_app(Role::Infiltrator);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyA);
        app.update();
        assert!(inputs.try_recv().is_ok());
        frames.send(SeatUpdate::Live(LiveStatus::PeerLost)).unwrap();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyA);
        app.update();
        assert!(inputs.try_recv().is_err());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        frames.send(SeatUpdate::Live(LiveStatus::Live)).unwrap();
        app.update();
        assert!(inputs.try_iter().any(|cmd| cmd
            == Command::SetButton {
                button: Button::Left,
                down: false
            }));
    }

    #[test]
    fn first_live_frame_recovers_a_key_held_while_waiting() {
        let (mut app, inputs, frames) = super::super::plugin::input_test_app(Role::Infiltrator);
        frames
            .send(SeatUpdate::Live(LiveStatus::WaitingForPeer))
            .unwrap();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyA);
        app.update();
        assert!(inputs.try_recv().is_err());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        frames.send(SeatUpdate::Live(LiveStatus::Live)).unwrap();
        app.update();
        assert!(inputs.try_iter().any(|cmd| cmd
            == Command::SetButton {
                button: Button::Left,
                down: true
            }));
    }

    #[test]
    fn tab_resumes_a_paused_snapshot_on_the_first_press() {
        let (mut app, inputs, frames) = super::super::plugin::input_test_app(Role::Hacker);
        let mut sim = app
            .world()
            .resource::<crate::driver::SimState>()
            .sim
            .clone();
        let events = sim.tick(&idaptik_core::scenario::command::fold(
            &[Command::Pause { on: true }],
            &mut Default::default(),
        ));
        frames
            .send(SeatUpdate::Frame {
                sim: Box::new(sim),
                events,
                history: true,
            })
            .unwrap();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Tab);
        app.update();
        assert_eq!(inputs.try_recv().unwrap(), Command::Pause { on: false });
    }

    #[test]
    fn keyboard_edges_reach_the_live_driver_only_for_the_claimed_seat() {
        for role in [Role::Infiltrator, Role::Hacker] {
            let (mut app, inputs, _frames) = super::super::plugin::input_test_app(role);
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.press(KeyCode::KeyA);
                keys.press(KeyCode::Digit1);
            }
            app.update();
            let commands: Vec<_> = inputs.try_iter().collect();
            assert_eq!(commands.len(), 1);
            match role {
                Role::Infiltrator => assert_eq!(
                    commands[0],
                    Command::SetButton {
                        button: Button::Left,
                        down: true
                    }
                ),
                Role::Hacker => assert!(matches!(commands[0], Command::Uplink { .. })),
            }
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.clear();
                keys.release(KeyCode::KeyA);
            }
            app.update();
            let released: Vec<_> = inputs.try_iter().collect();
            match role {
                Role::Infiltrator => assert_eq!(
                    released,
                    vec![Command::SetButton {
                        button: Button::Left,
                        down: false
                    }]
                ),
                Role::Hacker => assert!(released.is_empty()),
            }
        }
    }
}
