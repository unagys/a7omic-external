struct Camera {
    view_projection: mat4x4<f32>,
    viewport_scale: vec2<f32>,
    _padding: vec2<f32>,
};

struct Object {
    model: mat4x4<f32>,
};

struct Target {
    model: mat4x4<f32>,
    color: vec4<f32>,
    bone_count: u32,
    outline_width: f32,
    unlit_outline: u32,
    _padding_2: u32,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<uniform> object: Object;

@group(1) @binding(0) var<uniform> target_camera: Camera;
@group(1) @binding(1) var<uniform> skin_target: Target;
@group(1) @binding(2) var<storage, read> bones: array<mat4x4<f32>>;
@group(2) @binding(0) var world_depth: texture_depth_2d;

struct DepthInput {
    @location(0) position: vec3<f32>,
};

struct SkinInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) joints: vec4<u32>,
    @location(3) weights: vec4<f32>,
};

struct SkinOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) world_position: vec3<f32>,
    @location(3) depth: f32,
};

@vertex
fn vs_depth(input: DepthInput) -> @builtin(position) vec4<f32> {
    return camera.view_projection * object.model * vec4<f32>(input.position, 1.0);
}

fn bone(index: u32) -> mat4x4<f32> {
    return bones[min(index, skin_target.bone_count - 1u)];
}

@vertex
fn vs_skin(input: SkinInput) -> SkinOutput {
    let source = vec4<f32>(input.position, 1.0);
    let source_normal = vec4<f32>(input.normal, 0.0);
    let total = dot(input.weights, vec4<f32>(1.0));
    var skinned = source;
    var skinned_normal = source_normal;
    if total > 0.00001 {
        skinned =
            (bone(input.joints.x) * source) * input.weights.x +
            (bone(input.joints.y) * source) * input.weights.y +
            (bone(input.joints.z) * source) * input.weights.z +
            (bone(input.joints.w) * source) * input.weights.w;
        skinned_normal =
            (bone(input.joints.x) * source_normal) * input.weights.x +
            (bone(input.joints.y) * source_normal) * input.weights.y +
            (bone(input.joints.z) * source_normal) * input.weights.z +
            (bone(input.joints.w) * source_normal) * input.weights.w;
    }
    let world = skin_target.model * skinned;
    var clip = target_camera.view_projection * world;
    let world_normal = normalize((skin_target.model * skinned_normal).xyz);

    if skin_target.outline_width > 0.0 {
        let clip_normal = (target_camera.view_projection * vec4<f32>(world_normal, 0.0)).xy;
        let normal_length = length(clip_normal);

        if normal_length > 0.00001 {
            clip = vec4<f32>(
                clip.xy
                    + (clip_normal / normal_length)
                    * target_camera.viewport_scale
                    * skin_target.outline_width
                    * clip.w,
                clip.z,
                clip.w,
            );
        }
    }
    var output: SkinOutput;
    output.position = clip;
    output.color = skin_target.color;
    output.normal = world_normal;
    output.world_position = world.xyz;
    output.depth = clip.z / clip.w;
    return output;
}

@fragment
fn fs_skin(input: SkinOutput) -> @location(0) vec4<f32> {
    let face_normal = normalize(cross(dpdx(input.world_position), dpdy(input.world_position)));
    let smooth_normal = normalize(input.normal);
    let aligned_face = select(-face_normal, face_normal, dot(face_normal, smooth_normal) >= 0.0);
    let normal = normalize(aligned_face * 0.35 + smooth_normal * 0.65);
    let light = normalize(vec3<f32>(0.35, 0.8, 0.48));
    let diffuse = abs(dot(normal, light));
    let depth = clamp(input.depth, 0.0, 1.0);
    let shade = 0.42 + diffuse * 0.48 + (1.0 - depth) * 0.1;
    if skin_target.unlit_outline != 0u && skin_target.outline_width > 0.0 {
        return input.color;
    }
    return vec4<f32>(input.color.rgb * shade, input.color.a);
}

@fragment
fn fs_silhouette(input: SkinOutput) -> @location(0) vec4<f32> {
    let wall = textureLoad(world_depth, vec2<i32>(input.position.xy), 0);
    if input.position.z >= wall - 0.00001 {
        discard;
    }
    return input.color;
}
