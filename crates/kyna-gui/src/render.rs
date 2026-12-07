use super::*;

pub(super) struct App {
    root: i64,
    focused: Option<bool>,
    first_layout: Option<Instant>,
}
impl App {
    pub fn new(root: i64) -> Self {
        Self {
            root,
            focused: None,
            first_layout: None,
        }
    }
    #[cfg(not(target_os = "android"))]
    pub fn with_layout_timing(mut self, started: Option<Instant>) -> Self {
        self.first_layout = started;
        self
    }
}

#[derive(Clone, Copy)]
enum Layout {
    Row,
    Column,
    Panel,
}

fn children(ui: &mut egui::Ui, items: &[i64], actions: &mut Vec<Rc<dyn Fn()>>) {
    for &id in items {
        ui.push_id(id, |ui| {
            let group = with_state_mut(|s| {
                let node = s.nodes.get_mut(&id)?;
                match &mut node.widget {
                    Widget::Window(..) | Widget::Column => {
                        return Some((Layout::Column, node.children.clone()))
                    }
                    Widget::Row => return Some((Layout::Row, node.children.clone())),
                    Widget::Panel => return Some((Layout::Panel, node.children.clone())),
                    Widget::Label(label) => {
                        ui.label(label.as_str());
                    }
                    Widget::Input(value) => {
                        ui.text_edit_singleline(value);
                    }
                    Widget::Checkbox(label, checked, action) => {
                        let mut text = egui::RichText::new(label.as_str());
                        if *checked {
                            text = text.weak().strikethrough();
                        }
                        if ui.checkbox(checked, text).changed() {
                            actions.push(action.clone());
                        }
                    }
                    Widget::Button(label, action) => {
                        if ui.button(label.as_str()).clicked() {
                            actions.push(action.clone());
                        }
                    }
                    Widget::Drawing(points, color) => {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width().min(640.0), 400.0),
                            egui::Sense::hover(),
                        );
                        if points.len() > 1 {
                            let path = points.iter().map(|p| rect.min + p.to_vec2()).collect();
                            ui.painter_at(rect).add(egui::Shape::closed_line(
                                path,
                                egui::Stroke::new(2.0, *color),
                            ));
                        }
                    }
                }
                None
            });
            if let Some((layout, items)) = group {
                match layout {
                    Layout::Row => {
                        ui.horizontal(|ui| children(ui, &items, actions));
                    }
                    Layout::Column => {
                        ui.vertical(|ui| children(ui, &items, actions));
                    }
                    Layout::Panel => {
                        let fill = ui.visuals().panel_fill;
                        egui::Frame::new()
                            .fill(fill)
                            .inner_margin(20)
                            .show(ui, |ui| {
                                ui.set_min_size(ui.available_size());
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                ui.spacing_mut().button_padding = egui::vec2(10.0, 4.0);
                                ui.spacing_mut().interact_size.y = 26.0;
                                children(ui, &items, actions);
                            });
                    }
                }
            }
        });
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Preserve both transitions when a suspended window receives no frame
        // until it resumes. The final viewport state alone loses the blur.
        let transitions = ctx.input(|i| {
            let mut changes: Vec<bool> = i
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::WindowFocused(focus) => Some(*focus),
                    _ => None,
                })
                .collect();
            changes.extend(i.viewport().focused);
            changes
        });
        for focus in transitions {
            if self.focused == Some(focus) {
                continue;
            }
            self.focused = Some(focus);
            #[cfg(target_os = "android")]
            android_log(if focus {
                c"KYNA_ANDROID_ACTIVE"
            } else {
                c"KYNA_ANDROID_INACTIVE"
            });
            let events = with_state(|s| s.subscriptions.keys().copied().collect::<Vec<_>>());
            for id in events {
                let cb = with_state(|s| match s.subscriptions.get(&id) {
                    Some(Subscription::Lifecycle(cb)) => Some(cb.clone()),
                    _ => None,
                });
                if let Some(cb) = cb {
                    cb(if focus { "active" } else { "inactive" });
                }
            }
        }
        let now = Instant::now();
        let due = with_state(|s| {
            s.subscriptions
                .iter()
                .filter_map(|(id, ev)| {
                    if let Subscription::Timer(time, _) = ev {
                        if *time <= now {
                            return Some(*id);
                        }
                        ctx.request_repaint_after(*time - now);
                    }
                    None
                })
                .collect::<Vec<_>>()
        });
        for id in due {
            let event = with_state_mut(|s| s.subscriptions.remove(&id));
            if let Some(Subscription::Timer(_, cb)) = event {
                cb();
                ctx.request_repaint();
            }
        }
        #[cfg(not(target_os = "android"))]
        if with_state(|s| s.close) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let layout_started = self.first_layout.map(|_| Instant::now());
        let mut actions = Vec::new();
        children(ui, &[self.root], &mut actions);
        let extra = with_state(|s| {
            s.windows
                .iter()
                .filter(|&&id| id != self.root)
                .filter_map(|id| match &s.nodes[id].widget {
                    Widget::Window(title, size) => Some((*id, title.clone(), *size)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        for (id, title, size) in extra {
            ui.ctx().show_viewport_immediate(
                egui::ViewportId::from_hash_of(id),
                egui::ViewportBuilder::default()
                    .with_title(title)
                    .with_inner_size(size),
                |ui, _| {
                    if ui.ctx().input(|i| i.viewport().close_requested()) {
                        with_state_mut(|s| s.windows.retain(|w| *w != id));
                    }
                    children(ui, &[id], &mut actions);
                },
            );
        }
        if let Some((started, layout_started)) = self.first_layout.take().zip(layout_started) {
            let completed = Instant::now();
            eprintln!(
                "KYNA_GUI_FIRST_LAYOUT_NS={} PASS_NS={}",
                (completed - started).as_nanos(),
                (completed - layout_started).as_nanos(),
            );
        }
        for cb in actions {
            cb();
            ui.ctx().request_repaint();
        }
    }
}
