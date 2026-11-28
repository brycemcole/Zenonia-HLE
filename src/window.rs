/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Abstraction of window setup, OpenGL context creation and event handling.
//!
//! Implemented using the sdl2 crate (a Rust wrapper for SDL2). All usage of
//! SDL should be confined to this module.
//!
//! There is currently no separation of concerns between a single window and
//! window system interaction in general, because it is assumed only one window
//! will be needed for the runtime of the app.

use crate::gles::present::present_frame;
use crate::gles::{create_gles1_ctx_no_parent_stack, GLESContext, GLES};
use crate::image::Image;
use crate::matrix::Matrix;
use crate::options::Options;
use crate::Environment;
use sdl2::mouse::MouseButton;
use sdl2::pixels::PixelFormatEnum;
use sdl2::surface::Surface;
use sdl2_sys::SDL_PowerState;
use std::collections::{HashMap, VecDeque};
use std::env;
use std::f32::consts::{FRAC_PI_2, PI};
use std::fs;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

#[allow(non_camel_case_types)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum DeviceFamily {
    iPhone,
    iPad,
}
impl std::fmt::Display for DeviceFamily {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}
impl DeviceFamily {
    pub fn portrait_size(&self) -> (u32, u32) {
        match self {
            DeviceFamily::iPhone => (320, 480),
            DeviceFamily::iPad => (768, 1024),
        }
    }
}
impl TryFrom<u64> for DeviceFamily {
    type Error = ();
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(DeviceFamily::iPhone),
            2 => Ok(DeviceFamily::iPad),
            _ => Err(()),
        }
    }
}
impl TryFrom<&str> for DeviceFamily {
    type Error = ();
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "iphone" => Ok(DeviceFamily::iPhone),
            "ipad" => Ok(DeviceFamily::iPad),
            _ => Err(()),
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum DeviceOrientation {
    Portrait,
    PortraitUpsideDown,
    LandscapeLeft,
    LandscapeRight,
}
fn size_for_orientation(
    family: DeviceFamily,
    orientation: DeviceOrientation,
    scale_hack: NonZeroU32,
) -> (u32, u32) {
    let (width, height) = family.portrait_size();
    let scale_hack = scale_hack.get();
    match orientation {
        DeviceOrientation::Portrait => (width * scale_hack, height * scale_hack),
        DeviceOrientation::PortraitUpsideDown => (width * scale_hack, height * scale_hack),
        DeviceOrientation::LandscapeLeft => (height * scale_hack, width * scale_hack),
        DeviceOrientation::LandscapeRight => (height * scale_hack, width * scale_hack),
    }
}
fn rotate_fullscreen_size(orientation: DeviceOrientation, screen_size: (u32, u32)) -> (u32, u32) {
    let (short_side, long_side) = if screen_size.0 < screen_size.1 {
        (screen_size.0, screen_size.1)
    } else {
        (screen_size.1, screen_size.0)
    };
    match orientation {
        DeviceOrientation::Portrait | DeviceOrientation::PortraitUpsideDown => {
            (short_side, long_side)
        }
        DeviceOrientation::LandscapeLeft | DeviceOrientation::LandscapeRight => {
            (long_side, short_side)
        }
    }
}
/// Tell SDL2 what orientation we want. Only useful on Android.
fn set_sdl2_orientation(orientation: DeviceOrientation) {
    // Despite the name, this hint works on Android too.
    sdl2::hint::set(
        "SDL_IOS_ORIENTATIONS",
        match orientation {
            DeviceOrientation::Portrait => "Portrait",
            // The inversion is deliberate. These probably correspond to
            // iPhone OS content orientations?
            DeviceOrientation::PortraitUpsideDown => "PortraitUpsideDown",
            DeviceOrientation::LandscapeLeft => "LandscapeRight",
            DeviceOrientation::LandscapeRight => "LandscapeLeft",
        },
    );
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum FingerId {
    Mouse,
    Touch(i64),
    VirtualCursor,
    ZenoniaKeyboard(u8),
    ButtonToTouch(crate::options::Button),
    StickToTouch,
    DpadToTouch,
}
pub type Coords = (f32, f32);
const MINIMUM_GUEST_TOUCH_HOLD: Duration = Duration::from_millis(0);

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum ZenoniaKeyboardAction {
    MoveLeft,
    MoveUp,
    MoveRight,
    MoveDown,
    Attack,
    SkillTopLeft,
    SkillTopRight,
    SkillMiddleLeft,
    SkillMiddleRight,
    SkillBottomLeft,
    SkillBottomRight,
    Hotbar(u8),
    Secondary,
}

fn zenonia_keyboard_action(keycode: sdl2::keyboard::Keycode) -> Option<ZenoniaKeyboardAction> {
    use sdl2::keyboard::Keycode;
    match keycode {
        Keycode::Left => Some(ZenoniaKeyboardAction::MoveLeft),
        Keycode::Up => Some(ZenoniaKeyboardAction::MoveUp),
        Keycode::Right => Some(ZenoniaKeyboardAction::MoveRight),
        Keycode::Down => Some(ZenoniaKeyboardAction::MoveDown),
        Keycode::S | Keycode::Space => Some(ZenoniaKeyboardAction::Attack),
        Keycode::Q => Some(ZenoniaKeyboardAction::SkillTopLeft),
        Keycode::E => Some(ZenoniaKeyboardAction::SkillTopRight),
        Keycode::A => Some(ZenoniaKeyboardAction::SkillMiddleLeft),
        Keycode::D => Some(ZenoniaKeyboardAction::SkillMiddleRight),
        Keycode::Z => Some(ZenoniaKeyboardAction::SkillBottomLeft),
        Keycode::X => Some(ZenoniaKeyboardAction::SkillBottomRight),
        Keycode::Num1 | Keycode::Kp1 => Some(ZenoniaKeyboardAction::Hotbar(0)),
        Keycode::Num2 | Keycode::Kp2 => Some(ZenoniaKeyboardAction::Hotbar(1)),
        Keycode::Num3 | Keycode::Kp3 => Some(ZenoniaKeyboardAction::Hotbar(2)),
        Keycode::Num4 | Keycode::Kp4 => Some(ZenoniaKeyboardAction::Hotbar(3)),
        Keycode::Num5 | Keycode::Kp5 => Some(ZenoniaKeyboardAction::Hotbar(4)),
        Keycode::Num6 | Keycode::Kp6 => Some(ZenoniaKeyboardAction::Hotbar(5)),
        Keycode::R => Some(ZenoniaKeyboardAction::Secondary),
        _ => None,
    }
}

fn zenonia_action_id(action: ZenoniaKeyboardAction) -> u8 {
    match action {
        ZenoniaKeyboardAction::Attack => 0,
        ZenoniaKeyboardAction::SkillTopLeft => 1,
        ZenoniaKeyboardAction::SkillTopRight => 2,
        ZenoniaKeyboardAction::SkillMiddleLeft => 3,
        ZenoniaKeyboardAction::SkillMiddleRight => 4,
        ZenoniaKeyboardAction::SkillBottomLeft => 5,
        ZenoniaKeyboardAction::SkillBottomRight => 6,
        ZenoniaKeyboardAction::Hotbar(slot) => 7 + slot,
        ZenoniaKeyboardAction::Secondary => 13,
        ZenoniaKeyboardAction::MoveLeft
        | ZenoniaKeyboardAction::MoveUp
        | ZenoniaKeyboardAction::MoveRight
        | ZenoniaKeyboardAction::MoveDown => 14,
    }
}

fn zenonia_action_coords(action: ZenoniaKeyboardAction) -> Coords {
    match action {
        ZenoniaKeyboardAction::Attack => (448.0, 205.0),
        ZenoniaKeyboardAction::SkillTopLeft => (426.0, 155.0),
        ZenoniaKeyboardAction::SkillTopRight => (446.0, 155.0),
        ZenoniaKeyboardAction::SkillMiddleLeft => (426.0, 199.0),
        ZenoniaKeyboardAction::SkillMiddleRight => (446.0, 199.0),
        ZenoniaKeyboardAction::SkillBottomLeft => (426.0, 222.0),
        ZenoniaKeyboardAction::SkillBottomRight => (446.0, 222.0),
        ZenoniaKeyboardAction::Hotbar(slot) => {
            const HOTBAR_X: [f32; 6] = [177.0, 216.0, 256.0, 296.0, 336.0, 379.0];
            (HOTBAR_X[slot as usize], 304.0)
        }
        ZenoniaKeyboardAction::Secondary => (448.0, 280.0),
        ZenoniaKeyboardAction::MoveLeft
        | ZenoniaKeyboardAction::MoveUp
        | ZenoniaKeyboardAction::MoveRight
        | ZenoniaKeyboardAction::MoveDown => unreachable!(),
    }
}

fn touch_up_is_due(
    current_batch: u64,
    now: Instant,
    (down_batch, down_at): (u64, Instant),
) -> bool {
    down_batch != current_batch && now.duration_since(down_at) >= MINIMUM_GUEST_TOUCH_HOLD
}

fn map_window_to_guest(
    (in_x, in_y): Coords,
    (viewport_x, viewport_y, viewport_width, viewport_height): (u32, u32, u32, u32),
    rotation_matrix: Matrix<2>,
    (guest_width, guest_height): (u32, u32),
) -> Coords {
    // Normalize around the centre of the exact rectangle used by the renderer.
    let x = (in_x - viewport_x as f32) / viewport_width as f32 - 0.5;
    let y = (in_y - viewport_y as f32) / viewport_height as f32 - 0.5;
    let [x, y] = rotation_matrix.inverse().unwrap().transform([x, y]);
    (
        ((x + 0.5) * guest_width as f32).round(),
        ((y + 0.5) * guest_height as f32).round(),
    )
}

#[cfg(test)]
fn map_guest_to_window(
    (guest_x, guest_y): Coords,
    (viewport_x, viewport_y, viewport_width, viewport_height): (u32, u32, u32, u32),
    rotation_matrix: Matrix<2>,
    (guest_width, guest_height): (u32, u32),
) -> Coords {
    let x = guest_x / guest_width as f32 - 0.5;
    let y = guest_y / guest_height as f32 - 0.5;
    let [x, y] = rotation_matrix.transform([x, y]);
    (
        viewport_x as f32 + (x + 0.5) * viewport_width as f32,
        viewport_y as f32 + (y + 0.5) * viewport_height as f32,
    )
}

#[cfg(target_os = "ios")]
type NativeTouchPollFn =
    unsafe extern "C" fn(*mut i32, *mut i64, *mut f32, *mut f32, *mut f64) -> i32;

#[cfg(target_os = "ios")]
type NativeTouchReportFn = unsafe extern "C" fn(f32, f32, f32, f32);

#[cfg(target_os = "ios")]
unsafe extern "C" {
    fn UIKit_GL_PresentCurrentDrawable();
}

#[cfg(target_os = "ios")]
struct NativeTouchBridge {
    poll: NativeTouchPollFn,
    report: Option<NativeTouchReportFn>,
}

struct DpadState {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    active: bool,
}

#[derive(Debug)]
pub enum TextInputEvent {
    Text(String),
    Backspace,
    Return,
}

#[derive(Debug)]
pub enum Event {
    /// User requested quit.
    Quit,
    /// OS has informed touchHLE it will soon become inactive.
    /// (iOS `applicationWillResignActive:`, Android `onPause()`)
    AppWillResignActive,
    /// OS has informed touchHLE it will soon terminate.
    /// (iOS `applicationWillTerminate:`, Android `onDestroy()`)
    AppWillTerminate,
    TouchesDown(HashMap<FingerId, Coords>),
    TouchesMove(HashMap<FingerId, Coords>),
    TouchesUp(HashMap<FingerId, Coords>),
    /// User pressed F12, requesting that execution be paused and the debugger
    /// take over.
    EnterDebugger,
    TextInput(TextInputEvent),
}

pub enum BatteryState {
    Unknown,
    OnBattery,
    NoBattery,
    Charging,
    Full,
}

pub enum GLVersion {
    /// OpenGL ES 1.1
    GLES11,
    /// OpenGL 2.1 compatibility profile
    GL21Compat,
}

pub struct GLContext(sdl2::video::GLContext);

impl GLContext {
    pub fn is_current(&self) -> bool {
        self.0.is_current()
    }
}

fn surface_from_image(image: &Image) -> Surface<'_> {
    let src_pixels = image.pixels();
    let (width, height) = image.dimensions();

    let mut surface = Surface::new(width, height, PixelFormatEnum::RGBA32).unwrap();
    let (width, height) = (width as usize, height as usize);
    let pitch = surface.pitch() as usize;
    surface.with_lock_mut(|dst_pixels| {
        for y in 0..height {
            for x in 0..width {
                for channel in 0..4 {
                    let src_idx = y * width * 4 + x * 4 + channel;
                    let dst_idx = y * pitch + x * 4 + channel;
                    dst_pixels[dst_idx] = src_pixels[src_idx];
                }
            }
        }
    });
    surface
}

pub struct Window {
    _sdl_ctx: sdl2::Sdl,
    video_ctx: sdl2::VideoSubsystem,
    window: sdl2::video::Window,
    event_pump: sdl2::EventPump,
    event_queue: VecDeque<Event>,
    /// Down events are made observable for at least one guest run-loop turn
    /// and 50 ms before their matching up event is released. Old games often
    /// sample touch state once per rendered frame, so draining both together
    /// makes a normal quick tap disappear.
    guest_event_batch: u64,
    touch_down_delivery: HashMap<FingerId, (u64, Instant)>,
    #[cfg(target_os = "ios")]
    native_touch_bridge: Option<NativeTouchBridge>,
    /// Optional native-test taps, encoded as `delay_ms,x,y;...` in
    /// TOUCHHLE_SCRIPTED_TAPS. Guest coordinates make this independent of
    /// window scaling and orientation. The variable is never set by the iOS
    /// launcher.
    scripted_taps: VecDeque<(Instant, Coords)>,
    /// Optional test-only command file. Each appended line is `x,y` in guest
    /// coordinates and is consumed once. This lets a Simulator test advance
    /// one confirmed screen at a time instead of relying on fragile delays.
    scripted_tap_file: Option<PathBuf>,
    scripted_tap_file_consumed: usize,
    scripted_tap_file_last_checked: Instant,
    scripted_tap_file_releases: VecDeque<(Instant, Coords)>,
    last_polled: Instant,
    /// Separate queue for extremely high-priority events (e.g. app about to
    /// terminate).
    high_priority_event: Option<Event>,
    enable_event_polling: bool,
    #[cfg(target_os = "macos")]
    max_height: u32,
    #[cfg(target_os = "macos")]
    viewport_y_offset: u32,
    /// Copy of `fullscreen` on [Options]. Note that this is meaningless when
    /// [Self::rotatable_fullscreen] returns [true].
    fullscreen: bool,
    scale_hack: NonZeroU32,
    internal_gl_ins: Option<Box<dyn GLESContext>>,
    splash_image: Option<Image>,
    device_family: DeviceFamily,
    device_orientation: DeviceOrientation,
    controller_ctx: sdl2::GameControllerSubsystem,
    controllers: Vec<sdl2::controller::GameController>,
    dpad_state: DpadState,
    zenonia_keyboard_dpad_state: DpadState,
    stick_active: bool,
    _sensor_ctx: sdl2::SensorSubsystem,
    accelerometer: Option<sdl2::sensor::Sensor>,
    virtual_cursor_last: Option<(f32, f32, bool, bool)>,
    virtual_cursor_last_unsticky: Option<(f32, f32, Instant)>,
    virtual_accelerometer_last: Option<(f32, f32, bool)>,
    /// Whether or not we are on the "main" environment stack (rather than
    /// a coroutine stack). Checked in various functions to make sure that
    /// certain SDL functions (that call JNI functions) are on the main
    /// stack on Android.
    pub(super) on_main_stack: bool,
}

impl Window {
    /// Returns [true] if touchHLE is running on a device where we should always
    /// display fullscreen, but SDL2 will let us control the orientation, i.e.
    /// Android devices.
    pub fn rotatable_fullscreen() -> bool {
        env::consts::OS == "android"
    }
    pub fn new(
        title: &str,
        icon: Option<Image>,
        launch_image: Option<Image>,
        options: &Options,
    ) -> Window {
        let sdl_ctx = sdl2::init().unwrap();
        let video_ctx = sdl_ctx.video().unwrap();

        // The "hidapi" feature of rust-sdl2 is enabled so that sdl2::sensor
        // is available, but we don't want to enable SDL's HIDAPI controller
        // drivers because they cause duplicated controllers on macOS
        // (https://github.com/libsdl-org/SDL/issues/7479). Once that's fixed,
        // remove this (https://github.com/touchHLE/touchHLE/issues/85).
        sdl2::hint::set("SDL_JOYSTICK_HIDAPI", "0");

        if env::consts::OS == "android" {
            // It's important to set context version BEFORE window creation
            // ref. https://wiki.libsdl.org/SDL2/SDL_GLattr
            let attr = video_ctx.gl_attr();
            attr.set_context_version(1, 1);
            attr.set_context_profile(sdl2::video::GLProfile::GLES);

            // Disable blocking of event loop when app is paused.
            sdl2::hint::set("SDL_ANDROID_BLOCK_ON_PAUSE", "0");
        }

        // Separate mouse and touch events
        sdl2::hint::set("SDL_TOUCH_MOUSE_EVENTS", "0");

        // SDL2 disables the screen saver by default, but iPhone OS enables
        // the idle timer that triggers sleep by default, so we turn it back on
        // here, and then the app can disable it if it wants to.
        video_ctx.enable_screen_saver();

        let scale_hack = options.scale_hack;
        // TODO: some apps specify their orientation in Info.plist, we could use
        // that here.
        let device_family = options.device_family.unwrap_or(DeviceFamily::iPhone);
        let device_orientation = options.initial_orientation;
        let fullscreen = options.fullscreen;

        // The Zenonia launcher supports one deliberate orientation. Setting
        // the SDL hint before window creation keeps UIKit, SDL and the guest's
        // initial rotation in agreement instead of relying on a later relayout.
        #[cfg(target_os = "ios")]
        set_sdl2_orientation(device_orientation);

        let mut window = if Self::rotatable_fullscreen() {
            // Without this, SDL will force fullscreen mode to be portrait.
            set_sdl2_orientation(device_orientation);
            let screen_size = video_ctx.display_bounds(0).unwrap().size();
            let (width, height) = rotate_fullscreen_size(device_orientation, screen_size);
            let window = video_ctx
                .window(title, width, height)
                .fullscreen()
                .opengl()
                .build()
                .unwrap();
            window
        } else if fullscreen {
            let (width, height) = video_ctx.display_bounds(0).unwrap().size();
            let window = video_ctx
                .window(title, width, height)
                .fullscreen_desktop()
                .opengl()
                .build()
                .unwrap();
            window
        } else {
            let (width, height) =
                size_for_orientation(device_family, device_orientation, scale_hack);
            let window = video_ctx
                .window(title, width, height)
                .position_centered()
                .opengl()
                .build()
                .unwrap();
            window
        };

        #[cfg(target_os = "ios")]
        let native_touch_bridge = unsafe {
            unsafe extern "C" {
                fn dlsym(
                    handle: *mut std::ffi::c_void,
                    symbol: *const std::ffi::c_char,
                ) -> *mut std::ffi::c_void;
            }
            const RTLD_DEFAULT: *mut std::ffi::c_void = (-2_isize) as *mut std::ffi::c_void;
            let symbol = dlsym(RTLD_DEFAULT, c"ZenoniaAdoptSDLWindow".as_ptr());
            if !symbol.is_null() {
                let adopt: unsafe extern "C" fn() = std::mem::transmute(symbol);
                adopt();
            }

            let poll_symbol = dlsym(RTLD_DEFAULT, c"ZenoniaPollNativeTouchEvent".as_ptr());
            let report_symbol = dlsym(RTLD_DEFAULT, c"ZenoniaReportMappedTouch".as_ptr());
            if poll_symbol.is_null() {
                None
            } else {
                echo!("Using the native iOS touch bridge.");
                Some(NativeTouchBridge {
                    poll: std::mem::transmute(poll_symbol),
                    report: (!report_symbol.is_null()).then(|| std::mem::transmute(report_symbol)),
                })
            }
        };

        if env::consts::OS == "android" {
            // Sanity check
            let gl_attr = video_ctx.gl_attr();
            debug_assert_eq!(gl_attr.context_profile(), sdl2::video::GLProfile::GLES);
            debug_assert_eq!(gl_attr.context_version(), (1, 1));
        }

        if let Some(icon) = icon {
            window.set_icon(surface_from_image(&icon));
        }

        let event_pump = sdl_ctx.event_pump().unwrap();

        let controller_ctx = sdl_ctx.game_controller().unwrap();

        let sensor_ctx = sdl_ctx.sensor().unwrap();
        let mut accelerometer: Option<sdl2::sensor::Sensor> = None;
        if let Ok(num_sensors) = sensor_ctx.num_sensors() {
            for sensor_idx in 0..num_sensors {
                if let Ok(sensor) = sensor_ctx.open(sensor_idx) {
                    if sensor.sensor_type() == sdl2::sensor::SensorType::Accelerometer {
                        log!("Accelerometer detected: {}.", sensor.name());
                        accelerometer = Some(sensor);
                        break;
                    }
                }
            }
        }

        #[cfg(target_os = "macos")]
        let max_height = window.size().1;

        let scripted_start = Instant::now();
        let scripted_taps = env::var("TOUCHHLE_SCRIPTED_TAPS")
            .ok()
            .into_iter()
            .flat_map(|script| {
                script
                    .split(';')
                    .filter_map(|tap| {
                        let mut parts = tap.split(',');
                        let delay_ms = parts.next()?.parse::<u64>().ok()?;
                        let x = parts.next()?.parse::<f32>().ok()?;
                        let y = parts.next()?.parse::<f32>().ok()?;
                        (parts.next().is_none())
                            .then_some((scripted_start + Duration::from_millis(delay_ms), (x, y)))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let scripted_tap_file = env::var_os("TOUCHHLE_SCRIPTED_TAP_FILE").map(PathBuf::from);

        let mut window = Window {
            _sdl_ctx: sdl_ctx,
            video_ctx,
            window,
            event_pump,
            event_queue: VecDeque::new(),
            guest_event_batch: 0,
            touch_down_delivery: HashMap::new(),
            #[cfg(target_os = "ios")]
            native_touch_bridge,
            scripted_taps,
            scripted_tap_file,
            scripted_tap_file_consumed: 0,
            scripted_tap_file_last_checked: scripted_start - Duration::from_secs(1),
            scripted_tap_file_releases: VecDeque::new(),
            last_polled: Instant::now() - Duration::from_secs(1),
            high_priority_event: None,
            enable_event_polling: true,
            #[cfg(target_os = "macos")]
            max_height,
            #[cfg(target_os = "macos")]
            viewport_y_offset: 0,
            fullscreen,
            scale_hack,
            internal_gl_ins: None,
            splash_image: launch_image,
            device_family,
            device_orientation,
            controller_ctx,
            controllers: Vec::new(),
            dpad_state: DpadState {
                left: false,
                right: false,
                up: false,
                down: false,
                active: false,
            },
            zenonia_keyboard_dpad_state: DpadState {
                left: false,
                right: false,
                up: false,
                down: false,
                active: false,
            },
            stick_active: false,
            _sensor_ctx: sensor_ctx,
            accelerometer,
            virtual_cursor_last: None,
            virtual_cursor_last_unsticky: None,
            virtual_accelerometer_last: None,
            on_main_stack: true,
        };

        // Set up OpenGL ES context used for splash screen and app UI rendering
        // (see src/frameworks/core_animation/composition.rs). OpenGL ES is used
        // because SDL2 won't let us use more than one graphics API in the same
        // window, and we also need OpenGL ES for the app's own rendering.
        let mut gl_ins = create_gles1_ctx_no_parent_stack(&mut window, options);
        {
            let gl_ctx = gl_ins.make_current(&mut window);
            log!("Driver info: {}", unsafe { gl_ctx.driver_description() });
        }
        window.internal_gl_ins = Some(gl_ins);

        if window.splash_image.is_some() {
            window.display_splash();
        }

        window
    }

    /// Poll for events from the OS. This needs to be done reasonably often
    /// (60Hz is probably fine) so that the host OS doesn't consider touchHLE
    /// to be unresponsive. Note that events are not returned by this function,
    /// since we often need to defer actually handling them.
    ///
    /// Since polling can be quite expensive, this function will skip it if it
    /// was called too recently.
    fn transform_input_coords(&self, input: Coords, independent_of_viewport: bool) -> Coords {
        let viewport = if independent_of_viewport {
            let (width, height) = size_for_orientation(
                self.device_family,
                self.device_orientation,
                NonZeroU32::new(1).unwrap(),
            );
            (0, 0, width, height)
        } else {
            self.viewport()
        };
        map_window_to_guest(
            input,
            viewport,
            self.rotation_matrix(),
            self.size_unrotated_unscaled(),
        )
    }

    pub fn poll_for_events(&mut self, options: &Options) {
        assert!(self.on_main_stack);
        let now = Instant::now();
        // poll roughly twice per frame to try to avoid missing frames sometimes
        if now.duration_since(self.last_polled) < Duration::from_secs_f64(1.0 / 120.0) {
            return;
        }
        self.last_polled = now;

        #[cfg(target_os = "ios")]
        if let Some(bridge) = &self.native_touch_bridge {
            let poll = bridge.poll;
            let report = bridge.report;
            let (drawable_width, drawable_height) = self.window.drawable_size();
            loop {
                let mut kind = 0_i32;
                let mut finger_id = 0_i64;
                let mut normalized_x = 0.0_f32;
                let mut normalized_y = 0.0_f32;
                let mut timestamp = 0.0_f64;
                let available = unsafe {
                    poll(
                        &mut kind,
                        &mut finger_id,
                        &mut normalized_x,
                        &mut normalized_y,
                        &mut timestamp,
                    )
                };
                if available == 0 {
                    break;
                }

                let normalized_x = normalized_x.clamp(0.0, 1.0);
                let normalized_y = normalized_y.clamp(0.0, 1.0);
                let coords = self.transform_input_coords(
                    (
                        normalized_x * drawable_width as f32,
                        normalized_y * drawable_height as f32,
                    ),
                    false,
                );
                if let Some(report) = report {
                    unsafe { report(normalized_x, normalized_y, coords.0, coords.1) };
                }
                let touches = HashMap::from([(FingerId::Touch(finger_id), coords)]);
                let event = match kind {
                    0 => Event::TouchesDown(touches),
                    1 => Event::TouchesMove(touches),
                    2 => Event::TouchesUp(touches),
                    _ => {
                        log!("Ignoring unknown native touch kind {kind} at {timestamp}.");
                        continue;
                    }
                };
                self.event_queue.push_back(event);
            }
        }

        if now.duration_since(self.scripted_tap_file_last_checked) >= Duration::from_millis(250) {
            self.scripted_tap_file_last_checked = now;
            if let Some(path) = &self.scripted_tap_file {
                if let Ok(contents) = fs::read_to_string(path) {
                    let lines: Vec<_> = contents.lines().collect();
                    if lines.len() < self.scripted_tap_file_consumed {
                        self.scripted_tap_file_consumed = 0;
                    }
                    for line in &lines[self.scripted_tap_file_consumed..] {
                        let mut parts = line.split(',');
                        let coords = parts
                            .next()
                            .and_then(|x| x.trim().parse::<f32>().ok())
                            .zip(parts.next().and_then(|y| y.trim().parse::<f32>().ok()));
                        let hold_ms = match parts.next() {
                            None => Some(100),
                            Some(ms) => ms.trim().parse::<u64>().ok(),
                        };
                        let coords = coords.zip(hold_ms).filter(|_| parts.next().is_none());
                        if let Some((coords, hold_ms)) = coords {
                            echo!("Scripted tap-file command queued at {:?}.", coords);
                            self.event_queue
                                .push_back(Event::TouchesDown(HashMap::from([(
                                    FingerId::Touch(1),
                                    coords,
                                )])));
                            let release = now + Duration::from_millis(hold_ms);
                            let index = self
                                .scripted_tap_file_releases
                                .partition_point(|(scheduled, _)| *scheduled <= release);
                            self.scripted_tap_file_releases.insert(index, (release, coords));
                        } else {
                            echo!("Ignoring invalid scripted tap-file command: {:?}.", line);
                        }
                    }
                    self.scripted_tap_file_consumed = lines.len();
                    // Test-only acknowledgement beside the command file. It
                    // distinguishes a bad hitbox from a starved host event
                    // loop without changing normal device behavior.
                    let _ = fs::write(
                        path.with_extension("consumed"),
                        self.scripted_tap_file_consumed.to_string(),
                    );
                }
            }
        }

        while self
            .scripted_tap_file_releases
            .front()
            .is_some_and(|(scheduled, _)| *scheduled <= now)
        {
            let (_, coords) = self.scripted_tap_file_releases.pop_front().unwrap();
            self.event_queue.push_back(Event::TouchesUp(HashMap::from([(
                FingerId::Touch(1),
                coords,
            )])));
        }

        while self
            .scripted_taps
            .front()
            .is_some_and(|(scheduled, _)| *scheduled <= now)
        {
            let (_, coords) = self.scripted_taps.pop_front().unwrap();
            echo!("Scripted native-test tap queued at {:?}.", coords);
            self.event_queue
                .push_back(Event::TouchesDown(HashMap::from([(
                    FingerId::VirtualCursor,
                    coords,
                )])));
            self.event_queue.push_back(Event::TouchesUp(HashMap::from([(
                FingerId::VirtualCursor,
                coords,
            )])));
        }

        fn transform_virt_accel_coords(window: &Window, (in_x, in_y): (i32, i32)) -> (f32, f32) {
            let (_, _, vw, vh) = window.viewport();
            let out_x = ((in_x as f32 / vw as f32) * 2.0 - 1.0).clamp(-1.0, 1.0);
            let out_y = ((in_y as f32 / vh as f32) * 2.0 - 1.0).clamp(-1.0, 1.0);
            (out_x, out_y)
        }
        fn translate_button(button: sdl2::controller::Button) -> Option<crate::options::Button> {
            match button {
                sdl2::controller::Button::DPadLeft => Some(crate::options::Button::DPadLeft),
                sdl2::controller::Button::DPadUp => Some(crate::options::Button::DPadUp),
                sdl2::controller::Button::DPadRight => Some(crate::options::Button::DPadRight),
                sdl2::controller::Button::DPadDown => Some(crate::options::Button::DPadDown),
                sdl2::controller::Button::Start => Some(crate::options::Button::Start),
                sdl2::controller::Button::A => Some(crate::options::Button::A),
                sdl2::controller::Button::B => Some(crate::options::Button::B),
                sdl2::controller::Button::X => Some(crate::options::Button::X),
                sdl2::controller::Button::Y => Some(crate::options::Button::Y),
                sdl2::controller::Button::LeftShoulder => {
                    Some(crate::options::Button::LeftShoulder)
                }
                _ => None,
            }
        }
        fn finger_absolute_coords(window: &Window, (x, y): (f32, f32)) -> (f32, f32) {
            let (screen_width, screen_height) = window.window.drawable_size();
            (screen_width as f32 * x, screen_height as f32 * y)
        }

        let mut controller_updated = false;
        // event_pump doesn't have a method to peek on events
        // so, we keep track of an unconsumed one from a previous loop iteration
        // FIXME: use peek_event() from even_subsystem
        let mut previous_event: Option<sdl2::event::Event> = None;
        while self.enable_event_polling {
            use sdl2::event::Event as E;
            let event = if let Some(e) = previous_event.take() {
                match e {
                    E::Unknown { .. } => (),
                    _ => log_dbg!("Consuming previous event: {:?}", e),
                }
                e
            } else if let Some(e) = self.event_pump.poll_event() {
                match e {
                    E::Unknown { .. } => (),
                    _ => log_dbg!("Consuming new event: {:?}", e),
                }
                e
            } else {
                break;
            };

            // Virtual accelerometer
            match event {
                E::MouseButtonDown {
                    x,
                    y,
                    mouse_btn: MouseButton::Right,
                    ..
                } => {
                    let (x, y) = transform_virt_accel_coords(self, (x, y));
                    self.virtual_accelerometer_last = Some((x, y, true));
                }
                E::MouseMotion {
                    x, y, mousestate, ..
                } if mousestate.right() => {
                    let (x, y) = transform_virt_accel_coords(self, (x, y));
                    self.virtual_accelerometer_last = Some((x, y, true));
                }
                E::MouseButtonUp {
                    x,
                    y,
                    mouse_btn: MouseButton::Right,
                    ..
                } => {
                    let (x, y) = transform_virt_accel_coords(self, (x, y));
                    self.virtual_accelerometer_last = Some((x, y, false));
                }
                _ => {}
            }

            let mut followup_event = None;
            let mapped_event = match event {
                E::Quit { .. } => Event::Quit,
                E::MouseButtonDown {
                    x,
                    y,
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    let coords = self.transform_input_coords((x as f32, y as f32), false);
                    log_dbg!("MouseButtonDown x {}, y {}, coords {:?}", x, y, coords);
                    Event::TouchesDown(HashMap::from([(FingerId::Mouse, coords)]))
                }
                E::MouseMotion {
                    x, y, mousestate, ..
                } if mousestate.left() => {
                    let coords = self.transform_input_coords((x as f32, y as f32), false);
                    log_dbg!("MouseMotion x {}, y {}, coords {:?}", x, y, coords);
                    Event::TouchesMove(HashMap::from([(FingerId::Mouse, coords)]))
                }
                E::MouseButtonUp {
                    x,
                    y,
                    mouse_btn: MouseButton::Left,
                    ..
                } => {
                    let coords = self.transform_input_coords((x as f32, y as f32), false);
                    log_dbg!("MouseButtonUp x {}, y {}, coords {:?}", x, y, coords);
                    Event::TouchesUp(HashMap::from([(FingerId::Mouse, coords)]))
                }
                E::ControllerDeviceAdded { which, .. } => {
                    self.controller_added(which);
                    continue;
                }
                E::ControllerDeviceRemoved { which, .. } => {
                    self.controller_removed(which);
                    continue;
                }
                // Note that accelerometer simulation with analog sticks is
                // handled with polling, rather than being event-based.
                E::ControllerButtonUp { button, .. } | E::ControllerButtonDown { button, .. } => {
                    controller_updated = true;
                    let Some(button) = translate_button(button) else {
                        continue;
                    };
                    // Called whenever a DPad direction is pressed or released
                    if (button == crate::options::Button::DPadLeft
                        || button == crate::options::Button::DPadUp
                        || button == crate::options::Button::DPadRight
                        || button == crate::options::Button::DPadDown)
                        && options.dpad_to_touch.is_some()
                    {
                        let Some((x, y, w, h)) = options.dpad_to_touch else {
                            unreachable!();
                        };

                        // Update held state
                        let pressed = matches!(event, E::ControllerButtonDown { .. });
                        match button {
                            crate::options::Button::DPadLeft => self.dpad_state.left = pressed,
                            crate::options::Button::DPadRight => self.dpad_state.right = pressed,
                            crate::options::Button::DPadUp => self.dpad_state.up = pressed,
                            crate::options::Button::DPadDown => self.dpad_state.down = pressed,
                            _ => unreachable!(),
                        }

                        // Compute center
                        let cx = x + w * 0.5;
                        let cy = y + h * 0.5;

                        // Compute combined delta
                        let mut dx = 0.0;
                        let mut dy = 0.0;

                        if self.dpad_state.left {
                            dx -= 0.5 * w;
                        }
                        if self.dpad_state.right {
                            dx += 0.5 * w;
                        }
                        if self.dpad_state.up {
                            dy -= 0.5 * h;
                        }
                        if self.dpad_state.down {
                            dy += 0.5 * h;
                        }

                        // Final coords: center + movement
                        let coords = self.transform_input_coords((cx + dx, cy + dy), true);

                        // Send TouchDown if any dpad is held, TouchUp if none
                        let any_held = self.dpad_state.left
                            || self.dpad_state.right
                            || self.dpad_state.up
                            || self.dpad_state.down;

                        if !self.dpad_state.active && any_held {
                            // New touch
                            self.dpad_state.active = true;
                            Event::TouchesDown(HashMap::from([(FingerId::DpadToTouch, coords)]))
                        } else if self.dpad_state.active && any_held {
                            // Move existing touch
                            Event::TouchesMove(HashMap::from([(FingerId::DpadToTouch, coords)]))
                        } else if self.dpad_state.active && !any_held {
                            // Release touch
                            self.dpad_state.active = false;
                            Event::TouchesUp(HashMap::from([(FingerId::DpadToTouch, coords)]))
                        } else {
                            continue;
                        }
                    } else {
                        let Some(&(x, y)) = options.button_to_touch.get(&button) else {
                            continue;
                        };
                        match event {
                            E::ControllerButtonUp { .. } => {
                                let coords = self.transform_input_coords((x, y), true);
                                Event::TouchesUp(HashMap::from([(
                                    FingerId::ButtonToTouch(button),
                                    coords,
                                )]))
                            }
                            E::ControllerButtonDown { .. } => {
                                let coords = self.transform_input_coords((x, y), true);
                                Event::TouchesDown(HashMap::from([(
                                    FingerId::ButtonToTouch(button),
                                    coords,
                                )]))
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                E::ControllerAxisMotion { axis, .. } => {
                    controller_updated = true;
                    let Some((x, y, w, h)) = options.stick_to_touch else {
                        continue;
                    };
                    if axis == sdl2::controller::Axis::LeftX
                        || axis == sdl2::controller::Axis::LeftY
                    {
                        let (stick_x, stick_y, _) = self.get_controller_stick(options, true);
                        let coords = self.transform_input_coords(
                            (
                                x + ((stick_x + 1.0) / 2.0) * w,
                                y + ((stick_y + 1.0) / 2.0) * h,
                            ),
                            true,
                        );
                        if stick_x.abs() < options.deadzone && stick_y.abs() < options.deadzone {
                            if !self.stick_active {
                                // Ignore deadzone events when stick is inactive
                                continue;
                            } else {
                                // Release touch when stick returns to deadzone
                                self.stick_active = false;
                                Event::TouchesUp(HashMap::from([(FingerId::StickToTouch, coords)]))
                            }
                        } else if !self.stick_active {
                            // New touch
                            self.stick_active = true;
                            Event::TouchesDown(HashMap::from([(FingerId::StickToTouch, coords)]))
                        } else {
                            // Move existing touch
                            Event::TouchesMove(HashMap::from([(FingerId::StickToTouch, coords)]))
                        }
                    } else {
                        continue;
                    }
                }
                E::AppWillEnterBackground { .. } => {
                    #[cfg(target_os = "ios")]
                    {
                        log!("Ignoring host app-will-resign-active event; iOS manages suspension.");
                        continue;
                    }
                    if env::var_os("TOUCHHLE_NATIVE_TEST_BACKGROUND").is_some() {
                        echo!("Ignoring app background event for native compatibility test.");
                        continue;
                    }
                    log!("Received app-will-resign-active event.");
                    assert!(self.high_priority_event.is_none());
                    self.high_priority_event = Some(Event::AppWillResignActive);
                    // For some reason, if we don't pause event polling, we will
                    // never finish handling the event.
                    // TODO: Add a mechanism for re-enabling polling, if at some
                    // point we support returning touchHLE to the foreground.
                    self.enable_event_polling = false;
                    continue;
                }
                E::AppTerminating { .. } => {
                    log!("Received app-will-terminate event.");
                    assert!(self.high_priority_event.is_none());
                    self.high_priority_event = Some(Event::AppWillTerminate);
                    self.enable_event_polling = false;
                    continue;
                }
                E::FingerUp {
                    timestamp,
                    finger_id,
                    x,
                    y,
                    ..
                }
                | E::FingerMotion {
                    timestamp,
                    finger_id,
                    x,
                    y,
                    ..
                }
                | E::FingerDown {
                    timestamp,
                    finger_id,
                    x,
                    y,
                    ..
                } => {
                    #[cfg(target_os = "ios")]
                    if self.native_touch_bridge.is_some() {
                        // The overlay is tied to the compositor's real UIKit
                        // bounds. SDL's parallel normalized event would be a
                        // duplicate and can use stale post-relayout geometry.
                        continue;
                    }
                    log_dbg!("Starting multi-touch for {:?}", event);
                    // To implement multi-touch we accumulate here same touch
                    // events at the same timestamp. This is consistent with
                    // UIKit, but could be broken if events come out of order.
                    // (in worst case we separate multi-touches in several ones)
                    // TODO: handle out of order touches
                    let curr_timestamp = timestamp;
                    let abs_coords = finger_absolute_coords(self, (x, y));
                    let coords = self.transform_input_coords(abs_coords, false);
                    log_dbg!("Finger event x {}, y {}, coords {:?}", x, y, coords);
                    let mut map = HashMap::from([(FingerId::Touch(finger_id), coords)]);
                    while let Some(next) = self.event_pump.poll_event() {
                        match next {
                            E::Unknown { .. } => (),
                            _ => log_dbg!("Next possible multi-touch event: {:?}", next),
                        }
                        match next {
                            E::FingerUp {
                                timestamp,
                                finger_id,
                                x,
                                y,
                                ..
                            }
                            | E::FingerMotion {
                                timestamp,
                                finger_id,
                                x,
                                y,
                                ..
                            }
                            | E::FingerDown {
                                timestamp,
                                finger_id,
                                x,
                                y,
                                ..
                            } if timestamp == curr_timestamp && next.is_same_kind_as(&event) => {
                                let abs_coords = finger_absolute_coords(self, (x, y));
                                let coords = self.transform_input_coords(abs_coords, false);
                                map.insert(FingerId::Touch(finger_id), coords);
                            }
                            E::MultiGesture { timestamp, .. } if timestamp == curr_timestamp => {
                                // TODO: handle gestures
                                continue;
                            }
                            _ => {
                                // event_pump doesn't have a method to peek on
                                // events, so we keep track of an unconsumed
                                // one from a previous loop iteration
                                assert!(previous_event.is_none());
                                previous_event = Some(next);
                                break;
                            }
                        }
                    }
                    log_dbg!("Finishing multi-touch for {:?} with {:?}", event, map);
                    match event {
                        E::FingerUp { .. } => Event::TouchesUp(map),
                        E::FingerMotion { .. } => Event::TouchesMove(map),
                        E::FingerDown { .. } => Event::TouchesDown(map),
                        _ => unreachable!(),
                    }
                }
                E::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::F11),
                    repeat: false,
                    ..
                } => {
                    // Some macOS automation paths deliver mouse-down to SDL
                    // without the matching mouse-up. F11 completes that tap at
                    // the current cursor position so menu controls do not stay
                    // visually pressed forever.
                    let mouse = self.event_pump.mouse_state();
                    let coords =
                        self.transform_input_coords((mouse.x() as f32, mouse.y() as f32), false);
                    echo!("F11 synthetic tap queued at {:?}.", coords);
                    followup_event = Some(Event::TouchesUp(HashMap::from([(
                        FingerId::VirtualCursor,
                        coords,
                    )])));
                    Event::TouchesDown(HashMap::from([(FingerId::VirtualCursor, coords)]))
                }
                E::KeyDown {
                    keycode: Some(keycode),
                    repeat: false,
                    ..
                }
                | E::KeyUp {
                    keycode: Some(keycode),
                    repeat: false,
                    ..
                } if options.zenonia_keyboard_controls
                    && zenonia_keyboard_action(keycode).is_some() =>
                {
                    let action = zenonia_keyboard_action(keycode).unwrap();
                    let pressed = matches!(event, E::KeyDown { .. });
                    match action {
                        ZenoniaKeyboardAction::MoveLeft
                        | ZenoniaKeyboardAction::MoveUp
                        | ZenoniaKeyboardAction::MoveRight
                        | ZenoniaKeyboardAction::MoveDown => {
                            let state = &mut self.zenonia_keyboard_dpad_state;
                            match action {
                                ZenoniaKeyboardAction::MoveLeft => state.left = pressed,
                                ZenoniaKeyboardAction::MoveUp => state.up = pressed,
                                ZenoniaKeyboardAction::MoveRight => state.right = pressed,
                                ZenoniaKeyboardAction::MoveDown => state.down = pressed,
                                _ => unreachable!(),
                            }
                            let dx = state.right as i8 - state.left as i8;
                            let dy = state.down as i8 - state.up as i8;
                            let any_held = dx != 0 || dy != 0;
                            let coords = (72.0 + dx as f32 * 36.0, 244.0 + dy as f32 * 36.0);
                            echo!(
                                "Zenonia keyboard {:?} {} at {:?}.",
                                action,
                                if pressed { "pressed" } else { "released" },
                                coords
                            );
                            if !state.active && any_held {
                                state.active = true;
                                Event::TouchesDown(HashMap::from([(
                                    FingerId::ZenoniaKeyboard(14),
                                    coords,
                                )]))
                            } else if state.active && any_held {
                                Event::TouchesMove(HashMap::from([(
                                    FingerId::ZenoniaKeyboard(14),
                                    coords,
                                )]))
                            } else if state.active {
                                state.active = false;
                                Event::TouchesUp(HashMap::from([(
                                    FingerId::ZenoniaKeyboard(14),
                                    coords,
                                )]))
                            } else {
                                continue;
                            }
                        }
                        _ => {
                            let finger = FingerId::ZenoniaKeyboard(zenonia_action_id(action));
                            let coords = zenonia_action_coords(action);
                            echo!(
                                "Zenonia keyboard {:?} {} at {:?}.",
                                action,
                                if pressed { "pressed" } else { "released" },
                                coords
                            );
                            if pressed {
                                Event::TouchesDown(HashMap::from([(finger, coords)]))
                            } else {
                                Event::TouchesUp(HashMap::from([(finger, coords)]))
                            }
                        }
                    }
                }
                E::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::F12),
                    ..
                } => {
                    // Log this so you can tell when touchHLE has received
                    // the event but it's stuck in the queue.
                    echo!("F12 pressed, EnterDebugger event queued.");
                    Event::EnterDebugger
                }
                E::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::Backspace),
                    ..
                } => {
                    log_dbg!("SDL TextInput Backspace");
                    Event::TextInput(TextInputEvent::Backspace)
                }
                E::KeyDown {
                    keycode: Some(sdl2::keyboard::Keycode::Return),
                    ..
                } => {
                    log_dbg!("SDL TextInput Return");
                    Event::TextInput(TextInputEvent::Return)
                }
                E::TextInput { text, .. } => {
                    log_dbg!("SDL TextInput {}", text);
                    Event::TextInput(TextInputEvent::Text(text))
                }
                _ => continue,
            };
            self.event_queue.push_back(mapped_event);
            if let Some(event) = followup_event {
                self.event_queue.push_back(event);
            }
        }

        if controller_updated {
            let (new_x, new_y, pressed, pressed_changed, moved) =
                self.update_virtual_cursor(options);
            self.event_queue
                .push_back(match (pressed, pressed_changed, moved) {
                    (true, true, _) => {
                        let coords = self.transform_input_coords((new_x, new_y), false);
                        Event::TouchesDown(HashMap::from([(FingerId::VirtualCursor, coords)]))
                    }
                    (false, true, _) => {
                        let coords = self.transform_input_coords((new_x, new_y), false);
                        Event::TouchesUp(HashMap::from([(FingerId::VirtualCursor, coords)]))
                    }
                    (true, _, true) => {
                        let coords = self.transform_input_coords((new_x, new_y), false);
                        Event::TouchesMove(HashMap::from([(FingerId::VirtualCursor, coords)]))
                    }
                    _ => return,
                });
        }
    }

    /// Mark the beginning of one UIKit/run-loop input delivery pass.
    pub fn begin_guest_event_batch(&mut self) {
        self.guest_event_batch = self.guest_event_batch.wrapping_add(1);
    }

    /// Pop an event from the queue (in FIFO order, except for high priority
    /// events). A touch-up is held until the guest has had both a distinct
    /// run-loop pass and at least 50 ms to observe the preceding touch-down.
    pub fn pop_event(&mut self) -> Option<Event> {
        if let Some(event) = self.high_priority_event.take() {
            return Some(event);
        }

        let should_defer_touch_up = match self.event_queue.front() {
            Some(Event::TouchesUp(touches)) => touches.keys().any(|finger| {
                self.touch_down_delivery
                    .get(finger)
                    .is_some_and(|delivery| {
                        !touch_up_is_due(self.guest_event_batch, Instant::now(), *delivery)
                    })
            }),
            _ => false,
        };
        if should_defer_touch_up {
            return None;
        }

        let event = self.event_queue.pop_front()?;
        match &event {
            Event::TouchesDown(touches) => {
                let delivered_at = Instant::now();
                for finger in touches.keys() {
                    self.touch_down_delivery
                        .insert(*finger, (self.guest_event_batch, delivered_at));
                }
            }
            Event::TouchesUp(touches) => {
                for finger in touches.keys() {
                    self.touch_down_delivery.remove(finger);
                }
            }
            _ => {}
        }
        Some(event)
    }

    /// Return the next time a deliberately deferred touch-up should wake the
    /// guest run loop. Without this deadline, a quick native tap can deliver
    /// its touch-down, leave its touch-up at the front of the queue, and then
    /// sleep forever when the app has no unrelated timer pending.
    pub fn next_deferred_touch_due(&self) -> Option<Instant> {
        let Some(Event::TouchesUp(touches)) = self.event_queue.front() else {
            return None;
        };
        let now = Instant::now();
        touches
            .keys()
            .filter_map(|finger| self.touch_down_delivery.get(finger))
            .map(|(down_batch, down_at)| {
                let time_due = *down_at + MINIMUM_GUEST_TOUCH_HOLD;
                if *down_batch == self.guest_event_batch && time_due < now {
                    // A separate guest event batch is also required. Waking
                    // immediately starts that batch without adding more delay.
                    now
                } else {
                    time_due
                }
            })
            .max()
    }

    fn controller_added(&mut self, joystick_idx: u32) {
        let Ok(controller) = self.controller_ctx.open(joystick_idx) else {
            log!("Warning: A new controller was connected, but it couldn't be accessed!");
            return;
        };

        let controller_name = controller.name();
        if env::consts::OS == "android" && controller_name.starts_with("uinput-") {
            log!("ignoring fingerprint device: {}", controller_name);
            return;
        }
        log!(
            "New controller connected: {}. Left stick = device tilt. Right stick = touch input (press the stick or shoulder button to tap/hold).",
            controller_name
        );
        self.controllers.push(controller);
    }
    fn controller_removed(&mut self, instance_id: u32) {
        let Some(idx) = self
            .controllers
            .iter()
            .position(|controller| controller.instance_id() == instance_id)
        else {
            return;
        };
        let controller = self.controllers.remove(idx);
        log!("Warning: Controller disconnected: {}", controller.name());
    }
    pub fn print_accelerometer_notice(&self, options: &Options) {
        log!("This app uses the accelerometer.");

        if !self.controllers.is_empty() && options.analog_stick_tilt_controls {
            log!("Your connected controller's left analog stick will be used for accelerometer simulation.");
            if self.accelerometer.is_some() {
                log!("Disconnect the controller if you want to use your device's accelerometer.");
            }
        } else if self.accelerometer.is_some() {
            log!("Your device's accelerometer will be used for accelerometer simulation.");
            if options.analog_stick_tilt_controls {
                log!("Connect a controller if you would prefer to use an analog stick.");
            }
        } else if self.controllers.is_empty() && options.analog_stick_tilt_controls {
            log!("Connect a controller to get accelerometer simulation.");
        }

        if self.accelerometer.is_none() {
            log!(
                "You can {}hold right click and move the cursor to simulate the accelerometer.",
                if options.analog_stick_tilt_controls {
                    "also "
                } else {
                    ""
                }
            );
        }
    }

    /// Get the real or simulated accelerometer output.
    /// See also [crate::frameworks::uikit::ui_accelerometer].
    pub fn get_acceleration(&self, options: &Options) -> (f32, f32, f32) {
        if self.controllers.is_empty() || !options.analog_stick_tilt_controls {
            if let Some(ref accelerometer) = self.accelerometer {
                let data = accelerometer.get_data().unwrap();
                let sdl2::sensor::SensorData::Accel(data) = data else {
                    panic!();
                };
                let [x, y, z] = data;
                // UIAcceleration reports acceleration towards gravity, but SDL2
                // reports acceleration away from gravity.
                let (x, y, z) = (-x, -y, -z);
                // UIAcceleration reports acceleration in units of g-force, but
                // SDL2 reports acceleration in units of m/s^2.
                let gravity: f32 = 9.80665; // SDL_STANDARD_GRAVITY
                let (x, y, z) = (x / gravity, y / gravity, z / gravity);
                return (x, y, z);
            }
        }

        let (x, y) = if self
            .virtual_accelerometer_last
            .is_some_and(|(_x, _y, right_click_hold)| right_click_hold)
        {
            self.virtual_accelerometer_last
                .map(|(x, y, _right_click_hold)| (x, y))
                .unwrap()
        } else {
            // Get left analog stick input. The range is [-1, 1] on each axis.
            let (x, y, _) = self.get_controller_stick(options, true);
            (x, y)
        };

        // Correct for window rotation
        let [x, y] = self.rotation_matrix().inverse().unwrap().transform([x, y]);
        let (x, y) = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)); // just in case

        // Let's simulate tilting the device based on the analog stick inputs.
        //
        // If an iPhone is lying flat on its back, level with the ground, and it
        // is on Earth, the accelerometer will report approximately (0, 0, -1).
        // The acceleration x and y axes are aligned with the screen's x and y
        // axes. +x points to the right of the screen, +y points to the top of
        // the screen, and +z points away from the screen. In the example
        // scenario, the z axis is parallel to gravity.

        let gravity: [f32; 3] = [0.0, 0.0, -1.0];

        let neutral_x = options.x_tilt_offset.to_radians();
        let neutral_y = options.y_tilt_offset.to_radians();
        let x_rotation_range = options.x_tilt_range.to_radians() / 2.0;
        let y_rotation_range = options.y_tilt_range.to_radians() / 2.0;
        // (x, y) are swapped because the controller Y axis usually corresponds
        // to forward/backward movement, but rotating about the Y axis means
        // tilting the device left/right.
        let x_rotation = neutral_x - x_rotation_range * y;
        let y_rotation = neutral_y - y_rotation_range * x;
        let matrix =
            Matrix::<3>::y_rotation(y_rotation).multiply(&Matrix::<3>::x_rotation(x_rotation));
        let [x, y, z] = matrix.transform(gravity);

        (x, y, z)
    }

