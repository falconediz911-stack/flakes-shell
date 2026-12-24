//! Live wallpapers: GLSL ES 3.0 fragment shaders drawn every frame.
//! uRes = size in pixels, uTime = seconds, uHour = local time (0-24).

pub const VERTEX: &str = r#"#version 300 es
precision highp float;
out vec2 vUv;
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    vUv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const COMMON: &str = r#"#version 300 es
precision highp float;
in vec2 vUv;
out vec4 fragColor;
uniform vec2 uRes;
uniform float uTime;
uniform float uHour;

float hash(float n) { return fract(sin(n) * 43758.5453123); }
float hash2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123); }
float noise(float x) { float i = floor(x), f = fract(x); float u = f * f * (3.0 - 2.0 * f); return mix(hash(i), hash(i + 1.0), u); }
float noise2(vec2 p) {
    vec2 i = floor(p), f = fract(p); vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1, 0)), u.x), mix(hash2(i + vec2(0, 1)), hash2(i + vec2(1, 1)), u.x), u.y);
}
float fbm(float x) { float v = 0.0, a = 0.5; for (int i = 0; i < 7; i++) { v += a * noise(x); x = x * 2.07 + 13.1; a *= 0.5; } return v; }
float fbm2(vec2 p) { float v = 0.0, a = 0.5; for (int i = 0; i < 5; i++) { v += a * noise2(p); p = p * 2.03 + vec2(7.3, 1.9); a *= 0.5; } return v; }

// height of a mountain range at x (0..aspect)
float range(float x, float base, float amp, float freq, float seed) {
    float r = fbm(x * freq + seed);
    float sharp = 1.0 - abs(noise(x * freq * 2.3 + seed * 3.0) * 2.0 - 1.0);
    return base + amp * (r - 0.45) + amp * 0.35 * sharp * r;
}
float below(float y, float h, float soft) { return smoothstep(h + soft, h - soft, y); }

// falling snow: one parallax layer
float flakes(vec2 uv, float scale, float speed, float t, float seed) {
    uv *= scale;
    uv.y += t * speed;
    uv.x += sin(uv.y * 0.35 + t * 0.4 + seed) * 0.6;
    vec2 id = floor(uv);
    vec2 f = fract(uv) - 0.5;
    float r = hash2(id + seed);
    if (r < 0.55) return 0.0;
    vec2 off = vec2(hash2(id + 1.7 + seed), hash2(id + 9.2 + seed)) - 0.5;
    float d = length(f - off * 0.65);
    float s = 0.035 + 0.07 * hash2(id + 3.3);
    return smoothstep(s, s * 0.2, d);
}

float stars(vec2 uv, float t) {
    vec2 g = uv * vec2(uRes.x / uRes.y, 1.0) * 180.0;
    vec2 id = floor(g);
    float r = hash2(id);
    if (r < 0.985) return 0.0;
    vec2 f = fract(g) - 0.5;
    float tw = 0.6 + 0.4 * sin(t * (1.0 + r * 3.0) + r * 40.0);
    return smoothstep(0.12, 0.0, length(f)) * tw;
}
"#;

