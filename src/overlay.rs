#![allow(dead_code, nonstandard_style, unused)]

use raylib::prelude::*;
use raylib::ffi;
use std::cell::RefCell;
use std::ffi::CString;

pub use raylib::prelude::{Color, Vector2};

pub enum FontSource<'a> {
    Path(&'a str),
    Memory(&'a [u8]),
}

struct State {
    rl: RaylibHandle,
    _thread: RaylibThread,
    in_frame: bool,
    fonts: Vec<ffi::Font>,
    passthrough: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = RefCell::new(None);
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(s.borrow_mut().as_mut().expect("overlay::init not called")))
}

pub fn Init() {
    let (mut rl, thread) = raylib::init().size(1920, 1080).undecorated().transparent().title("").log_level(TraceLogLevel::LOG_WARNING).topmost().mouse_passthrough().vsync().build();
    rl.set_window_size(get_monitor_width(0), get_monitor_height(0)-1);
    rl.set_window_position(0, 1);
    rl.set_target_fps(0);

    STATE.with(|s| *s.borrow_mut() = Some(State {
        rl,
        _thread: thread,
        in_frame: false,
        fonts: vec![unsafe { ffi::GetFontDefault() }],
        passthrough: true,
    }));
}

pub fn Shutdown() -> Result<(), Box<dyn std::error::Error>> {
    STATE.with(|s| {
        if let Some(mut st) = s.borrow_mut().take() {
            if st.in_frame {
                unsafe { ffi::EndDrawing() };
                st.in_frame = false;
            }
            for f in st.fonts.iter().skip(1) {
                unsafe { ffi::UnloadFont(*f) };
            }
            drop(st);
        }
    });

    return Ok(());
}

pub fn Running() -> bool {
    with(|s| {
        if s.in_frame {
            unsafe { ffi::EndDrawing() };
            s.in_frame = false;
        }

        if s.rl.window_should_close() {
            return false;
        }

        unsafe {
            ffi::BeginDrawing();
            ffi::ClearBackground(Color::BLANK.into());
        }
        s.in_frame = true;
        return true;
    })
}

pub fn GetFps() -> i32 {
    return unsafe { ffi::GetFPS() };
}

pub fn GetSize() -> Vector2 {
    return unsafe { Vector2::new(ffi::GetScreenWidth() as f32, ffi::GetScreenHeight() as f32) };
}

pub fn AddFont(src: FontSource) -> i32 {
    let font = unsafe {
        match src {
            FontSource::Path(p) => {
                ffi::LoadFontEx(CString::new(p).unwrap().as_ptr(), 72, std::ptr::null_mut(), 0)
            }
            FontSource::Memory(b) => {
                ffi::LoadFontFromMemory(
                    CString::new(".ttf").unwrap().as_ptr(), b.as_ptr(), b.len() as i32,
                    72, std::ptr::null_mut(), 0,
                )
            }
        }
    };
    if font.texture.id == 0 {
        return 0;
    }
    unsafe { ffi::SetTextureFilter(font.texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32) };
    with(|s| {
        s.fonts.push(font);
        return (s.fonts.len() - 1) as i32;
    })
}

pub fn GetFont(id: i32) -> ffi::Font {
    return with(|s| s.fonts.get(id as usize).copied().unwrap_or(s.fonts[0]));
}

fn spacing(id: i32, size: i32) -> f32 {
    return if id == 0 { size as f32 / 10.0 } else { 0.0 };
}

pub fn DrawText(text: &str, pos: Vector2, size: i32, font: i32, color: Color, center: bool) {
    let c = CString::new(text).unwrap();
    let f = GetFont(font);
    let mut draw_pos = pos;

    if center {
        let text_size = unsafe { ffi::MeasureTextEx(f, c.as_ptr(), size as f32, spacing(font, size)) };
        draw_pos.x -= (text_size.x / 2.0);
        draw_pos.y -= (text_size.y / 2.0);
    }

    unsafe { ffi::DrawTextEx(f, c.as_ptr(), draw_pos.into(), size as f32, spacing(font, size), color.into()) };
}

pub fn DrawOutlinedText(text: &str, pos: Vector2, size: i32, font: i32, color: Color, outline: Color, thickness: i32, center: bool) {
    let c = CString::new(text).unwrap();
    let f = GetFont(font);
    let mut draw_pos = pos;

    if center {
        let text_size = unsafe { ffi::MeasureTextEx(f, c.as_ptr(), size as f32, spacing(font, size)) };
        draw_pos.x -= (text_size.x / 2.0);
        draw_pos.y -= (text_size.y / 2.0);
    }

    unsafe {
        for dx in -thickness..=thickness {
            for dy in -thickness..=thickness {
                if dx != 0 || dy != 0 {
                    ffi::DrawTextEx(f, c.as_ptr(), Vector2::new(draw_pos.x + dx as f32, draw_pos.y + dy as f32).into(), size as f32, spacing(font, size), outline.into());
                }
            }
        }
        ffi::DrawTextEx(f, c.as_ptr(), draw_pos.into(), size as f32, spacing(font, size), color.into());
    }
}

pub fn DrawCircle(center: Vector2, radius: f32, thickness: f32, color: Color) {
    unsafe { ffi::DrawRing(center.into(), (radius - thickness).max(0.0), radius, 0.0, 360.0, 72, color.into()) };
}

pub fn DrawFilledCircle(center: Vector2, radius: f32, color: Color) {
    unsafe { ffi::DrawCircleV(center.into(), radius, color.into()) };
}

pub fn DrawBox(pos: Vector2, size: Vector2, thickness: f32, color: Color) {
    unsafe { ffi::DrawRectangleLinesEx(ffi::Rectangle { x: pos.x, y: pos.y, width: size.x, height: size.y }, thickness, color.into()) };
}

pub fn DrawFilledBox(pos: Vector2, size: Vector2, color: Color) {
    unsafe { ffi::DrawRectangle(pos.x as i32, pos.y as i32, size.x as i32, size.y as i32, color.into()) };
}

pub fn DrawLine(start: Vector2, end: Vector2, thickness: f32, color: Color) {
    unsafe { ffi::DrawLineEx(start.into(), end.into(), thickness, color.into()) };
}