    /// For use when redrawing the screen: Get the cached on-screen position and
    /// press state of the analog stick-controlled virtual cursor, if it is
    /// visible.
    pub fn virtual_cursor_visible_at(&self) -> Option<(f32, f32, bool)> {
        let (x, y, pressed, visible) = self.virtual_cursor_last?;
        if visible {
            // When stickyness is in use, the visual cursor movement appears
            // uncomfortably choppy. Showing the un-sticky position is a bit
            // misleading but it *feels* better, and it is documented.
            if let Some((x_unsticky, y_unsticky, _time)) = self.virtual_cursor_last_unsticky {
                Some((x_unsticky, y_unsticky, pressed))
            } else {
                Some((x, y, pressed))
            }
        } else {
            None
        }
    }

    /// Update the virtual cursor's position, click state and visibility, then
    /// return the new position, pressed state, whether the press state changed
    /// and whether the cursor moved.
    fn update_virtual_cursor(&mut self, options: &Options) -> (f32, f32, bool, bool, bool) {
        // Get right analog stick input. The range is [-1, 1] on each axis.
        let (x, y, pressed) = self.get_controller_stick(options, false);

        // The cursor is intended to only show up once you move the analog stick
        // out of its deadzone, or while the button is held.
        let visible = pressed || x != 0.0 || y != 0.0;

        // Though the analog stick output fits within a square, its actual range
        // is usually a circle enclosed by the square. So we need to cut out the
        // rectangular shape of the screen from that circle within the square.
        let (vx, vy, vw, vh) = self.viewport();
        let (vx, vy, vw, vh) = (vx as f32, vy as f32, vw as f32, vh as f32);

        let (x, y) = {
            // Use Pythagoras's theorem to find the largest size the rectangle
            // can have within the circle.
            let ratio = vw / vh;
            let rect_height = (ratio * ratio + 1.0).powf(-0.5);
            let rect_width = ratio * rect_height;

            let x_abs = x.abs().min(rect_width) / rect_width;
            let y_abs = y.abs().min(rect_height) / rect_height;
            (x_abs.copysign(x), y_abs.copysign(y))
        };

        // Convert to on-screen window co-ordinates
        let x = (x / 2.0 + 0.5) * vw + vx;
        let y = (y / 2.0 + 0.5) * vh + vy;

        let (old_x, old_y, old_pressed, _old_visible) =
            self.virtual_cursor_last.unwrap_or_default();

        let (x, y) = if let Some((smoothing_strength, sticky_radius)) =
            options.stabilize_virtual_cursor
        {
            let new_time = Instant::now();

            let (old_x_unsticky, old_y_unsticky, old_time) = self
                .virtual_cursor_last_unsticky
                .unwrap_or((0.0, 0.0, new_time));

            let delta_t = new_time.saturating_duration_since(old_time).as_secs_f32();

            // Apply a feedback-based smoothing with exponential decay, to try
            // to dampen shakiness in the stick movement.

            let smooth = |old: f32, new: f32| -> f32 {
                if smoothing_strength != 0.0 {
                    let lerp_factor = 1.0 - (0.5_f32).powf(delta_t * (1.0 / smoothing_strength));
                    old + (new - old) * lerp_factor
                } else {
                    new
                }
            };

            let new_x_unsticky = smooth(old_x_unsticky, x);
            let new_y_unsticky = smooth(old_y_unsticky, y);

            self.virtual_cursor_last_unsticky = Some((new_x_unsticky, new_y_unsticky, new_time));

            // Make the reported position "sticky" within a certain radius, i.e.
            // if the new position's distance from the old one is within the
            // radius, report no change in position.

            if (new_x_unsticky - old_x).hypot(new_y_unsticky - old_y) < sticky_radius {
                (old_x, old_y)
            } else {
                (new_x_unsticky, new_y_unsticky)
            }
        } else {
            (x, y)
        };

        self.virtual_cursor_last = Some((x, y, pressed, visible));

        (
            x,
            y,
            pressed,
            pressed != old_pressed,
            x != old_x || y != old_y,
        )
    }

