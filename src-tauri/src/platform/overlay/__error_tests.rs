use super::*;

fn device() -> (wgpu::Device, wgpu::Queue) {
    pollster::block_on(async {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .expect("test adapter");
        adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .expect("test device")
    })
}

#[test]
#[ignore = "creates an isolated logical GPU device without a window"]
fn uncaptured_validation_reports_the_first_error_without_panicking() {
    let (device, _queue) = device();
    let errors = device_errors(&device);
    assert!(errors.get().is_none());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("expected invalid usage regression"),
        size: 4,
        usage: wgpu::BufferUsages::empty(),
        mapped_at_creation: false,
    });
    let first = errors
        .get()
        .expect("validation must reach the application handler")
        .clone();
    assert!(first.starts_with("overlay GPU error:"));
    drop(buffer);
    device.destroy();
    device
        .poll(wgpu::PollType::Poll)
        .expect("drain isolated test device");
    assert_eq!(errors.get(), Some(&first));
}

#[test]
#[ignore = "destroys only its isolated logical GPU device, not the physical adapter"]
fn destroyed_device_reports_loss_without_an_uncaptured_error() {
    let (device, _queue) = device();
    let errors = device_errors(&device);
    device.destroy();
    device
        .poll(wgpu::PollType::Poll)
        .expect("drain isolated test device");
    assert!(
        errors
            .get()
            .expect("device loss must reach the application handler")
            .starts_with("overlay GPU device lost (Destroyed):")
    );
}
