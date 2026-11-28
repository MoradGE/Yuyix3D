//! The keyboard's stand-in pad, shaped like a pad a PC player would tune:
//! axes and triggers ramp toward what the keys ask for (a half-held stick
//! walks, a full one runs), the captured mouse turns the right stick, and
//! `VICTORY_PAD_KEYS` rebinds any control.
//!
//! `VICTORY_PAD_RAMP_MS` is the time a stick or trigger takes to cross its
//! full range (60 by default; 0 makes the keys as they are pressed, as
//! before). `VICTORY_MOUSE_SENS` is how much of the right stick a pixel of
//! mouse motion asks for (0.05; 0 turns mouse-look off), and the stick falls
//! back to the centre in `LOOK_DECAY` once the mouse rests.

use std::sync::LazyLock;

use super::{KeyState, MouseState, PadState};

/// One control of the stand-in pad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Control {
    /// A button bit (`super::A`, `super::LEFT_SHOULDER`, ...).
    Button(u32),
    /// A trigger, left or right.
    Trigger { right: bool },
    /// One stick axis and the way a key pushes it.
    Stick { right: bool, x: bool, sign: f32 },
}

use Control::{Button, Stick, Trigger};

const fn stick(right: bool, x: bool, sign: f32) -> Control {
    Stick { right, x, sign }
}

/// The table before `VICTORY_PAD_KEYS`: the keys the README lists.
const DEFAULT: [(u8, Control); 24] = [
    (0x1B, Button(super::MENU)), // Esc
    (0x09, Button(super::VIEW)), // Tab
    (0x0D, Button(super::A)),    // Enter
    (0x08, Button(super::B)),    // Backspace
    (b'X', Button(super::X)),
    (b'Y', Button(super::Y)),
    (0x26, Button(super::UP)), // arrows
    (0x28, Button(super::DOWN)),
    (0x25, Button(super::LEFT)),
    (0x27, Button(super::RIGHT)),
    (b'Q', Button(super::LEFT_SHOULDER)),
    (b'E', Button(super::RIGHT_SHOULDER)),
    (b'F', Button(super::LEFT_STICK)),
    (b'H', Button(super::RIGHT_STICK)),
    (b'Z', Trigger { right: false }),
    (b'C', Trigger { right: true }),
    (b'W', stick(false, false, 1.0)),
    (b'S', stick(false, false, -1.0)),
    (b'A', stick(false, true, -1.0)),
    (b'D', stick(false, true, 1.0)),
    (b'I', stick(true, false, 1.0)),
    (b'K', stick(true, false, -1.0)),
    (b'J', stick(true, true, -1.0)),
    (b'L', stick(true, true, 1.0)),
];

/// Seconds of mouse-driven stick travel left unasked before the stick takes
/// itself back to the centre.
const LOOK_DECAY: f32 = 0.05;

/// How the stand-in pad is tuned; read once, from the environment.
pub(super) struct Setup {
    /// Virtual key and what holding it asks of the pad.
    bindings: Vec<(u8, Control)>,
    /// Seconds for a stick or trigger to cross its full range.
    ramp: f32,
    /// Right stick travel, in stick units, per pixel of mouse motion.
    sens: f32,
}

impl Setup {
    fn read() -> Setup {
        let ramp = seconds("VICTORY_PAD_RAMP_MS", 60.0);
        let sens = number("VICTORY_MOUSE_SENS", 0.05);
        let mut bindings = DEFAULT.to_vec();
        if let Ok(spec) = std::env::var("VICTORY_PAD_KEYS") {
            for item in spec.split([',', ';']).filter(|s| !s.trim().is_empty()) {
                let Some((control, key)) = item.split_once('=') else {
                    tracing::warn!(item, "VICTORY_PAD_KEYS: not <control>=<key>");
                    continue;
                };
                let (Some(control), Some(key)) = (parse_control(control), parse_key(key)) else {
                    tracing::warn!(item, "VICTORY_PAD_KEYS: unknown control or key");
                    continue;
                };
                bindings.retain(|(_, c)| *c != control);
                bindings.push((key, control));
            }
        }
        tracing::info!(
            bindings = bindings.len(),
            ramp_ms = ramp * 1000.0,
            mouse_sens = sens,
            "stand-in pad"
        );
        Setup {
            bindings,
            ramp,
            sens,
        }
    }

