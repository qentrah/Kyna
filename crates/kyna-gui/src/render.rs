use super::*;

pub(super) struct App {
    root: i64,
    focused: Option<bool>,
}
impl App {
    pub fn new(root: i64) -> Self {
        Self {
            root,
            focused: None,
        }
    }
}

fn children(ui: &mut egui::Ui, items: &[i64], actions: &mut Vec<Rc<dyn Fn()>>) {
    for &id in items {
        ui.push_id(id, |ui| {
            let group = STATE.with_borrow_mut(|s| {
                let Some(node) = s.nodes.get_mut(&id) else {
                    return None;
                };
                match &mut node.widget {
                    Widget::Window(..) | Widget::Column => {
                        return Some((false, node.children.clone()))
                    }
                    Widget::Row => return Some((true, node.children.clone())),
                    Widget::Label(label) => {
                        ui.label(label.as_str());
                    }
                    Widget::Input(value) => {
                        ui.text_edit_singleline(value);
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
            if let Some((row, items)) = group {
                if row {
                    ui.horizontal(|ui| children(ui, &items, actions));
                } else {
                    ui.vertical(|ui| children(ui, &items, actions));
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
            let events = STATE.with_borrow(|s| s.subscriptions.keys().copied().collect::<Vec<_>>());
            for id in events {
                let cb = STATE.with_borrow(|s| match s.subscriptions.get(&id) {
                    Some(Subscription::Lifecycle(cb)) => Some(cb.clone()),
                    _ => None,
                });
                if let Some(cb) = cb {
                    cb(if focus { "active" } else { "inactive" });
                }
            }
        }
        let now = Instant::now();
        let due = STATE.with_borrow(|s| {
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
            let event = STATE.with_borrow_mut(|s| s.subscriptions.remove(&id));
            if let Some(Subscription::Timer(_, cb)) = event {
                cb();
                ctx.request_repaint();
            }
        }
        if STATE.with_borrow(|s| s.close) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let mut actions = Vec::new();
        children(ui, &[self.root], &mut actions);
        let extra = STATE.with_borrow(|s| {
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
                        STATE.with_borrow_mut(|s| s.windows.retain(|w| *w != id));
                    }
                    children(ui, &[id], &mut actions);
                },
            );
        }
        for cb in actions {
            cb();
            ui.ctx().request_repaint();
        }
    }
}