    /// Get the summed X and Y positions and button state of the left or right
    /// analog stick of the game controllers. Each axis value is in the range
    /// [-1, 1].
    fn get_controller_stick(&self, options: &Options, left: bool) -> (f32, f32, bool) {
        fn convert_axis(axis: i16, deadzone: f32) -> f32 {
            assert!(deadzone >= 0.0);
            let axis = ((axis as f32) / (i16::MAX as f32)).clamp(-1.0, 1.0);
            let abs_axis = (axis.abs().max(deadzone) - deadzone) / (1.0 - deadzone);
            abs_axis.copysign(axis)
        }

        let (mut x, mut y) = (0.0, 0.0);
        let mut pressed = false;
        for controller in &self.controllers {
            use sdl2::controller::{Axis, Button};
            let (x_axis, y_axis, button1, button2) = if left {
                (
                    Axis::LeftX,
                    Axis::LeftY,
                    Button::LeftStick,
                    Button::LeftShoulder,
                )
            } else {
                (
                    Axis::RightX,
                    Axis::RightY,
                    Button::RightStick,
                    Button::RightShoulder,
                )
            };
            x += convert_axis(controller.axis(x_axis), options.deadzone);
            y += convert_axis(controller.axis(y_axis), options.deadzone);
            pressed |= controller.button(button1);
            pressed |= controller.button(button2);
        }
        let (x, y) = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));