    /// The button a virtual key presses, for the scripted keys
    /// (`VICTORY_KEYS`) that must reach a real pad too.
    pub(super) fn button(&self, key: u8) -> Option<u32> {
        self.bindings
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, c)| match c {
                Button(bit) => Some(*bit),
                _ => None,
            })
    }
}

pub(super) fn setup() -> &'static Setup {
    static SETUP: LazyLock<Setup> = LazyLock::new(Setup::read);
    &SETUP
}

fn number(name: &str, default: f32) -> f32 {
    match std::env::var(name) {
        Ok(v) => v.trim().parse().unwrap_or_else(|_| {
            tracing::warn!(name, value = %v, "not a number; using the default");
            default
        }),
        Err(_) => default,
    }
}

/// Milliseconds in the environment, seconds here; never negative.
fn seconds(name: &str, default_ms: f32) -> f32 {
    number(name, default_ms).max(0.0) / 1000.0
}

/// A control's name in `VICTORY_PAD_KEYS`.
fn parse_control(name: &str) -> Option<Control> {
    let name = name.trim().to_ascii_lowercase();
    let stick = |right, x, sign| Stick { right, x, sign };
    Some(match name.as_str() {
        "menu" => Button(super::MENU),
        "view" => Button(super::VIEW),
        "a" => Button(super::A),
        "b" => Button(super::B),
        "x" => Button(super::X),
        "y" => Button(super::Y),
        "up" => Button(super::UP),
        "down" => Button(super::DOWN),
        "left" => Button(super::LEFT),
        "right" => Button(super::RIGHT),
        "lb" => Button(super::LEFT_SHOULDER),
        "rb" => Button(super::RIGHT_SHOULDER),
        "ls" => Button(super::LEFT_STICK),
        "rs" => Button(super::RIGHT_STICK),
        "lt" => Trigger { right: false },
        "rt" => Trigger { right: true },
        "lstick_up" => stick(false, false, 1.0),
        "lstick_down" => stick(false, false, -1.0),
        "lstick_left" => stick(false, true, -1.0),
        "lstick_right" => stick(false, true, 1.0),
        "rstick_up" => stick(true, false, 1.0),
        "rstick_down" => stick(true, false, -1.0),
        "rstick_left" => stick(true, true, -1.0),
        "rstick_right" => stick(true, true, 1.0),
        _ => return None,
    })
}

/// A key's name in `VICTORY_PAD_KEYS`: one letter or digit, or a name from
/// the table.
fn parse_key(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_lowercase();
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'a'..='z' => Some(c.to_ascii_uppercase() as u8),
            '0'..='9' => Some(c as u8),
            _ => None,
        };
    }
    if let Some(digit) = name.strip_prefix('f').and_then(|n| n.parse::<u8>().ok())
        && (1..=12).contains(&digit)
    {
        return Some(0x6F + digit);
    }
    Some(match name.as_str() {
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "enter" | "return" => 0x0D,
        "backspace" | "back" => 0x08,
        "space" => b' ',
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "shift" | "lshift" => 0xA0,
        "rshift" => 0xA1,
        "ctrl" | "lctrl" => 0xA2,
        "rctrl" => 0xA3,
        "alt" | "lalt" => 0xA4,
        "ralt" => 0xA5,
        "insert" => 0x2D,
        "delete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "-" => 0xBD,
        "=" => 0xBB,
        "," => 0xBC,
        "." => 0xBE,
        "/" => 0xBF,
        ";" => 0xBA,
        "'" => 0xDE,
        "[" => 0xDB,
        "]" => 0xDD,
        "\\" => 0xDC,
        "`" => 0xC0,
        _ => return None,
    })
}

/// What the keys asked of the pad last time, and where the pad is now.
#[derive(Default)]
pub(super) struct Stand {
    left: [f32; 2],
    right: [f32; 2],
    triggers: [f32; 2],
    /// Mouse-look still left to spend, in stick units.
    look: [f32; 2],
    at: Option<u64>,
    mouse: Option<(i64, i64)>,
}

