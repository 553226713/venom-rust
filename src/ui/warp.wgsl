struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}
// Preserve homogeneous W for perspective-correct four-corner interpolation.
@vertex fn vertex(@location(0) destination: vec3f, @location(1) uv: vec2f) -> Vertex {
    let clip = destination.xy * vec2f(2,-2) + vec2f(-1,1);
    return Vertex(vec4f(clip * destination.z,0,destination.z),uv);
}
@fragment fn fragment(v:Vertex) -> @location(0) vec2f {
    return v.uv;
}