        (x, y, pressed)
    }

    pub fn create_gl_context(&self, version: GLVersion) -> Result<GLContext, String> {
        let attr = self.video_ctx.gl_attr();
        match version {
            GLVersion::GLES11 => {
                attr.set_context_version(1, 1);
                attr.set_context_profile(sdl2::video::GLProfile::GLES);
            }
            GLVersion::GL21Compat => {
                attr.set_context_version(2, 1);
                attr.set_context_profile(sdl2::video::GLProfile::Compatibility);
            }
        }

        let gl_ctx = self.window.gl_create_context()?;

        Ok(GLContext(gl_ctx))
    }

    pub fn gl_get_proc_address(&self, procname: &str) -> *const std::ffi::c_void {
        // For some reason, rust-sdl2 uses *const (), but () is not meant to be
        // used for void pointees (just void results), so let's fix that.
        self.video_ctx.gl_get_proc_address(procname) as *const _
    }

    pub fn set_share_with_current_context(&self, value: bool) {
        self.video_ctx
            .gl_attr()
            .set_share_with_current_context(value)
    }

    pub unsafe fn make_gl_context_current(&self, gl_ctx: &GLContext) {
        self.window.gl_make_current(&gl_ctx.0).unwrap();
    }

    /// Make the internal OpenGL ES context (for splash screen and UI rendering)
    /// current.
    #[must_use]
    pub fn make_internal_gl_ctx_current<'win>(&'win mut self) -> Box<dyn GLES + 'win> {
        // The invariant is held up here - since the instance we return is
        // bound to the lifetime of window, it can't outlive the internal GL
        // context and can't outlive the window.
        let gl_ins = unsafe {
            self.internal_gl_ins
                .as_mut()
                .unwrap()
                .make_current_unchecked_for_window(
                    &mut |gl_ctx| self.window.gl_make_current(&gl_ctx.0).unwrap(),
                    &mut |s| self.video_ctx.gl_get_proc_address(s) as *const _,
                )
        };
        gl_ins
    }

    fn display_splash(&mut self) {
        assert!(self.splash_image.is_some());

        // OpenGL ES expects bottom-to-top row order for image data, but our
        // image data will be top-to-bottom. A reflection transform compensates.
        let matrix = self.rotation_matrix().multiply(&Matrix::y_flip());
        let (vx, vy, vw, vh) = self.viewport();
        let viewport = (vx, vy + self.viewport_y_offset(), vw, vh);

        let image = self.splash_image.as_ref().unwrap();

        unsafe {
            let mut gl_ctx = self
                .internal_gl_ins
                .as_mut()
                .unwrap()
                .make_current_unchecked_for_window(
                    &mut |gl_ctx| self.window.gl_make_current(&gl_ctx.0).unwrap(),
                    &mut |s| self.video_ctx.gl_get_proc_address(s) as *const _,
                );

            use crate::gles::gles11_raw as gles11; // constants only

            let mut texture = 0;
            gl_ctx.GenTextures(1, &mut texture);
            gl_ctx.BindTexture(gles11::TEXTURE_2D, texture);
            let (width, height) = image.dimensions();
            gl_ctx.TexImage2D(
                gles11::TEXTURE_2D,
                0,
                gles11::RGBA as _,
                width as _,
                height as _,
                0,
                gles11::RGBA,
                gles11::UNSIGNED_BYTE,
                image.pixels().as_ptr() as *const _,
            );
            gl_ctx.TexParameteri(
                gles11::TEXTURE_2D,
                gles11::TEXTURE_MIN_FILTER,
                gles11::LINEAR as _,
            );
            gl_ctx.TexParameteri(
                gles11::TEXTURE_2D,
                gles11::TEXTURE_MAG_FILTER,
                gles11::LINEAR as _,
            );

            present_frame(
                gl_ctx.as_mut(),
                viewport,
                matrix,
                /* virtual_cursor_visible_at: */ None,
            );

            gl_ctx.DeleteTextures(1, &texture);
        };

        self.window.gl_swap_window();

        // hold onto GL context so the image doesn't disappear, and hold
        // onto image so we can rotate later if necessary
    }

    /// Swap front-buffer and back-buffer so the result of OpenGL rendering is
    /// presented.
    pub fn swap_window(&self) {
        #[cfg(target_os = "ios")]
        unsafe {
            UIKit_GL_PresentCurrentDrawable();
        }
        #[cfg(not(target_os = "ios"))]
        self.window.gl_swap_window();
    }

    /// Consider the emulated device to be rotated to a particular orientation.
    ///
    /// On a PC or laptop, this will make the window be rotated so the app
    /// content appears upright. On a mobile device, this might do something
    /// else, because the user can physically rotate the screen.
    pub fn rotate_device(&mut self, new_orientation: DeviceOrientation) {
        assert!(self.on_main_stack);
        if new_orientation == self.device_orientation {
            return;
        }

        #[cfg(target_os = "ios")]
        {
            log!(
                "Ignoring guest rotation request {:?}; the native iOS host is locked to {:?}.",
                new_orientation,
                self.device_orientation
            );
            return;
        }

        #[cfg(not(target_os = "ios"))]
        {
            if !self.fullscreen && !Self::rotatable_fullscreen() {
                let (width, height) = if Self::rotatable_fullscreen() {
                    set_sdl2_orientation(new_orientation);
                    rotate_fullscreen_size(new_orientation, self.window.size())
                } else {
                    size_for_orientation(self.device_family, new_orientation, self.scale_hack)
                };

                // macOS quirk: when resizing the window, the new framebuffer's size
                // is apparently max(new_size, old_size) in each dimension, but the
                // viewport is positioned wrong on the y axis for some reason, so we
                // need to apply an offset.
                // Recreating the OpenGL context was an alternative workaround, but
                // that apparently stops other OpenGL contexts drawing to the
                // framebuffer!
                #[cfg(target_os = "macos")]
                {
                    let (_old_width, old_height) = self.window.size();
                    self.max_height = self.max_height.max(old_height).max(height);
                    self.viewport_y_offset = self.max_height - height;
                }

                self.window.set_size(width, height).unwrap();
            }

            if Self::rotatable_fullscreen() {
                set_sdl2_orientation(new_orientation);
                // Hack: from reading SDL2's source code, it seems that SDL2 will
                // only re-do the orientation when changing whether a window is
                // "resizeable" (can be rotated). You can't set the resizeable state
                // on a fullscreen window, so it must be temporarily stop being
                // fulscreen.
                // Apparently, doing this does result in resizing the window.
                self.window
                    .set_fullscreen(sdl2::video::FullscreenType::Off)
                    .unwrap();
                unsafe {
                    let window_raw = self.window.raw();
                    sdl2_sys::SDL_SetWindowResizable(window_raw, sdl2_sys::SDL_bool::SDL_FALSE);
                    sdl2_sys::SDL_SetWindowResizable(window_raw, sdl2_sys::SDL_bool::SDL_TRUE);
                }
                self.window
                    .set_fullscreen(sdl2::video::FullscreenType::True)
                    .unwrap();
            }

            self.device_orientation = new_orientation;

            if self.splash_image.is_some() {
                self.display_splash();
            }
        }
    }

    pub fn device_family(&self) -> DeviceFamily {
        self.device_family
    }

    /// Returns the current device orientation
    pub fn current_rotation(&self) -> DeviceOrientation {
        self.device_orientation
    }

    /// Get the size in pixels of the window without rotation or scaling.
    ///
    /// The aspect ratio, scale and orientation reflect the guest app's view of
    /// the world.
    pub fn size_unrotated_unscaled(&self) -> (u32, u32) {
        size_for_orientation(
            self.device_family,
            DeviceOrientation::Portrait,
            NonZeroU32::new(1).unwrap(),
        )
    }

    /// Get the region of the on-screen window (x, y, width, height) used to
    /// display the app content.
    ///
    /// The aspect ratio of this region always reflects the guest app's view of
    /// the world, but the scale and orientation might not.
    pub fn viewport(&self) -> (u32, u32, u32, u32) {
        let (app_width, app_height) =
            size_for_orientation(self.device_family, self.device_orientation, self.scale_hack);
        if !self.fullscreen && !Self::rotatable_fullscreen() {
            return (0, 0, app_width, app_height);
        }

        let (screen_width, screen_height) = self.window.drawable_size();

        let app_aspect = app_width as f32 / app_height as f32;
        let screen_aspect = screen_width as f32 / screen_height as f32;
        let (scaled_width, scaled_height) = if app_aspect < screen_aspect {
            (
                (screen_height as f32 * app_aspect).round() as u32,
                screen_height,
            )
        } else {
            (
                screen_width,
                (screen_width as f32 / app_aspect).round() as u32,
            )
        };
        let x = (screen_width - scaled_width) / 2;
        let y = (screen_height - scaled_height) / 2;
        (x, y, scaled_width, scaled_height)
    }

    /// Region used for the final EAGL presentation. Zenonia's ultrawide guest
    /// surface already matches the host aspect ratio, while input intentionally
    /// continues to use the centered original 3:2 HUD rectangle.
    pub fn presentation_viewport(&self) -> (u32, u32, u32, u32) {
        #[cfg(target_os = "ios")]
        {
            if std::env::var_os("TOUCHHLE_ZENONIA_ULTRAWIDE").is_some() {
                let (width, height) = self.window.drawable_size();
                return (0, 0, width, height);
            }
        }
        self.viewport()
    }

    pub fn host_drawable_size(&self) -> (u32, u32) {
        self.window.drawable_size()
    }

    /// Special offset to add to y co-ordinates, only when drawing to screen.
    pub fn viewport_y_offset(&self) -> u32 {
        #[cfg(target_os = "macos")]
        return self.viewport_y_offset;
        #[cfg(not(target_os = "macos"))]
        return 0;
    }

    /// Transformation matrix for transforming between the window's co-ordinate
    /// space and the app's original co-ordinate space when rotation is in use
    /// (see [Self::rotate_device]). This returns a matrix appropriate for
    /// rotating texture co-ordinates to display the image in the window; when
    /// rotating input co-ordinates, invert the matrix.
    pub fn rotation_matrix(&self) -> Matrix<2> {
        match self.device_orientation {
            DeviceOrientation::Portrait => Matrix::identity(),
            DeviceOrientation::PortraitUpsideDown => Matrix::z_rotation(PI),
            DeviceOrientation::LandscapeLeft => Matrix::z_rotation(-FRAC_PI_2),
            DeviceOrientation::LandscapeRight => Matrix::z_rotation(FRAC_PI_2),
        }
    }

    pub fn is_screen_saver_enabled(&self) -> bool {
        self.video_ctx.is_screen_saver_enabled()
    }
    pub fn set_screen_saver_enabled(&mut self, enabled: bool) {
        assert!(self.on_main_stack);
        match enabled {
            true => self.video_ctx.enable_screen_saver(),
            false => self.video_ctx.disable_screen_saver(),
        }
    }

    pub fn start_text_input(&self) {
        assert!(self.on_main_stack);
        unsafe {
            sdl2_sys::SDL_StartTextInput();
        }
    }
    pub fn stop_text_input(&self) {
        assert!(self.on_main_stack);
        unsafe {
            sdl2_sys::SDL_StopTextInput();
        }
    }

    pub fn on_main_stack(&self) -> bool {
        self.on_main_stack
    }
}

