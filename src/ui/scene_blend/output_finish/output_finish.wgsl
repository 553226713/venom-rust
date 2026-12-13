struct Parameters {
    widths: vec4f,
    gammas: vec4f,
    black: vec4f,
    settings: vec4f,
    mapping: vec4f,
    reduction: vec4f,
};
@group(0) @binding(0) var<uniform> params: Parameters;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> Vertex {
    var vertex: Vertex;
    // Oversized triangle covers both halves of the output viewport.
    vertex.uv = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    vertex.position = vec4f(vertex.uv.x * 2.0 - 1.0, 1.0 - vertex.uv.y * 2.0, 0.0, 1.0);
    return vertex;
}

fn curve(position: f32, gamma: f32) -> f32 {
    if position < 0.5 {
        return 0.5 * pow(2.0 * position, gamma);
    }
    return 1.0 - 0.5 * pow(2.0 * (1.0 - position), gamma);
}

fn attenuation(uv: vec2f) -> f32 {
    var alpha = 1.0;
    if params.widths.x > 0.0 {
        alpha *= curve(clamp(uv.x / params.widths.x, 0.0, 1.0), params.gammas.x);
    }
    if params.widths.y > 0.0 {
        alpha *= curve(clamp((1.0 - uv.x) / params.widths.y, 0.0, 1.0), params.gammas.y);
    }
    if params.widths.z > 0.0 {
        alpha *= curve(clamp(uv.y / params.widths.z, 0.0, 1.0), params.gammas.z);
    }
    if params.widths.w > 0.0 {
        alpha *= curve(clamp((1.0 - uv.y) / params.widths.w, 0.0, 1.0), params.gammas.w);
    }
    return alpha;
}

fn output_uv(uv: vec2f) -> vec2f {
    return params.mapping.xy + uv * params.mapping.zw;
}

@fragment
fn fragment_lift(vertex: Vertex) -> @location(0) vec4f {
    let uv = output_uv(vertex.uv);
    let alpha = attenuation(uv);
    let distance = vec4f(uv.x, 1.0 - uv.x, uv.y, 1.0 - uv.y);
    let depth = vec4f(1.0) - distance / max(params.widths, vec4f(0.000001));
    let mask = smoothstep(vec4f(0.0), vec4f(max(0.001, params.settings.x)), depth);
    let retained = vec4f(1.0) - select(vec4f(0.0), params.reduction * mask, params.widths > vec4f(0.0));
    let lift = mix(alpha, smoothstep(0.0, 1.0, alpha), params.settings.x)
        * retained.x * retained.y * retained.z * retained.w;
    return vec4f(params.black.rgb * lift, 1.0);
}

@fragment
fn fragment_edge(vertex: Vertex) -> @location(0) vec4f {
    let alpha = attenuation(output_uv(vertex.uv));
    return vec4f(0.0, 0.0, 0.0, 1.0 - alpha);
}
