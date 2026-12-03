//! Drive the NativeActivity event loop until the Kyna program requests shutdown.
use super::{render, with_state, AndroidApp, GuiResult};
use std::cell::RefCell;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    platform::{android::EventLoopBuilderExtAndroid, run_on_demand::EventLoopExtRunOnDemand},
    window::WindowId,
};

#[derive(Default)]
struct Host {
    activity: Option<AndroidApp>,
    event_loop: Option<EventLoop<eframe::UserEvent>>,
}

thread_local! { static HOST: RefCell<Host> = RefCell::default(); }

pub fn set_android_app(app: AndroidApp) {
    HOST.with_borrow_mut(|host| host.activity = Some(app));
}

pub(super) fn run(title: &str, options: eframe::NativeOptions, root: i64) -> GuiResult<()> {
    HOST.with_borrow_mut(|host| {
        let event_loop = match &mut host.event_loop {
            Some(event_loop) => event_loop,
            slot => {
                let android = host.activity.clone().ok_or("missing Android activity")?;
                let event_loop = EventLoop::with_user_event()
                    .with_android_app(android)
                    .build()
                    .map_err(|error| error.to_string())?;
                slot.insert(event_loop)
            }
        };
        let app = eframe::create_native(
            title,
            options,
            Box::new(move |_| Ok(Box::new(render::App::new(root)))),
            event_loop,
        );
        event_loop
            .run_app_on_demand(&mut AndroidWindow(app))
            .map_err(|error| error.to_string())
    })
}

struct AndroidWindow(eframe::EframeWinitApplication<'static>);

impl ApplicationHandler<eframe::UserEvent> for AndroidWindow {
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.0.about_to_wait(event_loop);
        // NativeActivity can outlive its rendering surface. Exit after the
        // callback returns so Kyna can run the statements following guiRun.
        if with_state(|s| s.close) {
            event_loop.exit();
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.0.resumed(event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.0.suspended(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.0.window_event(event_loop, id, event);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.0.new_events(event_loop, cause);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: eframe::UserEvent) {
        self.0.user_event(event_loop, event);
    }

    fn device_event(&mut self, event_loop: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.0.device_event(event_loop, id, event);
    }

    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {
        self.0.memory_warning(event_loop);
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        self.0.exiting(event_loop);
    }
}