pub fn open_url(env: &mut Environment, url: &str) -> Result<(), String> {
    env.on_parent_stack_in_coroutine(|_, _| sdl2::url::open_url(url).map_err(|e| e.to_string()))
}

/// Show an SDL messagebox for an error (typically after a panic).
///
/// The window argument allows for passing in the parent window for the
/// messagebox, which is not required but should be done if possible.
pub fn show_error_messagebox(window: Option<&Window>, error_message: &str) {
    assert!(window.is_none_or(|win| win.on_main_stack));
    use sdl2::messagebox;
    let mbox = [
        messagebox::ButtonData {
            flags: messagebox::MessageBoxButtonFlag::NOTHING,
            button_id: 0,
            text: "Open touchHLE directory",
        },
        messagebox::ButtonData {
            flags: messagebox::MessageBoxButtonFlag::NOTHING,
            button_id: 1,
            text: "Close",
        },
    ];

    let Ok(clicked_button) = messagebox::show_message_box(
        messagebox::MessageBoxFlag::ERROR,
        &mbox,
        "touchHLE crashed!",
        &format!("touchHLE crashed with the following error: {error_message}"),
        window.map(|win| &win.window),
        None,
    ) else {
        panic!("Failed to show message box!");
    };

    match clicked_button {
        messagebox::ClickedButton::CloseButton => {}
        messagebox::ClickedButton::CustomButton(button) => {
            match button.button_id {
                // Open data directory (contains log file on android)
                0 => match crate::paths::url_for_opening_user_data_dir() {
                    Ok(url) => {
                        if let Err(e) = sdl2::url::open_url(&url).map_err(|e| e.to_string()) {
                            echo!("Couldn't open file manager at {:?}: {}", url, e);
                        } else {
                            echo!("Opened file manager at {:?}, exiting.", url);
                        }
                    }
                    Err(e) => echo!("Couldn't open file manager: {}", e),
                },
                // Close
                1 => {}
                _ => unreachable!(),
            }
        }
    }
}

