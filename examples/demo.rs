use d3d11::{dxgi, HWND};
use raw_window_handle::{HasWindowHandle, RawWindowHandle, Win32WindowHandle};
use sdl3::event::WindowEvent;

fn main() {
    let sdl = sdl3::init().expect("Failed to initialize SDL");
    let video_subsystem = sdl.video().expect("Failed to initialize video subsystem");

    let window = video_subsystem
        .window("egui-d3d11 example", 1920, 1080)
        .position_centered()
        .resizable()
        .build()
        .expect("Failed to create window");

    let RawWindowHandle::Win32(Win32WindowHandle { hwnd, .. }) = window
        .window_handle()
        .expect("Failed to get window handle")
        .as_raw()
    else {
        panic!("Unsupported windowing system");
    };

    let device = d3d11::Device::create(None, false).expect("Failed to create device");
    let ctx = device.get_immediate_context();

    let mut egui_d3d11 =
        egui_d3d11_renderer::Renderer::new(&device).expect("Failed to create egui_d3d11 renderer");
    let mut egui_sdl3 = egui_sdl3_platform::Platform::new(&sdl, &window)
        .expect("Failed to create egui_sdl3 platform");
    let mut demo = egui_demo_lib::DemoWindows::default();

    let swapchain = dxgi::SwapChain::create(
        &device,
        &dxgi::SwapChainDesc::builder()
            .buffer_count(1)
            .buffer_desc(
                dxgi::ModeDesc::builder()
                    .width(window.size().0 as _)
                    .height(window.size().1 as _)
                    .refresh_rate(dxgi::Rational::default())
                    .format(dxgi::Format::R8g8b8a8Unorm)
                    .build(),
            )
            .output_window(HWND(hwnd.get() as *mut _))
            .buffer_usage(dxgi::DxgiUsage::RENDER_TARGET_OUTPUT)
            .swap_effect(dxgi::SwapEffect::Discard)
            .build(),
    )
    .expect("Failed to create swapchain");

    let mut rtv = {
        let target: d3d11::Texture2D = swapchain
            .get_buffer(0)
            .expect("Failed to get swapchain buffer");

        device
            .create_render_target_view(&target, None)
            .expect("Failed to create RTV")
    };

    let mut event_pump = sdl.event_pump().unwrap();
    'app: loop {
        for event in event_pump.poll_iter() {
            match event {
                sdl3::event::Event::Quit { .. } => break 'app,
                sdl3::event::Event::Window {
                    win_event: WindowEvent::Resized(new_width, new_height),
                    ..
                } => {
                    drop(rtv);
                    swapchain
                        .resize_buffers(
                            1,
                            new_width as _,
                            new_height as _,
                            dxgi::Format::R8g8b8a8Unorm,
                            dxgi::SwapChainFlags::empty(),
                        )
                        .expect("Failed to resize swapchain buffers");

                    let target: d3d11::Texture2D = swapchain
                        .get_buffer(0)
                        .expect("Failed to get swapchain buffer");

                    let new_rtv = device
                        .create_render_target_view(&target, None)
                        .expect("Failed to create RTV");
                    rtv = new_rtv;
                }
                _ => {}
            }
            egui_sdl3.handle_event(&event, &video_subsystem);
        }

        ctx.rasterizer_set_viewports(&[d3d11::Viewport::builder()
            .width(window.size().0 as f32)
            .height(window.size().1 as f32)
            .build()]);
        ctx.output_merger_set_render_targets(&[Some(rtv.clone())], None);
        ctx.clear_render_target_view(&rtv, &[0.01, 0.01, 0.01, 1.0]);

        let output = {
            let ctx = egui_sdl3.begin_frame(&window);
            demo.ui(&ctx);

            egui_sdl3.end_frame(&mut sdl.video().unwrap()).unwrap()
        };
        if let Err(e) = egui_d3d11.paint(&device, &ctx, output, egui_sdl3.context()) {
            eprintln!("Failed to paint gui: {}", e);
        }

        swapchain.present(0, dxgi::PresentFlags::empty());
    }
}