const SNOW: &str = r#"
void main() {
    float asp = uRes.x / uRes.y;
    vec2 uv = vec2(vUv.x * asp, vUv.y);
    float t = uTime;
    // sky: deep night blue to an icy glow at the horizon
    vec3 col = mix(vec3(0.07, 0.16, 0.27), vec3(0.015, 0.03, 0.08), smoothstep(0.15, 1.0, uv.y));
    col += vec3(0.25, 0.45, 0.6) * exp(-pow((uv.y - 0.32) * 4.0, 2.0)) * 0.35;
    // moon
    vec2 m = vec2(asp * 0.78, 0.8);
    float md = length(uv - m);
    col += vec3(0.85, 0.92, 1.0) * smoothstep(0.045, 0.04, md);
    col += vec3(0.4, 0.6, 0.85) * exp(-md * 7.0) * 0.35;
    col += stars(vUv, t) * 0.6 * smoothstep(0.35, 0.9, uv.y);
    // four ranges, far to near: hazy and light far away, dark up close,
    // snow on the high peaks, moonlight on one side of each slope
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float base = 0.5 - fi * 0.11;
        float amp = 0.34 - fi * 0.05;
        float fq = 1.0 + fi * 0.55;
        float x = uv.x + fi * 3.7 + t * 0.002 * (fi + 1.0);
        float h = range(x, base, amp, fq, fi * 17.0);
        float m = below(uv.y, h, 0.0015);
        vec3 rock = mix(vec3(0.22, 0.32, 0.45), vec3(0.02, 0.045, 0.085), fi / 3.0);
        float depth = h - uv.y;
        // snow above an altitude that wanders a little, with gullies
        float snowline = base + amp * 0.1 + 0.035 * (noise(x * 3.1 + fi) - 0.5);
        float cap = smoothstep(snowline - 0.004, snowline + 0.016, uv.y);
        cap *= 0.72 + 0.28 * noise2(vec2(x * 46.0, uv.y * 9.0));
        float slope = range(x + 0.02, base, amp, fq, fi * 17.0) - range(x - 0.02, base, amp, fq, fi * 17.0);
        float lit = clamp(0.7 - slope * 7.0, 0.4, 1.0);
        vec3 snowc = mix(vec3(0.86, 0.93, 1.0), vec3(0.5, 0.62, 0.78), fi / 3.0) * lit;
        vec3 layer = mix(rock * (0.8 + 0.25 * lit), snowc, cap);
        layer = mix(layer, vec3(0.16, 0.27, 0.4), exp(-depth * (4.0 + fi * 6.0)) * 0.22 * (1.0 - cap));
        col = mix(col, layer, m);
    }
    // snow: three layers, the near ones bigger and faster
    float s = flakes(uv, 9.0, 0.35, t, 1.0) * 0.45 + flakes(uv, 6.0, 0.55, t, 5.0) * 0.7 + flakes(uv, 3.5, 0.9, t, 9.0);
    col = mix(col, vec3(0.95, 0.98, 1.0), clamp(s, 0.0, 1.0) * 0.9);
    // vignette
    col *= 1.0 - 0.25 * pow(length(vUv - 0.5) * 1.3, 2.0);
    fragColor = vec4(col, 1.0);
}
"#;

const AURORA: &str = r#"
void main() {
    float asp = uRes.x / uRes.y;
    vec2 uv = vec2(vUv.x * asp, vUv.y);
    float t = uTime * 0.6;
    float horizon = 0.3;
    vec3 col = mix(vec3(0.02, 0.06, 0.09), vec3(0.005, 0.01, 0.03), smoothstep(horizon, 1.0, uv.y));
    col += stars(vUv, uTime) * 0.8 * smoothstep(horizon, 1.0, uv.y);
    // curtains of light
    vec3 aur = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float x = uv.x * (0.9 + fi * 0.25) + fi * 3.1;
        float curve = 0.62 + 0.12 * sin(x * 1.4 + t * (0.25 + fi * 0.07)) + 0.06 * sin(x * 3.7 - t * 0.4);
        float band = exp(-pow((uv.y - curve) * (9.0 - fi), 2.0));
        float rays = 0.55 + 0.45 * fbm2(vec2(x * 7.0, t * 0.6 + fi));
        float up = smoothstep(curve - 0.02, curve + 0.25, uv.y) * 0.6;
        vec3 c = mix(vec3(0.2, 1.0, 0.7), vec3(0.65, 0.4, 1.0), clamp(fi / 3.0 + up, 0.0, 1.0));
        aur += c * band * rays * (0.55 - fi * 0.08);
    }
    col += aur * smoothstep(horizon, horizon + 0.05, uv.y);
    // mountains
    float h1 = range(uv.x, horizon + 0.12, 0.2, 1.7, 3.0);
    float h2 = range(uv.x, horizon + 0.05, 0.12, 2.6, 11.0);
    col = mix(col, vec3(0.025, 0.05, 0.07) + aur * 0.06, below(uv.y, h1, 0.002));
    col = mix(col, vec3(0.01, 0.025, 0.035), below(uv.y, h2, 0.002));
    // a still lake: the sky mirrored, darker
    if (uv.y < horizon) {
        vec2 r = vec2(uv.x, 2.0 * horizon - uv.y);
        float ripple = sin(uv.y * 400.0 + uTime) * 0.002;
        r.x += ripple;
        vec3 refl = vec3(0.0);
        for (int i = 0; i < 4; i++) {
            float fi = float(i);
            float x = r.x * (0.9 + fi * 0.25) + fi * 3.1;
            float curve = 0.62 + 0.12 * sin(x * 1.4 + t * (0.25 + fi * 0.07)) + 0.06 * sin(x * 3.7 - t * 0.4);
            refl += mix(vec3(0.2, 1.0, 0.7), vec3(0.65, 0.4, 1.0), fi / 3.0) * exp(-pow((r.y - curve) * (9.0 - fi), 2.0)) * (0.5 - fi * 0.08);
        }
        col = mix(vec3(0.01, 0.025, 0.035), vec3(0.005, 0.015, 0.02) + refl * 0.35, smoothstep(horizon - 0.002, horizon - 0.02, uv.y));
    }
    col *= 1.0 - 0.3 * pow(length(vUv - 0.5) * 1.3, 2.0);
    fragColor = vec4(col, 1.0);
}
"#;

