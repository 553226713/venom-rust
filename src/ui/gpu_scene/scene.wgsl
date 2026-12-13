struct Camera {
    matrix: mat4x4f,
    selected: u32,
    checker: u32,
    unfold: u32,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var albedo: texture_2d<f32>;
@group(1) @binding(1) var repeat_sampler: sampler;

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

struct Pixel {
    @location(0) uv: vec4f,
    @location(1) hit: vec2u,
    @location(2) color: vec4f,
}
@fragment fn fragment(v: Vertex) -> Pixel {
    let n = normalize(cross(dpdx(v.world),dpdy(v.world)));
    let shade = 0.46 + 0.54 * abs(dot(n,vec3f(-0.36,0.7,0.61)));
    var color = select(vec3f(120,147,175),vec3f(54,162,211),v.id==camera.selected)*shade/255.;
    if v.material == 2u && camera.checker == 0u {
        color = textureSampleLevel(albedo,repeat_sampler,v.uv,0.).rgb;
    } else if v.material != 0u {
        let tile = vec2i(floor(v.uv*10.));
        color = select(vec3f(0.5),vec3f(173,216,230)/255.,((tile.x+tile.y)&1)==0);
    }
    return Pixel(vec4f(v.uv,1,1),vec2u(v.id,bitcast<u32>(v.clip.z)),vec4f(color,1));
}
