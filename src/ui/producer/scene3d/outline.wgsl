struct Box {
    left: atomic<u32>,
    top: atomic<u32>,
    right: atomic<u32>,
    bottom: atomic<u32>,
}
@group(0) @binding(0) var hits: texture_2d<u32>;
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var output: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(3) var<storage, read_write> bounds: Box;
@group(0) @binding(4) var<uniform> selected: u32;

@compute @workgroup_size(8,8)
fn outline(@builtin(global_invocation_id) tid:vec3u) {
    let q=tid.xy;
    let size=textureDimensions(hits);
    if any(q>=size) {return;}
    let id=textureLoad(hits,q,0).x;
    var color=textureLoad(image,q,0);
    let p=vec2i(q);
    if id!=0u && (any(q==vec2u(0)) || any(q+1u==size) ||
        textureLoad(hits,p+vec2i(1,0),0).x!=id || textureLoad(hits,p-vec2i(1,0),0).x!=id ||
        textureLoad(hits,p+vec2i(0,1),0).x!=id || textureLoad(hits,p-vec2i(0,1),0).x!=id) {
        color=vec4f(vec3f(182./255.),1);
        if id==selected {
            color=vec4f(1.,193./255.,93./255.,1);
            atomicMin(&bounds.left,q.x);
            atomicMin(&bounds.top,q.y);
            atomicMax(&bounds.right,q.x);
            atomicMax(&bounds.bottom,q.y);
        }
    }
    textureStore(output,q,color);
}
