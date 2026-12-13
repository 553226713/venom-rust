struct Parameters {
    projector: mat4x4f,
    rects: array<vec4f, 4>,
    clips: array<vec4f, 4>,
    weights: vec4f,
    patterns: vec4f,
    adds: vec4f,
    color: vec4f,
    rgb_gain: vec4f,
    edge_widths: vec4f,
    edge_gammas: vec4f,
    black: vec4f,
    black_settings: vec4f,
    reduction: vec4f,
    scene: vec4f,
    flags: vec4f,
};

@group(0) @binding(0) var<uniform> params: Parameters;
@group(0) @binding(1) var image_sampler: sampler;
@group(0) @binding(2) var image0: texture_2d<f32>;
@group(0) @binding(3) var image1: texture_2d<f32>;
@group(0) @binding(4) var image2: texture_2d<f32>;
@group(0) @binding(5) var image3: texture_2d<f32>;
@group(0) @binding(6) var mask0: texture_2d<f32>;
@group(0) @binding(7) var mask1: texture_2d<f32>;
@group(0) @binding(8) var mask2: texture_2d<f32>;
@group(0) @binding(9) var mask3: texture_2d<f32>;
@group(0) @binding(10) var output_mask: texture_2d<f32>;
@group(0) @binding(11) var warp_lookup: texture_2d<f32>;
@group(0) @binding(12) var weight_map: texture_2d<f32>;
@group(0) @binding(13) var test_pattern: texture_2d<f32>;
@group(0) @binding(14) var world_map: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> Vertex {
    var vertex: Vertex;
    vertex.uv = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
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

fn layer(
    image: texture_2d<f32>,
    mask: texture_2d<f32>,
    rect: vec4f,
    clip: vec4f,
    weight: f32,
    pattern: f32,
    uv: vec2f,
) -> vec4f {
    let mask_value = textureSampleLevel(mask, image_sampler, uv, 0.0).r;
    return source(image, rect, clip, uv, pattern) * weight * mask_value;
}

fn over(top: vec4f, bottom: vec4f) -> vec4f {
    return top + bottom * (1.0 - top.a);
}

fn srgb_to_linear(color: vec3f) -> vec3f {
    return select(
        color / 12.92,
        pow((color + 0.055) / 1.055, vec3f(2.4)),
        color > vec3f(0.04045),
    );
}

fn curve(position: f32, gamma: f32) -> f32 {
    if position < 0.5 {
        return 0.5 * pow(2.0 * position, gamma);
    }
    return 1.0 - 0.5 * pow(2.0 * (1.0 - position), gamma);
}

fn attenuation(uv: vec2f) -> f32 {
    var alpha = 1.0;
    if params.edge_widths.x > 0.0 {
        alpha *= curve(clamp(uv.x / params.edge_widths.x, 0.0, 1.0), params.edge_gammas.x);
    }
    if params.edge_widths.y > 0.0 {
        alpha *= curve(clamp((1.0 - uv.x) / params.edge_widths.y, 0.0, 1.0), params.edge_gammas.y);
    }
    if params.edge_widths.z > 0.0 {
        alpha *= curve(clamp(uv.y / params.edge_widths.z, 0.0, 1.0), params.edge_gammas.z);
    }
    if params.edge_widths.w > 0.0 {
        alpha *= curve(clamp((1.0 - uv.y) / params.edge_widths.w, 0.0, 1.0), params.edge_gammas.w);
    }
    return alpha;
}

fn smooth01(value: f32) -> f32 {
    return value * value * (3.0 - 2.0 * value);
}

fn black_lift(uv: vec2f) -> f32 {
    let alpha = attenuation(uv);
    var factor = alpha + (smooth01(alpha) - alpha) * params.black_settings.x;
    let distances = vec4f(uv.x, 1.0 - uv.x, uv.y, 1.0 - uv.y);
    let feather = max(params.black_settings.x, 0.001);
    for (var i = 0u; i < 4u; i += 1u) {
        let width = params.edge_widths[i];
        let reduction = params.reduction[i];
        if width > 0.0 && reduction > 0.0 {
            let t = clamp((1.0 - distances[i] / width) / feather, 0.0, 1.0);
            factor *= 1.0 - reduction * smooth01(t);
        }
    }
    return factor * alpha;
}

@fragment
fn fragment_main(vertex: Vertex) -> @location(0) vec4f {
    let world_size = vec2i(textureDimensions(world_map));
    let world_pixel = clamp(vec2i(vertex.position.xy), vec2i(0), world_size - 1);
    let world = textureLoad(world_map, world_pixel, 0);
    if world.a < 0.5 {
        return vec4f(0.0);
    }

    let clip = params.projector * vec4f(world.xyz, 1.0);
    if clip.w <= 0.0 {
        return vec4f(0.0);
    }
    let output_uv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    if any(output_uv < vec2f(0.0)) || any(output_uv > vec2f(1.0)) {
        return vec4f(0.0);
    }

    let map = textureSampleLevel(weight_map, image_sampler, output_uv, 0.0);
    if map.a < 0.5 {
        return vec4f(0.0);
    }
    var content_uv = output_uv;
    if params.flags.y > 0.5 {
        let warp = textureSampleLevel(warp_lookup, image_sampler, output_uv, 0.0);
        if any(warp.xy < vec2f(0.0)) || any(warp.xy > vec2f(1.0)) {
            return vec4f(0.0);
        }
        content_uv = warp.xy;
    }

    var color = vec4f(0.0);
    let count = u32(params.flags.w + 0.5);
    if count > 0u {
        let current = layer(image0, mask0, params.rects[0], params.clips[0], params.weights.x, params.patterns.x, content_uv);
        if params.adds.x > 0.5 { color += current; } else { color = over(current, color); }
    }
    if count > 1u {
        let current = layer(image1, mask1, params.rects[1], params.clips[1], params.weights.y, params.patterns.y, content_uv);
        if params.adds.y > 0.5 { color += current; } else { color = over(current, color); }
    }
    if count > 2u {
        let current = layer(image2, mask2, params.rects[2], params.clips[2], params.weights.z, params.patterns.z, content_uv);
        if params.adds.z > 0.5 { color += current; } else { color = over(current, color); }
    }
    if count > 3u {
        let current = layer(image3, mask3, params.rects[3], params.clips[3], params.weights.w, params.patterns.w, content_uv);
        if params.adds.w > 0.5 { color += current; } else { color = over(current, color); }
    }

    var coverage = 1.0;
    if params.flags.z > 0.5 {
        coverage = textureSampleLevel(output_mask, image_sampler, output_uv, 0.0).r;
    }
    if params.flags.x > 0.5 {
        let pattern = textureSampleLevel(test_pattern, image_sampler, output_uv, 0.0);
        color = vec4f(pattern.rgb, 1.0);
    }

    var linear = srgb_to_linear(color.rgb);
    if params.color.w > 0.0 {
        linear *= params.color.x;
        linear = (linear - 0.5) * params.color.y + 0.5;
        linear = pow(max(linear, vec3f(0.0)), vec3f(1.0 / params.color.z)) * params.rgb_gain.rgb;
    }
    let alpha = attenuation(output_uv);
    let lift = black_lift(output_uv);
    linear = linear * alpha * coverage + params.black.rgb * lift;
    let blend = select(map.b, 1.0, params.flags.x > 0.5);
    return vec4f(linear * blend, coverage * blend);
}
