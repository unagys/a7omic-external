export const __laser_vertex_shader = /* glsl */ `
  precision highp float;

  attribute vec3 position;

  void main() {
    gl_Position = vec4(position, 1.0);
  }
`;

export const __laser_fragment_shader = /* glsl */ `
  #ifdef GL_ES
  #extension GL_OES_standard_derivatives : enable
  #endif

  precision highp float;
  precision mediump int;

  uniform float iTime;
  uniform vec3 iResolution;
  uniform vec4 iMouse;
  uniform float uWispDensity;
  uniform float uTiltScale;
  uniform float uFlowTime;
  uniform float uFogTime;
  uniform float uBeamXFrac;
  uniform float uBeamYFrac;
  uniform float uFlowSpeed;
  uniform float uVLenFactor;
  uniform float uHLenFactor;
  uniform float uHRightFactor;
  uniform float uVerticalMix;
  uniform float uFogIntensity;
  uniform float uFogScale;
  uniform float uWSpeed;
  uniform float uWIntensity;
  uniform float uFlowStrength;
  uniform float uDecay;
  uniform float uFalloffStart;
  uniform float uFogFallSpeed;
  uniform vec3 uColor;
  uniform float uFade;
  uniform vec4 uBgColor;

  #define PI 3.14159265359
  #define TWO_PI 6.28318530718
  #define EPS 1e-6
  #define EDGE_SOFT (DT_LOCAL * 4.0)
  #define DT_LOCAL 0.0038
  #define TAP_RADIUS 6
  #define R_H 150.0
  #define R_V 150.0
  #define FLARE_HEIGHT 16.0
  #define FLARE_AMOUNT 8.0
  #define FLARE_EXP 2.0
  #define TOP_FADE_START 0.1
  #define TOP_FADE_EXP 1.0
  #define FLOW_PERIOD 0.5
  #define FLOW_SHARPNESS 1.5

  #define W_BASE_X 1.5
  #define W_LAYER_GAP 0.25
  #define W_LANES 10
  #define W_SIDE_DECAY 0.5
  #define W_HALF 0.01
  #define W_AA 0.15
  #define W_CELL 20.0
  #define W_SEG_MIN 0.01
  #define W_SEG_MAX 0.55
  #define W_CURVE_AMOUNT 15.0
  #define W_CURVE_RANGE (FLARE_HEIGHT - 3.0)
  #define W_BOTTOM_EXP 10.0

  #define FOG_ON 1
  #define FOG_CONTRAST 1.2
  #define FOG_SPEED_U 0.1
  #define FOG_SPEED_V -0.1
  #define FOG_OCTAVES 5
  #define FOG_BOTTOM_BIAS 0.8
  #define FOG_TILT_TO_MOUSE 0.05
  #define FOG_TILT_DEADZONE 0.01
  #define FOG_TILT_MAX_X 0.35
  #define FOG_TILT_SHAPE 1.5
  #define FOG_BEAM_MIN 0.0
  #define FOG_BEAM_MAX 0.75
  #define FOG_MASK_GAMMA 0.5
  #define FOG_EXPAND_SHAPE 12.2
  #define FOG_EDGE_MIX 0.5

  #define HFOG_EDGE_START 0.20
  #define HFOG_EDGE_END 0.98
  #define HFOG_EDGE_GAMMA 1.4
  #define HFOG_Y_RADIUS 25.0
  #define HFOG_Y_SOFT 60.0

  #define EDGE_X0 0.22
  #define EDGE_X1 0.995
  #define EDGE_X_GAMMA 1.25
  #define EDGE_LUMA_T0 0.0
  #define EDGE_LUMA_T1 2.0
  #define DITHER_STRENGTH 1.0

  float g(float value) {
    return value <= 0.00031308
      ? 12.92 * value
      : 1.055 * pow(value, 1.0 / 2.4) - 0.055;
  }

  float h_21(vec2 point) {
    point = fract(point * vec2(123.34, 456.21));
    point += dot(point, point + 34.123);

    return fract(point.x * point.y);
  }

  float value_noise(vec2 point) {
    vec2 cell = floor(point);
    vec2 local = fract(point);
    float a = h_21(cell);
    float b = h_21(cell + vec2(1.0, 0.0));
    float c = h_21(cell + vec2(0.0, 1.0));
    float d = h_21(cell + vec2(1.0, 1.0));
    vec2 smooth_local = local * local * (3.0 - 2.0 * local);

    return mix(mix(a, b, smooth_local.x), mix(c, d, smooth_local.x), smooth_local.y);
  }

  float fbm_2(vec2 point) {
    float value = 0.0;
    float amplitude = 0.6;
    mat2 turn = mat2(0.86, 0.5, -0.5, 0.86);

    for (int index = 0; index < FOG_OCTAVES; ++index) {
      value += amplitude * value_noise(point);
      point = turn * point * 2.03 + 17.1;
      amplitude *= 0.52;
    }

    return value;
  }

  float range_gate(float value, float length) {
    float start = smoothstep(0.0, 0.01, value);
    float end = 1.0 - smoothstep(length, length + 0.01, value);

    return max(0.0, start * end);
  }

  float triangle_01(float value) {
    float local = fract(value);

    return 1.0 - abs(local * 2.0 - 1.0);
  }

  float tau_weight(float value, float minimum, float maximum) {
    float start = smoothstep(minimum, minimum + EDGE_SOFT, value);
    float end = 1.0 - smoothstep(maximum - EDGE_SOFT, maximum, value);

    return max(0.0, start * end);
  }

  float flare_y(float value) {
    float amount = clamp(
      1.0 - clamp(value, 0.0, FLARE_HEIGHT) / max(FLARE_HEIGHT, 1e-6),
      0.0,
      1.0
    );

    return pow(amount, FLARE_EXP);
  }

  float beam_strength(vec2 point, vec2 source, float power) {
    float distance_to_source = distance(point, source);
    float falloff = power * uFalloffStart;
    float ratio = (falloff * falloff) / (distance_to_source * distance_to_source + 1e-6);

    return power * min(1.0, ratio);
  }

  float anisotropic_beam_strength(vec2 point, vec2 source, float power, vec2 scale) {
    vec2 distance_to_source = point - source;
    float distance_squared = (
      distance_to_source.x * distance_to_source.x / (scale.x * scale.x)
      + distance_to_source.y * distance_to_source.y / (scale.y * scale.y)
    );
    float falloff = power * uFalloffStart;
    float ratio = (falloff * falloff) / (distance_squared + 1e-6);

    return power * min(1.0, ratio);
  }

  float vertical_wisps(vec2 uv, float top_fade) {
    float y = uv.y;
    float y_flow = (y + uFlowTime * uWSpeed) / W_CELL;
    float density_raw = clamp(uWispDensity, 0.0, 2.0);
    float density = density_raw <= 0.0 ? 1.0 : density_raw;
    float lane_count_float = floor(float(W_LANES) * min(density, 1.0) + 0.5);
    int lane_count = int(max(1.0, lane_count_float));
    float sparse_probability = min(density, 1.0);
    float extra_probability = max(density - 1.0, 0.0);
    float flare_mask = flare_y(max(y, 0.0));
    float range_mask = clamp(
      1.0 - y / max(W_CURVE_RANGE, 1e-6),
      0.0,
      1.0
    );
    float curve_mask = flare_mask * range_mask;
    float x_scale = 1.0 + FLARE_AMOUNT * 15.0 * 0.05 * curve_mask;
    float screen_y = clamp(y / R_V, 0.0, 1.0);
    float bottom_gain = pow(1.0 - screen_y, W_BOTTOM_EXP);
    float sum = 0.0;

    for (int side = 0; side < 2; ++side) {
      float sign_value = side == 0 ? -1.0 : 1.0;

      for (int index = 0; index < W_LANES; ++index) {
        if (index >= lane_count) {
          break;
        }

        float offset = W_BASE_X + float(index) * W_LAYER_GAP;
        float center_x = sign_value * offset * x_scale;
        float distance_x = abs(uv.x - center_x);
        float lateral = 1.0 - smoothstep(W_HALF, W_HALF + W_AA, distance_x);
        float amplitude = exp(-offset * W_SIDE_DECAY);
        float seed = h_21(vec2(offset, sign_value * 17.0));
        float shifted_flow = y_flow + seed * 7.0;
        float cell = floor(shifted_flow);
        float local_y = fract(shifted_flow);
        float segment = mix(
          W_SEG_MIN,
          W_SEG_MAX,
          h_21(vec2(cell, offset * 2.3))
        );
        float sparse_random = h_21(vec2(cell, offset + sign_value * 31.0));
        float segment_gate = range_gate(local_y, segment)
          * step(sparse_random, sparse_probability);

        if (extra_probability > 0.0) {
          float extra_random = h_21(vec2(
            cell * 3.1 + 7.0,
            offset * 5.3 + sign_value * 13.0
          ));
          float shifted_local = fract(local_y + 0.5);
          segment_gate += range_gate(shifted_local, segment * 0.9)
            * step(extra_random, extra_probability);
        }

        sum += amplitude * lateral * segment_gate;
      }
    }

    float span = smoothstep(-3.0, 0.0, y)
      * (1.0 - smoothstep(R_V - 6.0, R_V, y));

    return uWIntensity * sum * top_fade * bottom_gain * span;
  }

  void main_image(out vec4 fragment_color, in vec2 fragment) {
    vec2 center = iResolution.xy * 0.5;
    float inverse_width = 1.0 / max(center.x, 1.0);
    float scale = 512.0 / iResolution.x * 0.4;
    vec2 uv = (fragment - center) * scale;
    vec2 offset = vec2(
      uBeamXFrac * iResolution.x * scale,
      uBeamYFrac * iResolution.y * scale
    );
    vec2 centered_uv = uv - offset;
    float horizontal_light = 0.0;
    float vertical_light = 0.0;
    float base_phase = 1.5 * PI + uDecay * 0.5;
    float tau_minimum = base_phase - uDecay;
    float tau_maximum = base_phase;
    float horizontal_side_factor = centered_uv.x > 0.0
      ? max(uHRightFactor, 0.01)
      : 1.0;
    float horizontal_curve = clamp(
      centered_uv.x / (R_H * uHLenFactor * horizontal_side_factor),
      -1.0,
      1.0
    );
    float horizontal_tau = clamp(
      TWO_PI - acos(horizontal_curve),
      tau_minimum,
      tau_maximum
    );

    for (int index = -TAP_RADIUS; index <= TAP_RADIUS; ++index) {
      float tau = horizontal_tau + float(index) * DT_LOCAL;
      float weight = tau_weight(tau, tau_minimum, tau_maximum);

      if (weight <= 0.0) {
        continue;
      }

      float speed = max(abs(sin(tau)), 0.02);
      float normalized = clamp(
        (base_phase - tau) / max(uDecay, 1e-6),
        0.0,
        1.0
      );
      float envelope = pow(1.0 - abs(normalized * 2.0 - 1.0), 0.8);
      float source_x = R_H * uHLenFactor * cos(tau);
      source_x *= source_x > 0.0 ? max(uHRightFactor, 0.01) : 1.0;
      vec2 source = vec2(source_x, 0.0);
      horizontal_light += weight
        * beam_strength(centered_uv, source, envelope * speed);
    }

    float y_pixel = centered_uv.y;
    float vertical_curve = clamp(
      -y_pixel / (R_V * uVLenFactor),
      -1.0,
      1.0
    );
    float vertical_tau = clamp(
      TWO_PI - acos(vertical_curve),
      tau_minimum,
      tau_maximum
    );

    for (int index = -TAP_RADIUS; index <= TAP_RADIUS; ++index) {
      float tau = vertical_tau + float(index) * DT_LOCAL;
      float weight = tau_weight(tau, tau_minimum, tau_maximum);

      if (weight <= 0.0) {
        continue;
      }

      float base_y = -R_V * cos(tau);
      float screen = clamp(base_y / R_V, 0.0, 1.0);
      float speed = max(abs(sin(tau)), 0.02);
      float envelope = pow(1.0 - screen, 0.6) * speed;
      float cap = 1.0 - smoothstep(TOP_FADE_START, 1.0, screen);
      cap = pow(cap, TOP_FADE_EXP);
      envelope *= cap;

      float phase = screen / max(FLOW_PERIOD, 1e-6)
        + uFlowTime * uFlowSpeed;
      float flow = pow(triangle_01(phase), FLOW_SHARPNESS);
      envelope *= mix(1.0 - uFlowStrength, 1.0, flow);

      float point_y = -R_V * uVLenFactor * cos(tau);
      float flare = pow(
        smoothstep(FLARE_HEIGHT, 0.0, point_y),
        FLARE_EXP
      );
      float width = 1.0 + FLARE_AMOUNT * flare;
      vec2 spread = vec2(width, 1.0);
      vec2 source = vec2(0.0, point_y);
      float mask = step(0.0, point_y);
      vertical_light += weight * anisotropic_beam_strength(
        centered_uv,
        source,
        mask * envelope,
        spread
      );
    }

    float screen_y = clamp(y_pixel / R_V, 0.0, 1.0);
    float top_fade = pow(
      1.0 - smoothstep(TOP_FADE_START, 1.0, screen_y),
      TOP_FADE_EXP
    );
    float light = horizontal_light + vertical_light * top_fade * uVerticalMix;
    float wisps = vertical_wisps(vec2(centered_uv.x, y_pixel), top_fade);
    float fog = 0.0;

    #if FOG_ON
    vec2 fog_uv = centered_uv * uFogScale;
    float mouse_active = step(1.0, length(iMouse.xy));
    float normalized_mouse_x = (
      (iMouse.x - center.x) * inverse_width
    ) * mouse_active;
    float mouse_amount = abs(normalized_mouse_x);
    float tilt_amount = mix(
      mouse_amount,
      pow(mouse_amount, FOG_TILT_SHAPE),
      0.35
    );
    float tilt = sign(normalized_mouse_x)
      * tilt_amount
      * uTiltScale;
    tilt = clamp(tilt, -FOG_TILT_MAX_X, FOG_TILT_MAX_X);

    vec2 direction = normalize(vec2(tilt, 1.0));
    fog_uv += uFogTime * uFogFallSpeed * direction;
    vec2 perpendicular = vec2(-direction.y, direction.x);
    fog_uv += perpendicular * (
      0.08 * sin(
        dot(centered_uv, perpendicular) * 0.08
        + uFogTime * 0.9
      )
    );
    float noise = fbm_2(
      fog_uv
      + vec2(
        fbm_2(fog_uv + vec2(7.3, 2.1)),
        fbm_2(fog_uv + vec2(-3.7, 5.9))
      ) * 0.6
    );
    noise = pow(clamp(noise, 0.0, 1.0), FOG_CONTRAST);

    float pixel_width = 1.0 / max(iResolution.y, 1.0);
    #ifdef GL_OES_standard_derivatives
    float light_width = max(fwidth(light), pixel_width);
    #else
    float light_width = pixel_width;
    #endif

    float beam_mask_base = pow(
      smoothstep(
        FOG_BEAM_MIN - light_width,
        FOG_BEAM_MAX + light_width,
        light
      ),
      FOG_MASK_GAMMA
    );
    float beam_mask = 1.0 - pow(
      1.0 - beam_mask_base,
      FOG_EXPAND_SHAPE
    );
    beam_mask = mix(
      beam_mask * beam_mask_base,
      beam_mask,
      FOG_EDGE_MIX
    );
    float y_proximity = 1.0 - smoothstep(
      HFOG_Y_RADIUS,
      HFOG_Y_RADIUS + HFOG_Y_SOFT,
      abs(y_pixel)
    );
    float fog_edge_x = abs(
      (fragment.x - center.x) * inverse_width
    );
    float horizontal_edge = 1.0 - smoothstep(
      HFOG_EDGE_START,
      HFOG_EDGE_END,
      fog_edge_x
    );
    horizontal_edge = pow(
      clamp(horizontal_edge, 0.0, 1.0),
      HFOG_EDGE_GAMMA
    );
    float horizontal_weight = mix(
      1.0,
      horizontal_edge,
      clamp(y_proximity, 0.0, 1.0)
    );
    float bottom_bias = mix(
      1.0,
      1.0 - screen_y,
      FOG_BOTTOM_BIAS
    );
    float browser_fog_intensity = uFogIntensity * 1.8;
    float radial_fade = 1.0 - smoothstep(
      0.0,
      0.7,
      length(centered_uv) / 120.0
    );
    fog = noise
      * browser_fog_intensity
      * bottom_bias
      * beam_mask
      * horizontal_weight
      * radial_fade;
    #endif

    float scene_light = light + fog;
    float dither = (h_21(fragment) - 0.5) * (DITHER_STRENGTH / 255.0);
    float tone = g(scene_light + wisps);
    vec3 color = tone * uColor + dither;
    float alpha = clamp(
      g(
        light
        + wisps * 0.6
      ) + dither * 0.6,
      0.0,
      1.0
    );
    float normalized_edge_x = abs(
      (fragment.x - center.x) * inverse_width
    );
    float x_fade = pow(
      clamp(
        1.0 - smoothstep(EDGE_X0, EDGE_X1, normalized_edge_x),
        0.0,
        1.0
      ),
      EDGE_X_GAMMA
    );
    float scene = scene_light + max(0.0, wisps) * 0.5;
    float highlight = smoothstep(
      EDGE_LUMA_T0,
      EDGE_LUMA_T1,
      scene
    );
    float edge_mask = mix(x_fade, 1.0, highlight);
    color *= edge_mask;
    alpha *= edge_mask;
    color *= uFade;
    alpha *= uFade;

    float background_alpha = clamp(uBgColor.a, 0.0, 1.0);
    float effect_alpha = clamp(alpha, 0.0, 1.0);
    float output_alpha = effect_alpha
      + background_alpha * (1.0 - effect_alpha);
    vec3 output_color = (
      color * effect_alpha
      + uBgColor.rgb * background_alpha * (1.0 - effect_alpha)
    ) / max(output_alpha, 1e-6);
    fragment_color = vec4(output_color, output_alpha);
  }

  void main() {
    vec4 fragment_color;
    main_image(fragment_color, gl_FragCoord.xy);
    gl_FragColor = fragment_color;
  }
`;
