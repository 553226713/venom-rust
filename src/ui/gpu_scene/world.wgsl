struct Camera {
    matrix: mat4x4f,
    selected: u32,
    checker: u32,
    unfold: u32,
}
@group(0) @binding(0) var<uniform> camera: Camera;

struct Vertex {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) world: vec3f,
    @location(2) @interpolate(flat) id: u32,
    @location(3) @interpolate(flat) material: u32,
}
@vertex fn vertex(@location(0) point: vec3f, @location(1) uv: vec2f,
    @location(2) material: f32, @location(3) a: vec4f, @location(4) b: vec4f,
    @location(5) c: vec4f, @location(6) d: vec4f, @location(7) id: u32) -> Vertex {
    let p = mat4x4f(a,b,c,d) * vec4f(point,1);
    if camera.unfold != 0u {
        let chart = vec4f(uv*vec2f(2,-2)+vec2f(-1,1),0.5,1);
        return Vertex(camera.matrix*chart,uv,p.xyz,id,u32(material));
    }
    return Vertex(camera.matrix*p,uv,p.xyz,id,u32(material));
}

@fragment fn fragment(v: Vertex) -> @location(0) vec4f {
    return vec4f(v.world, 1.0);
}
