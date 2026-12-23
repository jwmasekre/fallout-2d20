//! The CRT effect.
//!
//! A full-screen pass drawn after everything else: it copies the finished UI
//! out of the framebuffer, clears it and redraws the copy through a
//! distortion / scanline / vignette / roll / tint / chromatic aberration
//! shader (an egui_glow paint callback in the top layer).
//!
//! The screen curvature moves things, so the pointer has to move with them:
//! [`remap_pointer`] pushes pointer positions through the same function the
//! shader uses before egui sees them, and the app draws its own cursor (in
//! UI space, so the shader bends it too) instead of the OS cursor.

use std::sync::Mutex;

use eframe::egui::{Pos2, Rect};
use eframe::glow::{self, HasContext};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrtParams {
    /// 0 = flat. About 0.1 is a gentle bulge, 0.5 is extreme.
    pub distortion: f32,
    pub scanline_strength: f32,
    /// Distance from the center where the vignette starts (0..1).
    pub vignette_size: f32,
    pub vignette_strength: f32,
    /// Full screen heights per second the bright roll bar travels; 0 = off.
    pub roll_speed: f32,
    pub tint_strength: f32,
    pub chromatic_aberration: f32,
}

impl Default for CrtParams {
    fn default() -> Self {
        CrtParams {
            distortion: 0.10,
            scanline_strength: 0.35,
            vignette_size: 0.35,
            vignette_strength: 0.50,
            roll_speed: 0.08,
            tint_strength: 0.25,
            chromatic_aberration: 0.35,
        }
    }
}

/// Maps a point of the screen (uv, 0..1) to the point of the UI image shown
/// there. The shader's `barrel` function is this same formula.
pub fn barrel(uv: [f32; 2], k: f32) -> [f32; 2] {
    let cx = uv[0] - 0.5;
    let cy = uv[1] - 0.5;
    let r2 = cx * cx + cy * cy;
    [uv[0] + cx * r2 * k, uv[1] + cy * r2 * k]
}

/// Where the UI element under a screen position really is.
/// Positions outside the curved image clamp to its edge.
pub fn remap_pointer(pos: Pos2, screen: Rect, k: f32) -> Pos2 {
    let size = screen.size();
    if size.x <= 0.0 || size.y <= 0.0 || k == 0.0 {
        return pos;
    }
    let uv = [(pos.x - screen.min.x) / size.x, (pos.y - screen.min.y) / size.y];
    let src = barrel(uv, k);
    Pos2::new(
        screen.min.x + src[0].clamp(0.0, 1.0) * size.x,
        screen.min.y + src[1].clamp(0.0, 1.0) * size.y,
    )
}

/// Everything the shader needs besides the image.
#[derive(Debug, Clone, Copy)]
pub struct Uniforms {
    pub params: CrtParams,
    pub tint: [f32; 3],
    pub time: f32,
    /// Physical pixels per egui point (the display scale).
    pub pixels_per_point: f32,
}

/// Physical pixels per scanline pair's half-period: the display scale
/// rounded to a whole number, so lines are the same on every row instead of
/// beating against the pixel grid at 125% or 150%.
pub fn scanline_scale(pixels_per_point: f32) -> f32 {
    if pixels_per_point.is_finite() {
        pixels_per_point.round().max(1.0)
    } else {
        1.0
    }
}

// ------------------------------------------------------------------ GL

const VERTEX: &str = r#"#version 330 core
out vec2 v_uv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const FRAGMENT: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
uniform sampler2D u_tex;
uniform vec2 u_res;
uniform float u_px;
uniform float u_time;
uniform float u_distortion;
uniform float u_scanline;
uniform float u_vig_size;
uniform float u_vig_strength;
uniform float u_roll;
uniform float u_tint_strength;
uniform float u_chroma;
uniform vec3 u_tint;

vec2 barrel(vec2 uv, float k) {
    vec2 c = uv - 0.5;
    return uv + c * dot(c, c) * k;
}

void main() {
    vec2 uv = v_uv;
    vec2 src = barrel(uv, u_distortion);
    if (src.x < 0.0 || src.x > 1.0 || src.y < 0.0 || src.y > 1.0) {
        frag_color = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }
    vec2 dir = uv - 0.5;
    float ca = u_chroma * 0.004;
    float r = texture(u_tex, src + dir * ca).r;
    float g = texture(u_tex, src).g;
    float b = texture(u_tex, src - dir * ca).b;
    vec3 col = vec3(r, g, b);

    float s = 0.5 + 0.5 * sin(uv.y * (u_res.y / u_px) * 3.14159265);
    col *= 1.0 - u_scanline * (1.0 - s);

    float band = fract(uv.y - u_time * u_roll);
    float bright = smoothstep(0.0, 0.12, band) * (1.0 - smoothstep(0.12, 0.35, band));
    col *= 1.0 + 0.10 * step(0.0001, u_roll) * bright;

    col = mix(col, col * u_tint, u_tint_strength);

    float d = distance(uv, vec2(0.5));
    col *= 1.0 - u_vig_strength * smoothstep(u_vig_size, u_vig_size + 0.45, d);

    frag_color = vec4(col, 1.0);
}
"#;

