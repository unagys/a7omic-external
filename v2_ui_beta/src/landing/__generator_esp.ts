import * as THREE from "three";

/**begin generator style */
export function get_generator_style(color: string, text_size: number, opacity: number) {

  const __hex     = color.trim().replace(/^#/, "");
  const __value   = /^[0-9a-f]{6}$/i.test(__hex) ? Number.parseInt(__hex, 16) : 0xffffff;
  const __raw_rgb = [(__value >> 16) & 255, (__value >> 8) & 255, __value & 255];
  const __rgb     = __raw_rgb
    .map((channel) => Math.round(channel * 0.32 + 68));
  const __alpha   = Math.round(Math.min(100, Math.max(0, opacity)) * 2.55);
  const __size    = Math.min(16, Math.max(10, text_size * 0.875));

  return {

    color: `#${__rgb.map((channel) => channel.toString(16).padStart(2, "0")).join("")}`,
    fill_opacity: Math.round(__alpha * 0.08) / 255,
    label_color: `rgba(${__raw_rgb.join(", ")}, ${__alpha / 255})`,
    label_size: __size,
    opacity: __alpha / 255,
    outline_opacity: Math.round(__alpha * 0.72) / 255,
    progress_color: `rgba(${__raw_rgb.join(", ")}, ${__alpha / 255})`,
    progress_size: __size * 1.3,

  };

}

/**begin generator overlay */
export function add_generator_overlay(meshes: THREE.Mesh[], viewport: THREE.Vector2) {

  const __fill = new THREE.MeshBasicMaterial({

    depthFunc: THREE.GreaterDepth,
    depthWrite: false,
    forceSinglePass: true,
    side: THREE.DoubleSide,
    stencilFunc: THREE.NotEqualStencilFunc,
    stencilRef: 1,
    stencilWrite: true,
    stencilZPass: THREE.ReplaceStencilOp,
    transparent: true,

  });
  const __outline = new THREE.ShaderMaterial({

    depthTest: false,
    depthWrite: false,
    fragmentShader: `
      uniform vec3 color;
      uniform float alpha;
      void main() {
        gl_FragColor = vec4(color, alpha);
        #include <colorspace_fragment>
      }
    `,
    side: THREE.BackSide,
    stencilFunc: THREE.NotEqualStencilFunc,
    stencilRef: 1,
    stencilWrite: true,
    stencilZPass: THREE.ReplaceStencilOp,
    transparent: true,
    uniforms: {

      alpha: { value: 0 },
      color: { value: new THREE.Color() },
      viewport: { value: viewport },

    },
    vertexShader: `
      uniform vec2 viewport;
      void main() {
        vec4 clip = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        vec2 direction = (projectionMatrix * vec4(normalize(normalMatrix * normal), 0.0)).xy;
        direction /= max(length(direction), 0.0001);
        clip.xy += direction * (2.0 / viewport) * 1.55 * clip.w;
        gl_Position = clip;
      }
    `,

  });
  const __layers: THREE.Mesh[] = [];

  for (const __mesh of meshes) {
    const __materials = Array.isArray(__mesh.material) ? __mesh.material : [__mesh.material];

    for (const __material of __materials) {
      __material.stencilWrite = true;
      __material.stencilRef   = 1;
      __material.stencilZPass = THREE.ReplaceStencilOp;
    }
    for (const [index, material] of [__fill, __outline].entries()) {
      // share the exact geometry; the stencil removes internal part borders.
      const __layer = new THREE.Mesh(__mesh.geometry, material);

      __layer.renderOrder = 17 + index;
      __layer.visible     = false;
      __mesh.add(__layer);
      __layers.push(__layer);
    }
  }

  return {

    set_style(visible: boolean, color: string, opacity: number) {

      const __style = get_generator_style(color, 16, opacity * 100);

      __fill.color.set(__style.color);
      __fill.opacity                  = __style.fill_opacity;
      __outline.uniforms.color!.value.set(__style.color);
      __outline.uniforms.alpha!.value = __style.outline_opacity;
      for (const __layer of __layers) __layer.visible = visible;

    },

  };

}
