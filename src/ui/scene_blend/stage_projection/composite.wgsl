struct Parameters {
    scene: vec4f,
    settings: vec4f,
};

@group(0) @binding(0) var<uniform> params: Parameters;
@group(0) @binding(1) var image_sampler: sampler;
@group(0) @binding(2) var image: texture_2d<f32>;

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

@fragment
fn fragment_main(vertex: Vertex) -> @location(0) vec4f {
    let uv = params.scene.xy + vertex.uv * params.scene.zw;
    var color = textureSampleLevel(image, image_sampler, uv, 0.0);
    if params.settings.x < 0.5 {
        color = vec4f(
            select(color.rgb * 12.92, 1.055 * pow(max(color.rgb, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, color.rgb > vec3f(0.0031308)),
            color.a,
        );
    }
    color.a = min(color.a, 1.0);
    return color;
}