struct Locations {
    tex: Option<glow::NativeUniformLocation>,
    res: Option<glow::NativeUniformLocation>,
    px: Option<glow::NativeUniformLocation>,
    time: Option<glow::NativeUniformLocation>,
    distortion: Option<glow::NativeUniformLocation>,
    scanline: Option<glow::NativeUniformLocation>,
    vig_size: Option<glow::NativeUniformLocation>,
    vig_strength: Option<glow::NativeUniformLocation>,
    roll: Option<glow::NativeUniformLocation>,
    tint_strength: Option<glow::NativeUniformLocation>,
    chroma: Option<glow::NativeUniformLocation>,
    tint: Option<glow::NativeUniformLocation>,
}

pub struct GlObjects {
    program: glow::NativeProgram,
    vao: glow::NativeVertexArray,
    texture: glow::NativeTexture,
    loc: Locations,
    /// A phone's OpenGL ES.
    embedded: bool,
    /// Copying the picture has worked once.
    copies: bool,
}

/// Shared between the app and the paint callback.
pub enum GlState {
    Uninit,
    Ready(GlObjects),
    Failed(String),
}

pub fn status(state: &Mutex<GlState>) -> String {
    match state.lock() {
        Ok(guard) => match &*guard {
            GlState::Uninit => "not drawn yet".to_string(),
            GlState::Ready(_) => "ok".to_string(),
            GlState::Failed(msg) => format!("failed: {msg}"),
        },
        Err(_) => "unavailable".to_string(),
    }
}

unsafe fn compile(gl: &glow::Context, kind: u32, source: &str) -> Result<glow::NativeShader, String> {
    let shader = gl.create_shader(kind)?;
    // phones have OpenGL ES, which names its versions differently
    if gl.version().is_embedded {
        gl.shader_source(shader, &source.replacen("#version 330 core", "#version 300 es\nprecision highp float;", 1));
    } else {
        gl.shader_source(shader, source);
    }
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(log);
    }
    Ok(shader)
}

unsafe fn init(gl: &glow::Context) -> Result<GlObjects, String> {
    let vs = compile(gl, glow::VERTEX_SHADER, VERTEX)?;
    let fs = compile(gl, glow::FRAGMENT_SHADER, FRAGMENT)?;
    let program = gl.create_program()?;
    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    gl.link_program(program);
    let linked = gl.get_program_link_status(program);
    gl.detach_shader(program, vs);
    gl.detach_shader(program, fs);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !linked {
        let log = gl.get_program_info_log(program);
        gl.delete_program(program);
        return Err(log);
    }
    let vao = gl.create_vertex_array()?;
    let texture = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    let loc = |name: &str| gl.get_uniform_location(program, name);
    let loc = Locations {
        tex: loc("u_tex"),
        res: loc("u_res"),
        px: loc("u_px"),
        time: loc("u_time"),
        distortion: loc("u_distortion"),
        scanline: loc("u_scanline"),
        vig_size: loc("u_vig_size"),
        vig_strength: loc("u_vig_strength"),
        roll: loc("u_roll"),
        tint_strength: loc("u_tint_strength"),
        chroma: loc("u_chroma"),
        tint: loc("u_tint"),
    };
    Ok(GlObjects { program, vao, texture, loc, embedded: gl.version().is_embedded, copies: false })
}