impl Stand {
    /// The pad the keys (and, with no host pad connected, the captured mouse)
    /// ask for at `at` microseconds. Axes move at the tuned speed, so a
    /// quick tap tilts a little and holding the key reaches the full range.
    pub(super) fn pad(
        &mut self,
        keys: &[KeyState],
        mouse: Option<MouseState>,
        aiming: bool,
        at: u64,
    ) -> PadState {
        let setup = setup();
        // The first step has no history: treat it as one poll.
        let dt = self
            .at
            .map_or(0.008, |was| at.saturating_sub(was) as f32 / 1e6)
            .min(0.25);
        self.at = Some(at);

        let mut buttons = 0;
        let mut left = [0.0f32; 2];
        let mut right = [0.0f32; 2];
        let mut triggers = [0.0f32; 2];
        for &(key, control) in &setup.bindings {
            // By where the key is, not what the layout prints on it ([`super::pad_key`]).
            if !keys.iter().any(|k| super::pad_key(k) == key) {
                continue;
            }
            match control {
                Button(bit) => buttons |= bit,
                Trigger { right } => triggers[if right { 1 } else { 0 }] = 1.0,
                Stick { right: r, x, sign } => {
                    // Opposite keys cancel: both bound means no tilt.
                    let axis = if x { 0 } else { 1 };
                    let value = if r { &mut right } else { &mut left };
                    value[axis] += sign;
                }
            }
        }

        if aiming
            && setup.sens > 0.0
            && let (Some(mouse), Some((x, y))) = (mouse, self.mouse)
        {
            self.look[0] += (mouse.position_x - x) as f32 * setup.sens;
            self.look[1] -= (mouse.position_y - y) as f32 * setup.sens;
        }
        self.mouse = mouse.map(|m| (m.position_x, m.position_y));
        self.look[0] = self.look[0].clamp(-2.0, 2.0);
        self.look[1] = self.look[1].clamp(-2.0, 2.0);
        let fall = if aiming { dt / LOOK_DECAY } else { 1.0 };
        self.look[0] = toward(self.look[0], 0.0, fall);
        self.look[1] = toward(self.look[1], 0.0, fall);

        let step = if setup.ramp > 0.0 {
            (dt / setup.ramp).min(1.0)
        } else {
            1.0
        };
        for i in 0..2 {
            self.left[i] = toward(self.left[i], left[i].clamp(-1.0, 1.0), step);
            self.triggers[i] = toward(self.triggers[i], triggers[i], step);
            self.right[i] = toward(self.right[i], right[i].clamp(-1.0, 1.0), step);
        }
        clamp_radial(&mut self.left);
        // The aim is whichever asks for more: the keys, or what the mouse
        // has left to spend.
        clamp_radial(&mut self.right);
        let mut aim = [self.right[0], self.right[1]];
        for (axis, look) in self.look.iter().enumerate() {
            if look.abs() > aim[axis].abs() {
                aim[axis] = look.clamp(-1.0, 1.0);
            }
        }
        clamp_radial(&mut aim);

        PadState {
            buttons,
            left_trigger: self.triggers[0],
            right_trigger: self.triggers[1],
            left_x: self.left[0],
            left_y: self.left[1],
            right_x: aim[0],
            right_y: aim[1],
        }
    }
}

/// `current` stepped toward `target` by `step` of the full range, landing on
/// it exactly rather than approaching it forever.
fn toward(current: f32, target: f32, step: f32) -> f32 {
    let delta = target - current;
    if delta.abs() <= step {
        target
    } else {
        current + step * delta.signum()
    }
}

