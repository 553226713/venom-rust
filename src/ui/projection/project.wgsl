struct Params {
    inverse: mat4x4f,
    peer: mat4x4f,
    calibrated: u32,
    resolve: u32,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var hits: texture_2d<u32>;
@group(0) @binding(2) var uv: texture_2d<f32>;
@group(0) @binding(3) var other: texture_2d<u32>;
@group(0) @binding(4) var lookup: texture_2d<f32>;
@group(0) @binding(5) var<storage,read_write> weights: array<f32>;
@group(0) @binding(6) var result: texture_storage_2d<rgba16float,write>;

fn edge(q:vec2f)->f32 {
    let m=min(q,1.-q);
    let d=max(min(m.x,m.y),0.0001);
    return d*d;
}
@compute @workgroup_size(8,8)
fn project(@builtin(global_invocation_id) tid:vec3u) {
    let xy=tid.xy;
    let size=textureDimensions(hits);
    if any(xy>=size) {return;}
    let i=xy.y*size.x+xy.x;
    var q=(vec2f(xy)+0.5)/vec2f(size);
    if p.calibrated!=0u {q=textureLoad(lookup,xy,0).xy;}
    if any(q<vec2f(0)) || any(q>=vec2f(1)) {return;}
    let k=vec2u(q*vec2f(size));
    let hit=textureLoad(hits,k,0).xy;
    if hit.x==0u {return;}
    if p.resolve!=0u {
        let own=edge(q);
        textureStore(result,xy,vec4f(textureLoad(uv,k,0).xy,own/(own+weights[i]),1.));
        return;
    }
    let world=p.inverse*vec4f(q*vec2f(2,-2)+vec2f(-1,1),bitcast<f32>(hit.y),1);
    let clip=p.peer*(world/world.w);
    if clip.z<=0. || clip.w<=0. {return;}
    let point=clip.xyz/clip.w;
    let dest=point.xy*vec2f(0.5,-0.5)+0.5;
    if any(dest<vec2f(0)) || any(dest>=vec2f(1)) {return;}
    let peer=textureLoad(other,vec2u(dest*vec2f(textureDimensions(other))),0).xy;
    if peer.x==hit.x && abs(bitcast<f32>(peer.y)-point.z)<=0.0001 {
        weights[i]+=edge(dest);
    }
}