/// Get current battery state from SDL2.
///
/// Returns:
/// - pct: i32 - percentage of battery remaining.
/// - status: [BatteryState] - the current status of the battery
///   (unplugged, charging, full, etc.)
pub fn get_battery_status() -> (i32, BatteryState) {
    let mut pct = 0;
    // Unfortunately, Rust-SDL2 does not expose this function yet.
    // iPhoneOS does not measure the battery in seconds remaining,
    // so we discard this argument.
    let status = unsafe { sdl2_sys::SDL_GetPowerInfo(null_mut(), &mut pct) };
    (
        pct,
        match status {
            SDL_PowerState::SDL_POWERSTATE_UNKNOWN => BatteryState::Unknown,
            SDL_PowerState::SDL_POWERSTATE_ON_BATTERY => BatteryState::OnBattery,
            SDL_PowerState::SDL_POWERSTATE_NO_BATTERY => BatteryState::NoBattery,
            SDL_PowerState::SDL_POWERSTATE_CHARGING => BatteryState::Charging,
            SDL_PowerState::SDL_POWERSTATE_CHARGED => BatteryState::Full,
        },
    )
}

pub fn get_preferred_language_codes(env: &mut Environment) -> Vec<String> {
    env.on_parent_stack_in_coroutine(|_, _| {
        sdl2::locale::get_preferred_locales()
            .map(|loc| loc.lang)
            .collect()
    })
}