/// A stick never leans further than a full circle.
fn clamp_radial(stick: &mut [f32; 2]) {
    let len = (stick[0] * stick[0] + stick[1] * stick[1]).sqrt();
    if len > 1.0 {
        stick[0] /= len;
        stick[1] /= len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(virtual_key: u8) -> KeyState {
        KeyState {
            scan_code: super::super::letter_position(virtual_key)
                .unwrap_or(u32::from(virtual_key) + 0x100),
            virtual_key,
            ..Default::default()
        }
    }

    fn mouse(x: i64, y: i64) -> MouseState {
        MouseState {
            position_x: x,
            position_y: y,
            ..Default::default()
        }
    }

    /// Steps the pad `ms` after the last step, on this test's own clock.
    fn hold(stand: &mut Stand, at: &mut u64, keys: &[KeyState], ms: u64) -> PadState {
        *at += ms * 1000;
        stand.pad(keys, None, false, *at)
    }

    #[test]
    fn keys_reach_the_whole_range_after_the_ramp() {
        let mut stand = Stand::default();
        let mut at = 1_000_000;
        // A quick tap only tilts: the ramp is what makes walking possible.
        let tapped = hold(&mut stand, &mut at, &[key(b'W')], 10);
        assert!(
            tapped.left_y > 0.0 && tapped.left_y < 1.0,
            "{}",
            tapped.left_y
        );
        let held = hold(&mut stand, &mut at, &[key(b'W')], 100);
        assert_eq!(
            (held.left_y, held.right_trigger, held.buttons),
            (1.0, 0.0, 0)
        );
        // Releasing brings it back down, no snap.
        let released = hold(&mut stand, &mut at, &[], 20);
        assert!(released.left_y > 0.0 && released.left_y < 1.0);
        assert_eq!(hold(&mut stand, &mut at, &[], 100), PadState::default());
    }

    #[test]
    fn toward_lands_on_the_target() {
        // The tuned ramp is read once from the environment, so this test only
        // pins down the arithmetic it feeds.
        assert_eq!(toward(0.0, 1.0, 1.0), 1.0);
        assert_eq!(toward(1.0, 0.0, 1.0), 0.0);
        assert_eq!(toward(0.0, 1.0, 0.25), 0.25);
        assert_eq!(toward(1.0, 0.0, 2.0), 0.0);
    }

    #[test]
    fn opposite_keys_cancel_and_opposite_axes_are_clamped() {
        let mut stand = Stand::default();
        let mut at = 1_000_000;
        let keys = [key(b'W'), key(b'S'), key(b'A'), key(b'D')];
        let rest = hold(&mut stand, &mut at, &keys, 100);
        assert_eq!((rest.left_x, rest.left_y), (0.0, 0.0));
        let diagonal = hold(&mut stand, &mut at, &[key(b'W'), key(b'D')], 100);
        let len = (diagonal.left_x * diagonal.left_x + diagonal.left_y * diagonal.left_y).sqrt();
        assert!((len - 1.0).abs() < 1e-4, "{len}");
        assert!(diagonal.left_x > 0.0 && diagonal.left_y > 0.0);
    }

    #[test]
    fn the_mouse_turns_and_the_stick_returns_to_the_centre() {
        let mut stand = Stand::default();
        stand.pad(&[], Some(mouse(10, 10)), true, 0);
        // Right and up: right is +x, up is -y on the stick.
        let turned = stand.pad(&[], Some(mouse(30, -10)), true, 8_000);
        assert!(turned.right_x > 0.0, "{turned:?}");
        assert!(turned.right_y > 0.0, "{turned:?}");
        // The sample alone does not keep it turned: it decays back.
        let rested = stand.pad(&[], Some(mouse(30, -10)), true, 400_000);
        assert_eq!(PadState::default(), rested);
    }

    #[test]
    fn no_mouse_look_while_a_host_pad_is_connected() {
        let mut stand = Stand::default();
        stand.pad(&[], Some(mouse(0, 0)), false, 0);
        let turned = stand.pad(&[], Some(mouse(40, 40)), false, 8_000);
        assert_eq!((turned.right_x, turned.right_y), (0.0, 0.0));
    }

    #[test]
    fn controls_and_keys_parse_by_name() {
        assert_eq!(parse_key("w"), Some(b'W'));
        assert_eq!(parse_key("W"), Some(b'W'));
        assert_eq!(parse_key("shift"), Some(0xA0));
        assert_eq!(parse_key("f5"), Some(0x74));
        assert_eq!(parse_key("f13"), None);
        assert_eq!(parse_key("nope"), None);
        assert_eq!(parse_control("rt"), Some(Trigger { right: true }));
        assert_eq!(
            parse_control("rstick_left"),
            Some(Stick {
                right: true,
                x: true,
                sign: -1.0
            })
        );
        assert_eq!(parse_control("nope"), None);
    }
}
