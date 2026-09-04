struct Scene {
    view_projection: mat4x4<f32>,
    viewport_scale: vec2<f32>,
    outline_width: f32,
    use_outline: u32,
    color_scale: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: Scene;

struct Input {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(4) model_0: vec4<f32>,
    @location(5) model_1: vec4<f32>,
    @location(6) model_2: vec4<f32>,
    @location(7) model_3: vec4<f32>,
    @location(8) fill_color: vec4<f32>,
    @location(9) outline_color: vec4<f32>,
};

struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
};

struct DepthInput {
    @location(0) position: vec3<f32>,
    @location(4) model_0: vec4<f32>,
    @location(5) model_1: vec4<f32>,
    @location(6) model_2: vec4<f32>,
    @location(7) model_3: vec4<f32>,
};

@vertex
fn vs_depth(input: DepthInput) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(input.model_0, input.model_1, input.model_2, input.model_3);
    return scene.view_projection * model * vec4<f32>(input.position, 1.0);
}

@fragment
fn fs_depth() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

@vertex
fn vs_world(input: Input) -> Output {
    let model = mat4x4<f32>(input.model_0, input.model_1, input.model_2, input.model_3);
    let world = model * vec4<f32>(input.position, 1.0);
    var clip = scene.view_projection * world;

    if scene.outline_width > 0.0 {
        let axis_x = normalize(model[0].xyz);
        let axis_y = normalize(model[1].xyz);
        let axis_z = normalize(model[2].xyz);
        let world_normal = normalize(
            axis_x * input.normal.x + axis_y * input.normal.y + axis_z * input.normal.z
        );
        let clip_normal = (scene.view_projection * vec4<f32>(world_normal, 0.0)).xy;
        let normal_length = length(clip_normal);

        if normal_length > 0.00001 {
            let offset = (clip_normal / normal_length)
                * scene.viewport_scale
                * scene.outline_width
                * clip.w;
            clip = vec4<f32>(clip.xy + offset, clip.z, clip.w);
        }
    }
    var output: Output;
    output.position = clip;
    output.color = select(input.fill_color, input.outline_color, scene.use_outline != 0u)
        * scene.color_scale.x;
    return output;
}

@fragment
fn fs_world(input: Output) -> @location(0) vec4<f32> {
    return input.color;
}
