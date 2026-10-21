export type context_point = {
  x: number;
  y: number;
};

export type frame_state = {
  height: number;
  width: number;
  x: number;
  y: number;
};

export const __ease = [0.22, 1, 0.36, 1] as const;

const __frame_default_height = 614;
const __frame_default_width  = 560;
const __frame_min_height     = 420;
const __frame_min_width      = 440;
export const __frame_padding = 16;

export const __properties_default = 210;
export const __properties_min     = 130;
export const __properties_offset  = 258;

export const __context_width = 218;
const __context_height       = 160;
const __context_padding      = 12;

export const __script_gap       = 12;
export const __script_max_width = 480;
export const __script_min_width = 320;

/**begin clamp */
export function clamp(value: number, min: number, max: number) {

  return Math.min(Math.max(value, min), Math.max(min, max));

}

/**begin constrain frame */
export function constrain_frame(frame: frame_state) {

  const __max_width  = Math.max(320, window.innerWidth - __frame_padding * 2);
  const __max_height = Math.max(280, window.innerHeight - __frame_padding * 2);
  const __min_width  = Math.min(__frame_min_width, __max_width);
  const __min_height = Math.min(__frame_min_height, __max_height);
  const __width      = clamp(frame.width, __min_width, __max_width);
  const __height     = clamp(frame.height, __min_height, __max_height);
  const __max_x      = Math.max(0, (window.innerWidth - __width) / 2 - __frame_padding);
  const __max_y      = Math.max(0, (window.innerHeight - __height) / 2 - __frame_padding);

  return {
    height: __height,
    width: __width,
    x: clamp(frame.x, -__max_x, __max_x),
    y: clamp(frame.y, -__max_y, __max_y)
  };

}

/**begin initial frame */
export function get_initial_frame() {

  return constrain_frame({
    height: __frame_default_height,
    width: __frame_default_width,
    x: 0,
    y: 0
  });

}

/**begin resize frame */
export function resize_frame(frame: frame_state, width_delta: number, height_delta: number) {

  const __left       = (window.innerWidth - frame.width) / 2 + frame.x;
  const __top        = (window.innerHeight - frame.height) / 2 + frame.y;
  const __max_width  = Math.max(320, window.innerWidth - __frame_padding - __left);
  const __max_height = Math.max(280, window.innerHeight - __frame_padding - __top);
  const __min_width  = Math.min(__frame_min_width, __max_width);
  const __min_height = Math.min(__frame_min_height, __max_height);
  const __width      = clamp(frame.width + width_delta, __min_width, __max_width);
  const __height     = clamp(frame.height + height_delta, __min_height, __max_height);

  return constrain_frame({
    height: __height,
    width: __width,
    x: __left - (window.innerWidth - __width) / 2,
    y: __top - (window.innerHeight - __height) / 2
  });

}

/**begin context position */
export function get_context_position(point: context_point): context_point {

  const __x = clamp(point.x, __context_padding, window.innerWidth - __context_width - __context_padding);
  const __y = clamp(point.y, __context_padding, window.innerHeight - __context_height - __context_padding);

  return {
    x: __x,
    y: __y
  };

}