const SUNSET: &str = r#"
// sky colours through the day
vec3 skyTop(float h) {
    vec3 night = vec3(0.01, 0.015, 0.05), dawn = vec3(0.18, 0.16, 0.38), day = vec3(0.16, 0.42, 0.78), dusk = vec3(0.12, 0.08, 0.3);
    if (h < 5.0) return night;
    if (h < 7.0) return mix(night, dawn, (h - 5.0) / 2.0);
    if (h < 9.0) return mix(dawn, day, (h - 7.0) / 2.0);
    if (h < 17.0) return day;
    if (h < 19.5) return mix(day, dusk, (h - 17.0) / 2.5);
    if (h < 21.5) return mix(dusk, night, (h - 19.5) / 2.0);
    return night;
}
vec3 skyLow(float h) {
    vec3 night = vec3(0.03, 0.04, 0.1), glow = vec3(1.0, 0.48, 0.28), day = vec3(0.62, 0.8, 0.95), pink = vec3(0.98, 0.42, 0.5);
    if (h < 5.0) return night;
    if (h < 7.0) return mix(night, pink, (h - 5.0) / 2.0);
    if (h < 9.5) return mix(pink, day, (h - 7.0) / 2.5);
    if (h < 16.5) return day;
    if (h < 19.0) return mix(day, glow, (h - 16.5) / 2.5);
    if (h < 21.0) return mix(glow, night, (h - 19.0) / 2.0);
    return night;
}
void main() {
    float asp = uRes.x / uRes.y;
    vec2 uv = vec2(vUv.x * asp, vUv.y);
    float hr = uHour;
    vec3 top = skyTop(hr), low = skyLow(hr);
    vec3 col = mix(low, top, pow(smoothstep(0.25, 1.0, uv.y), 0.8));
    // the sun's path: rises at 6, sets at 20
    float day = clamp((hr - 6.0) / 14.0, 0.0, 1.0);
    vec2 sun = vec2(asp * (0.15 + 0.7 * day), 0.25 + 0.6 * sin(day * 3.14159));
    float sd = length(uv - sun);
    float up = smoothstep(-0.05, 0.1, sun.y - 0.25);
    col += vec3(1.0, 0.85, 0.6) * smoothstep(0.05, 0.045, sd) * up;
    col += low * exp(-sd * 4.0) * 0.6 * up;
    float night = 1.0 - smoothstep(4.5, 6.5, hr) + smoothstep(20.5, 22.0, hr);
    col += stars(vUv, uTime) * night * smoothstep(0.4, 1.0, uv.y);
    // clouds drifting
    float cl = fbm2(vec2(uv.x * 1.6 + uTime * 0.01, uv.y * 5.0)) * smoothstep(0.45, 0.8, uv.y) * smoothstep(1.0, 0.7, uv.y);
    col = mix(col, mix(low, vec3(1.0), 0.3), smoothstep(0.55, 0.85, cl) * 0.45);
    // ranges in the haze of the horizon colour
    for (int i = 0; i < 5; i++) {
        float fi = float(i);
        float h = range(uv.x, 0.48 - fi * 0.08, 0.26 - fi * 0.03, 1.2 + fi * 0.6, fi * 23.0 + 5.0);
        vec3 c = mix(mix(low, top, 0.3) * 0.75, vec3(0.03, 0.02, 0.05) + top * 0.1, fi / 4.0);
        col = mix(col, c, below(uv.y, h, 0.002));
    }
    col *= 1.0 - 0.22 * pow(length(vUv - 0.5) * 1.3, 2.0);
    fragColor = vec4(col, 1.0);
}
"#;

