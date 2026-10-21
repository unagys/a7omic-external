import * as THREE from "three";
import { describe, expect, it } from "vitest";

import { add_generator_overlay, get_generator_style } from "../../../../src/landing/previews/__generator_esp";

describe("generator bare label", () => {

  it("matches the native palette, opacity, and compact type scale", () => {

    const __style = get_generator_style("#478AF7", 16, 100);

    expect(__style.color).toBe("#5b7093");
    expect(__style.label_size).toBe(14);
    expect(__style.progress_size).toBeCloseTo(18.2);
    expect(__style.outline_opacity).toBe(184 / 255);
    expect(__style.fill_opacity).toBe(20 / 255);
    expect(__style.label_color).toBe("rgba(71, 138, 247, 1)");
    expect(__style.progress_color).toBe("rgba(71, 138, 247, 1)");

  });

  it("keeps custom colors and opacity while bounding text size", () => {

    expect(get_generator_style("#FF0000", 100, 200).color).toBe("#964444");
    expect(get_generator_style("#FF0000", 100, 200).label_size).toBe(16);
    expect(get_generator_style("#478AF7", 2, -10).label_size).toBe(10);
    expect(get_generator_style("#478AF7", 16, 0).outline_opacity).toBe(0);
    expect(get_generator_style("#478AF7", 16, 0).fill_opacity).toBe(0);
    expect(get_generator_style("#478AF7", 16, 80).opacity).toBe(204 / 255);

  });

  it("reuses exact geometry and a stencil union without edge buffers or render targets", () => {

    const __geometry          = new THREE.BoxGeometry();
    const __base              = new THREE.MeshStandardMaterial();
    const __mesh              = new THREE.Mesh(__geometry, __base);
    const __viewport          = new THREE.Vector2(800, 500);
    const __overlay           = add_generator_overlay([__mesh], __viewport);
    const [__fill, __outline] = __mesh.children as [
      THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>,
      THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>
    ];

    expect(__fill.geometry).toBe(__geometry);
    expect(__outline.geometry).toBe(__geometry);
    expect(__base.transparent).toBe(false);
    expect(__base.stencilZPass).toBe(THREE.ReplaceStencilOp);
    expect(__fill.material.depthFunc).toBe(THREE.GreaterDepth);
    expect(__fill.material.depthWrite).toBe(false);
    expect(__fill.material.stencilFunc).toBe(THREE.NotEqualStencilFunc);
    expect(__outline.material.stencilFunc).toBe(THREE.NotEqualStencilFunc);
    expect(__outline.material.side).toBe(THREE.BackSide);
    expect(__outline.material.uniforms.viewport!.value).toBe(__viewport);
    expect(__mesh.children.some((child) => child instanceof THREE.LineSegments)).toBe(false);
    __overlay.set_style(true, "#478AF7", 1);
    expect(__fill.visible && __outline.visible).toBe(true);
    expect(__fill.material.opacity).toBe(20 / 255);
    expect(__outline.material.uniforms.alpha!.value).toBe(184 / 255);
    __overlay.set_style(false, "#478AF7", 1);
    expect(__fill.visible || __outline.visible).toBe(false);
    __geometry.dispose();
    __base.dispose();
    __fill.material.dispose();
    __outline.material.dispose();

  });

});
