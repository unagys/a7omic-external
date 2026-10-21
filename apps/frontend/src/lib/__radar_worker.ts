import { parse_radar_geometry, type radar_geometry } from "./__vd_radar";

export type map_job = {
  buffer?: ArrayBuffer;
  revision: number;
  resolution: number;
  epoch: number;
  scale?: number;
  explore?: boolean;
};
type worker_host = {
  onmessage: ((event: MessageEvent<map_job>) => void) | null;
  postMessage: (value: unknown, transfer?: Transferable[]) => void;
};

const __host                          = globalThis as unknown as worker_host;
let __geometry: radar_geometry | null = null;

__host.onmessage = async (event) => {

  const { buffer, epoch, revision } = event.data;
  const resolution                  = Math.round(Math.max(512, Math.min(3072, event.data.resolution)));
  try {
    if (buffer) __geometry = parse_radar_geometry(JSON.parse(new TextDecoder().decode(buffer)));
    const geometry = __geometry;
    if (!geometry || geometry.epoch !== epoch || geometry.revision < revision) {
      __host.postMessage({ epoch, revision, resolution });
      return;
    }
    const map_geometry = geometry;
    function render(): ImageBitmap {

      const geometry = map_geometry;

      const canvas  = new OffscreenCanvas(resolution, resolution);
      const context = canvas.getContext("2d");
      if (!context) throw new Error("Map canvas is unavailable");
      const [left, top, right, bottom] = geometry.bounds;
      const width                      = right - left;
      const height                     = bottom - top;
      if (!(width > 0 && height > 0)) throw new Error("Map bounds are invalid");
      const x     = (value: number) => ((value - left) / width) * resolution;
      const y     = (value: number) => ((value - top) / height) * resolution;
      const scale = event.data.scale;
      const pixel =
        typeof scale === "number" && Number.isFinite(scale) && scale > 0
          ? Math.max(0.25, Math.min(32, resolution / (Math.max(width, height) * scale)))
          : resolution / 420;
      context.fillStyle = "#121212";
      context.fillRect(0, 0, resolution, resolution);
      context.fillStyle = "#252525";
      context.beginPath();
      for (const surface of geometry.surfaces) {
        const clockwise =
          (surface[2] - surface[0]) * (surface[5] - surface[1]) -
            (surface[4] - surface[0]) * (surface[3] - surface[1]) >=
          0;
        context.moveTo(x(surface[0]), y(surface[1]));
        context.lineTo(x(surface[clockwise ? 2 : 4]), y(surface[clockwise ? 3 : 5]));
        context.lineTo(x(surface[clockwise ? 4 : 2]), y(surface[clockwise ? 5 : 3]));
        context.closePath();
      }
      context.fill();
      const raised = geometry.raised_surfaces ?? [];
      if (raised.length) {
        context.beginPath();
        for (const surface of raised) {
          const clockwise =
            (surface[2] - surface[0]) * (surface[5] - surface[1]) -
              (surface[4] - surface[0]) * (surface[3] - surface[1]) >=
            0;
          context.moveTo(x(surface[0]), y(surface[1]));
          context.lineTo(x(surface[clockwise ? 2 : 4]), y(surface[clockwise ? 3 : 5]));
          context.lineTo(x(surface[clockwise ? 4 : 2]), y(surface[clockwise ? 5 : 3]));
          context.closePath();
        }
        context.fillStyle = "#484848";
        context.shadowColor = "#080d10b3";
        context.shadowOffsetX = pixel;
        context.shadowOffsetY = pixel * 1.5;
        context.shadowBlur = pixel * 2;
        context.fill();
        context.shadowBlur = 0;
        context.shadowOffsetX = 0;
        context.shadowOffsetY = 0;
        context.shadowColor = "transparent";
      }
      context.lineCap = "butt";
      context.lineJoin = "round";
      context.beginPath();
      for (const wall of geometry.walls) {
        context.moveTo(x(wall[0]), y(wall[1]));
        context.lineTo(x(wall[2]), y(wall[3]));
      }
      // casing separates walls from floors without extending into doorway gaps.
      context.strokeStyle = "#0b1013";
      context.lineWidth = pixel * 4.2;
      context.stroke();
      context.strokeStyle = "#707070";
      context.lineWidth = pixel * 2.4;
      context.stroke();
      context.strokeStyle = "#969696";
      context.lineWidth = pixel * 0.65;
      context.stroke();
      return canvas.transferToImageBitmap();

    }
    const bitmap                                                                                = render();
    let mesh: { explore: ImageBitmap; explore_bounds: [number, number, number, number] } | null = null;
    let explore_error: string | undefined;
    try {
      if (event.data.explore) {
        const { render_mesh } = await import("./__radar_mesh");
        mesh = render_mesh(geometry, resolution, event.data.scale && event.data.scale > 0 ? event.data.scale : 1);
      }
    } catch (error) {
      explore_error = error instanceof Error ? error.message : String(error);
    }
    const {
      walls: _walls,
      surfaces: _surfaces,
      raised_surfaces: _raised,
      mesh_vertices: _vertices,
      mesh_indices: _indices,
      roof_vertices: _roof_vertices,
      roof_indices: _roof_indices,
      ghost_levels: _ghost_levels,
      ...map
    } = geometry;
    __host.postMessage(
      {
        geometry: {
          ...map,
          wall_count: geometry.walls.length,
          surface_count: geometry.surfaces.length,
          raised_count: geometry.raised_surfaces?.length ?? 0,
          mesh_count: (geometry.mesh_indices?.length ?? 0) / 3,
          roof_count: (geometry.roof_indices?.length ?? 0) / 3,
          ghost_count: geometry.ghost_levels?.length ?? 0
        },
        epoch,
        resolution,
        bitmap,
        ...(mesh ?? {}),
        ...(explore_error ? { explore_error } : {})
      },
      mesh ? [bitmap, mesh.explore] : [bitmap]
    );
  } catch (error) {
    __host.postMessage({ revision, epoch, error: error instanceof Error ? error.message : String(error) });
  }

};