pub fn get_preferred_country_codes(env: &mut Environment) -> Vec<String> {
    env.on_parent_stack_in_coroutine(|_, _| {
        sdl2::locale::get_preferred_locales()
            .filter_map(|loc| loc.country)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: Coords, expected: Coords) {
        assert!(
            (actual.0 - expected.0).abs() <= 1.0 && (actual.1 - expected.1).abs() <= 1.0,
            "actual {actual:?}, expected {expected:?}"
        );
    }

    #[test]
    fn landscape_left_calibration_grid_round_trips() {
        // A representative modern iPhone drawable with a centred 3:2 guest
        // surface and unused width on each side.
        let viewport = (123, 0, 1170, 780);
        let guest_size = (320, 480);
        let rotation = Matrix::z_rotation(-FRAC_PI_2);

        for guest_x in [0.0, 160.0, 320.0] {
            for guest_y in [0.0, 240.0, 480.0] {
                let guest = (guest_x, guest_y);
                let window = map_guest_to_window(guest, viewport, rotation, guest_size);
                assert_close(
                    map_window_to_guest(window, viewport, rotation, guest_size),
                    guest,
                );
            }
        }
    }

    #[test]
    fn landscape_left_screen_centre_maps_to_guest_centre() {
        assert_eq!(
            map_window_to_guest(
                (708.0, 390.0),
                (123, 0, 1170, 780),
                Matrix::z_rotation(-FRAC_PI_2),
                (320, 480),
            ),
            (160.0, 240.0)
        );
    }

    #[test]
    fn quick_touch_up_waits_for_another_batch_and_fifty_ms() {
        let now = Instant::now();
        let down = (7, now);
        assert!(!touch_up_is_due(7, now + Duration::from_millis(100), down));
        assert!(!touch_up_is_due(8, now + Duration::from_millis(49), down));
        assert!(touch_up_is_due(8, now + Duration::from_millis(50), down));
    }

    #[test]
    fn zenonia_keyboard_profile_maps_combat_and_hotbar() {
        use sdl2::keyboard::Keycode;
        assert_eq!(
            zenonia_keyboard_action(Keycode::S),
            Some(ZenoniaKeyboardAction::Attack)
        );
        assert_eq!(
            zenonia_keyboard_action(Keycode::Left),
            Some(ZenoniaKeyboardAction::MoveLeft)
        );
        assert_eq!(
            zenonia_keyboard_action(Keycode::Num6),
            Some(ZenoniaKeyboardAction::Hotbar(5))
        );
        assert_eq!(
            zenonia_action_coords(ZenoniaKeyboardAction::Hotbar(5)),
            (379.0, 304.0)
        );
    }
}
