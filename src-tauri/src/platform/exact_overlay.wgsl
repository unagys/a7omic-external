struct Camera {
    view_projection: mat4x4<f32>,
};

struct Object {
    model: mat4x4<f32>,
};

struct Target {
    model: mat4x4<f32>,
    color: vec4<f32>,
    bone_count: u32,
    _padding_0: u32,
    _padding_1: u32,
    _padding_2: u32,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<uniform> object: Object;

@group(1) @binding(0) var<uniform> target_camera: Camera;
@group(1) @binding(1) var<uniform> skin_target: Target;
@group(1) @binding(2) var<storage, read> bones: array<mat4x4<f32>>;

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
    let clip = target_camera.view_projection * world;
    var output: SkinOutput;
    output.position = clip;
    output.color = skin_target.color;
    output.normal = normalize((skin_target.model * skinned_normal).xyz);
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
    return vec4<f32>(input.color.rgb * shade, input.color.a);
}
