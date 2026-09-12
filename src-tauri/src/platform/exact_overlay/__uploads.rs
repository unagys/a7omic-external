#[derive(Default)]
pub(super) struct Uploads {
    pub(super) buffer: Option<wgpu::Buffer>,
    pub(super) stride: usize,
    pub(super) bone_bytes: usize,
    pub(super) uniform_stride: usize,
    capacity: usize,
    bytes: Vec<u8>,
    dirty: Option<(usize, usize)>,
}

impl Uploads {
    pub(super) fn prepare(&mut self, device: &wgpu::Device, count: usize, bones: usize) {
        let limits = device.limits();
        let alignment = limits
            .min_storage_buffer_offset_alignment
            .max(limits.min_uniform_buffer_offset_alignment)
            .max(1) as usize;
        self.bone_bytes = self
            .bone_bytes
            .max((bones * 64).div_ceil(alignment) * alignment);
        self.uniform_stride =
            std::mem::size_of::<super::TargetUniform>().div_ceil(alignment) * alignment;
        self.stride = self.bone_bytes + self.uniform_stride * 5;
        let size = count * self.stride;
        if size > self.capacity {
            self.capacity = size.next_power_of_two();
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("a7omic exact frame poses"),
                size: self.capacity as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::UNIFORM
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        self.bytes.resize(size, 0);
        self.dirty = None;
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn push(&mut self, offset: usize, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let end = offset + bytes.len();
        self.bytes[offset..end].copy_from_slice(bytes);
        self.dirty = Some(self.dirty.map_or((offset, end), |(start, previous_end)| {
            (start.min(offset), previous_end.max(end))
        }));
    }

    pub(super) fn flush(
        &mut self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _encoder: &mut wgpu::CommandEncoder,
    ) {
        let Some((start, end)) = self.dirty.take() else {
            return;
        };
        let source = self
            .buffer
            .as_ref()
            .expect("frame upload buffer was allocated");
        // bindings read the shared allocation directly, without per-mesh copies.
        queue.write_buffer(source, start as u64, &self.bytes[start..end]);
    }
}