const GLACIER: &str = r#"
void main() {
    float asp = uRes.x / uRes.y;
    vec2 uv = vec2(vUv.x * asp, vUv.y);
    float t = uTime * 0.05;
    vec3 col = mix(vec3(0.02, 0.07, 0.11), vec3(0.06, 0.2, 0.28), smoothstep(1.0, 0.0, uv.y));
    // slow light shafts from above
    float shafts = 0.0;
    for (int i = 0; i < 5; i++) {
        float fi = float(i);
        float x = uv.x + uv.y * 0.35 - fi * 0.37 - t * (0.6 + fi * 0.2);
        shafts += smoothstep(0.08, 0.0, abs(fract(x * 0.6) - 0.5) - 0.04) * (0.08 + 0.04 * sin(uTime * 0.3 + fi));
    }
    col += vec3(0.5, 0.85, 1.0) * shafts * smoothstep(0.0, 1.0, uv.y);
    // ice: big soft facets, layered
    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        vec2 p = uv * (2.0 + fi * 1.5) + vec2(t * (1.0 + fi), fi * 4.0);
        float n = fbm2(p);
        float facet = smoothstep(0.48, 0.5, n) - smoothstep(0.5, 0.56, n);
        col += vec3(0.45, 0.8, 1.0) * facet * (0.12 - fi * 0.03);
    }
    // a glacier wall at the bottom
    float h = range(uv.x + t * 0.2, 0.3, 0.16, 1.6, 7.0);
    vec3 ice = mix(vec3(0.55, 0.82, 0.95), vec3(0.15, 0.4, 0.55), smoothstep(h, h - 0.25, uv.y));
    col = mix(col, ice, below(uv.y, h, 0.003));
    col += vec3(0.8, 0.95, 1.0) * flakes(uv, 5.0, 0.12, uTime, 2.0) * 0.35;
    col *= 1.0 - 0.25 * pow(length(vUv - 0.5) * 1.3, 2.0);
    fragColor = vec4(col, 1.0);
}
"#;

const LOGO: &str = r#"
// the logo is in the middle half of these: how far its edge is (in logo
// sizes, more than 0 inside), and its picture
uniform sampler2D uShape;
uniform sampler2D uPicture;
uniform float uTint;
uniform vec3 uBase;
uniform vec3 uAccent;
uniform vec3 uAccent2;

