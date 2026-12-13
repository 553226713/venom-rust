struct Parameters {
    left_rect: vec4f,
    right_rect: vec4f,
    weights: vec4f,
    patterns: vec4f,
    left_clip: vec4f,
    right_clip: vec4f,
    stage: vec4f,
    output_rect: vec4f,
    color: vec4f,
    rgb_gain: vec4f,
};
@group(0) @binding(0) var<uniform> params: Parameters;
@group(0) @binding(1) var image_sampler: sampler;
@group(0) @binding(2) var left_image: texture_2d<f32>;
@group(0) @binding(3) var right_image: texture_2d<f32>;
@group(0) @binding(4) var left_mask: texture_2d<f32>;
@group(0) @binding(5) var right_mask: texture_2d<f32>;
@group(0) @binding(6) var warp_lookup: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> Vertex {
    var vertex: Vertex;
    vertex.uv = vec2f(f32(index & 1u) * 2.0, f32(index >> 1u) * 2.0);
    vertex.position = vec4f(vertex.uv.x * 2.0 - 1.0, 1.0 - vertex.uv.y * 2.0, 0.0, 1.0);
    return vertex;
}

fn source(image: texture_2d<f32>, rect: vec4f, clip: vec4f, uv: vec2f, pattern: f32) -> vec4f {
    if any(uv < clip.xy) || any(uv > clip.xy + clip.zw) {
        return vec4f(0.0);
    }
    let point = (uv - rect.xy) / rect.zw;
    if any(point < vec2f(0.0)) || any(point > vec2f(1.0)) {
        return vec4f(0.0);
    }
    var pixel = textureSampleLevel(image, image_sampler, point, 0.0);
    if pattern > 0.0 {
        pixel = textureLoad(image, vec2i(min(i32(point.x * 8.0), 7), 0), 0);
    }
    return vec4f(pixel.rgb * pixel.a, pixel.a);
}

@fragment
fn fragment_main(vertex: Vertex) -> @location(0) vec4f {
    let uv = vertex.uv;
    var sample_uv = uv;
    var gain = 1.0;
    if params.patterns.z > 0.0 {
        let output_point = (uv - params.output_rect.xy) / params.output_rect.zw;
        let mapped = textureSampleLevel(warp_lookup, image_sampler, output_point, 0.0);
        if mapped.x < -0.5 {
            return vec4f(0.0);
        }
        if params.patterns.z > 1.5 {
            if mapped.a < 0.99 { return vec4f(0.0); }
            sample_uv = params.stage.xy + mapped.xy * params.stage.zw;
            gain = mapped.b;
        } else {
            sample_uv = params.output_rect.xy + mapped.xy * params.output_rect.zw;
        }
    }
    let point = (sample_uv - params.stage.xy) / params.stage.zw;
    let left = textureSampleLevel(left_mask, image_sampler, point, 0.0).r;
    let right = textureSampleLevel(right_mask, image_sampler, point, 0.0).r;
    let color = source(left_image, params.left_rect, params.left_clip, sample_uv, params.patterns.x) * params.weights.x * left
        + source(right_image, params.right_rect, params.right_clip, sample_uv, params.patterns.y) * params.weights.y * right;
    if params.color.w > 0.0 {
        var linear = select(color.rgb / 12.92, pow((color.rgb + 0.055) / 1.055, vec3f(2.4)), color.rgb > vec3f(0.04045));
        linear *= params.color.x;
        linear = (linear - 0.5) * params.color.y + 0.5;
        linear = pow(max(linear, vec3f(0.0)), vec3f(1.0 / params.color.z)) * params.rgb_gain.rgb;
        if params.weights.z > 0.0 {
            return vec4f(linear * gain, color.a);
        }
        return vec4f(pow(vec3f(gain), vec3f(1.0 / 2.2)) * select(linear * 12.92, 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055, linear > vec3f(0.0031308)), color.a);
    }
    if params.weights.z > 0.0 {
        let linear = select(color.rgb / 12.92, pow((color.rgb + 0.055) / 1.055, vec3f(2.4)), color.rgb > vec3f(0.04045));
        return vec4f(linear * gain, color.a);
    }
    return vec4f(color.rgb * pow(gain, 1.0 / 2.2), color.a);
}