unsafe fn draw(gl: &glow::Context, o: &mut GlObjects, viewport: (i32, i32, i32, i32), u: &Uniforms) -> Result<(), String> {
    let (x, y, w, h) = viewport;
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    // copy what egui has drawn so far, then replace it with the processed copy
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(o.texture));
    if !o.copies {
        // somebody else's errors
        for _ in 0..16 {
            if gl.get_error() == glow::NO_ERROR {
                break;
            }
        }
    }
    // OpenGL ES copies only into what the window itself has, and a phone's
    // window may have no alpha
    let format = if o.embedded { glow::RGB } else { glow::RGBA8 };
    gl.copy_tex_image_2d(glow::TEXTURE_2D, 0, format, x, y, w, h, 0);
    if !o.copies {
        // without a copy this would paint the whole app black
        let error = gl.get_error();
        if error != glow::NO_ERROR {
            return Err(format!("the picture can't be copied (OpenGL error {error:#x})"));
        }
        o.copies = true;
    }

    gl.disable(glow::SCISSOR_TEST);
    gl.disable(glow::BLEND);
    gl.disable(glow::DEPTH_TEST);
    if !o.embedded {
        gl.disable(glow::FRAMEBUFFER_SRGB);
    }
    gl.clear_color(0.0, 0.0, 0.0, 1.0);
    gl.clear(glow::COLOR_BUFFER_BIT);

    gl.use_program(Some(o.program));
    gl.bind_vertex_array(Some(o.vao));
    let l = &o.loc;
    gl.uniform_1_i32(l.tex.as_ref(), 0);
    gl.uniform_2_f32(l.res.as_ref(), w as f32, h as f32);
    gl.uniform_1_f32(l.px.as_ref(), scanline_scale(u.pixels_per_point));
    gl.uniform_1_f32(l.time.as_ref(), u.time);
    gl.uniform_1_f32(l.distortion.as_ref(), u.params.distortion);
    gl.uniform_1_f32(l.scanline.as_ref(), u.params.scanline_strength);
    gl.uniform_1_f32(l.vig_size.as_ref(), u.params.vignette_size);
    gl.uniform_1_f32(l.vig_strength.as_ref(), u.params.vignette_strength);
    gl.uniform_1_f32(l.roll.as_ref(), u.params.roll_speed);
    gl.uniform_1_f32(l.tint_strength.as_ref(), u.params.tint_strength);
    gl.uniform_1_f32(l.chroma.as_ref(), u.params.chromatic_aberration);
    gl.uniform_3_f32(l.tint.as_ref(), u.tint[0], u.tint[1], u.tint[2]);
    gl.draw_arrays(glow::TRIANGLES, 0, 3);
    gl.bind_vertex_array(None);
    Ok(())
}

/// Called from the paint callback. Creates the GL objects on first use; if
/// that fails the UI is simply left unprocessed.
pub fn paint(state: &Mutex<GlState>, gl: &glow::Context, viewport: (i32, i32, i32, i32), u: &Uniforms) {
    let Ok(mut guard) = state.lock() else {
        return;
    };
    if matches!(*guard, GlState::Uninit) {
        *guard = match unsafe { init(gl) } {
            Ok(objects) => GlState::Ready(objects),
            Err(msg) => GlState::Failed(msg),
        };
    }
    if let GlState::Ready(objects) = &mut *guard {
        if let Err(msg) = unsafe { draw(gl, objects, viewport, u) } {
            *guard = GlState::Failed(msg);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scanlines_follow_the_display_scale_in_whole_pixels() {
        use super::scanline_scale;
        assert_eq!(scanline_scale(1.0), 1.0);
        assert_eq!(scanline_scale(1.25), 1.0);
        assert_eq!(scanline_scale(1.5), 2.0);
        assert_eq!(scanline_scale(2.0), 2.0);
        assert_eq!(scanline_scale(0.0), 1.0);
        assert_eq!(scanline_scale(f32::NAN), 1.0);
    }

    use super::*;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn center_is_fixed_and_zero_is_identity() {
        let c = barrel([0.5, 0.5], 0.3);
        assert!((c[0] - 0.5).abs() < 1e-6 && (c[1] - 0.5).abs() < 1e-6);
        assert_eq!(barrel([0.2, 0.9], 0.0), [0.2, 0.9]);
    }

    #[test]
    fn distortion_is_symmetric() {
        let a = barrel([0.25, 0.25], 0.2);
        let b = barrel([0.75, 0.75], 0.2);
        assert!((a[0] - (1.0 - b[0])).abs() < 1e-6);
        assert!((a[1] - (1.0 - b[1])).abs() < 1e-6);
    }

    #[test]
    fn pointer_is_untouched_without_distortion_and_at_the_center() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        assert_eq!(remap_pointer(pos2(123.0, 45.0), screen, 0.0), pos2(123.0, 45.0));
        let mid = remap_pointer(pos2(400.0, 300.0), screen, 0.3);
        assert!((mid.x - 400.0).abs() < 1e-3 && (mid.y - 300.0).abs() < 1e-3);
    }

    #[test]
    fn pointer_near_the_edge_moves_outward_and_stays_on_screen() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let p = remap_pointer(pos2(700.0, 500.0), screen, 0.2);
        assert!(p.x > 700.0 && p.y > 500.0);
        let corner = remap_pointer(pos2(800.0, 600.0), screen, 0.5);
        assert!(corner.x <= 800.0 && corner.y <= 600.0);
    }
}