void main() {
    float asp = uRes.x / uRes.y;
    vec2 uv = vec2(vUv.x * asp, vUv.y);
    float t = uTime;
    vec3 both = mix(uAccent, uAccent2, 0.5);
    // a night in the logo's colour, lighter at the horizon
    vec3 col = mix(uBase * 2.3, uBase * 0.4, smoothstep(0.12, 0.95, uv.y));
    col += both * exp(-pow((uv.y - 0.24) * 3.4, 2.0)) * 0.13;
    // slow lights in the sky
    float one = fbm2(vec2(uv.x * 1.25 + t * 0.018, uv.y * 2.1 - t * 0.011));
    float two = fbm2(vec2(uv.x * 1.6 - t * 0.014 + 9.0, uv.y * 1.7 + 4.0));
    col += (uAccent * smoothstep(0.45, 0.95, one) * 0.22 + uAccent2 * smoothstep(0.5, 0.95, two) * 0.2) * smoothstep(0.1, 0.5, uv.y);
    col += stars(vUv, t) * 0.55 * smoothstep(0.3, 0.9, uv.y);
    col = mix(col, vec3(0.95, 0.98, 1.0), clamp(flakes(uv, 11.0, 0.3, t, 2.0) * 0.35, 0.0, 1.0));

    // the logo, up like a moon
    float size = 0.3;
    vec2 p = (uv - vec2(asp * 0.5, 0.605)) / size;
    vec2 q = vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    float d = texture(uShape, clamp(q, 0.001, 0.999)).r - length(max(abs(p) - 1.0, 0.0));
    float away = max(-d, 0.0);
    vec3 ink = mix(uAccent, uAccent2, clamp(0.5 + (p.x - p.y) * 0.5, 0.0, 1.0));
    float breath = 0.88 + 0.12 * sin(t * 0.6);
    col += ink * (exp(-away * 3.2) * 0.3 + exp(-away * 13.0) * 0.36) * breath;
    // light from above, and a gleam that passes now and then
    vec3 face = mix(ink, vec3(1.0), 0.6 + 0.3 * smoothstep(-0.5, 0.5, p.y));
    face += exp(-pow((p.x + p.y * 0.45 - (fract(t * 0.04) * 7.0 - 3.5)) * 4.5, 2.0)) * 0.3;
    float px = 1.1 / (size * uRes.y);
    vec4 pic = texture(uPicture, clamp(q, 0.001, 0.999));
    col = uTint > 0.5 ? mix(col, min(face, vec3(1.0)), smoothstep(-px, px, d)) : mix(col, pic.rgb, pic.a);

    // mountains against the light, mist between them
    float near = exp(-abs(uv.x - asp * 0.5) * 1.1);
    for (int i = 0; i < 4; i++) {
        float fi = float(i);
        float x = uv.x + 6.4 + fi * 4.3 + t * 0.0015 * (fi + 1.0);
        float h = range(x, 0.31 - fi * 0.085, 0.36 - fi * 0.055, 1.05 + fi * 0.55, 31.0 + fi * 19.0);
        float depth = max(h - uv.y, 0.0);
        vec3 rock = mix(uBase * 1.7 + both * 0.045, uBase * 0.22, fi / 3.0);
        rock += both * exp(-depth * 10.0) * (0.09 - fi * 0.022) * near;
        rock += mix(both, vec3(1.0), 0.35) * exp(-depth * 170.0) * (0.42 - fi * 0.11) * near;
        rock += mix(uBase * 1.6, both, 0.12) * smoothstep(0.02, 0.24, depth) * (0.5 - fi * 0.16);
        col = mix(col, rock, below(uv.y, h, 0.0012));
    }
    float s = flakes(uv, 6.0, 0.5, t, 5.0) * 0.55 + flakes(uv, 3.5, 0.85, t, 9.0) * 0.85;
    col = mix(col, vec3(0.95, 0.98, 1.0), clamp(s, 0.0, 1.0) * 0.8);
    col *= 1.0 - 0.28 * pow(length(vUv - 0.5) * 1.3, 2.0);
    fragColor = vec4(col, 1.0);
}
"#;

/// The fragment shader of a live wallpaper.
pub fn fragment(id: &str) -> Option<String> {
    let body = match id {
        "snow" => SNOW,
        "aurora" => AURORA,
        "sunset" => SUNSET,
        "glacier" => GLACIER,
        "logo" => LOGO,
        _ => return None,
    };
    Some(format!("{COMMON}{body}"))
}

/// (base, accent, accent2) for the shell's colours. ("logo" has its logo's:
/// palette::from_colors.)
pub fn palette(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "aurora" => ("#061217", "#5eead4", "#c084fc"),
        "sunset" => ("#160c14", "#ffb26b", "#ff6b9a"),
        "glacier" => ("#06141b", "#7ce7ff", "#a5b4fc"),
        _ => ("#0a1424", "#8fd3ff", "#b9c8ff"),
    }
}
