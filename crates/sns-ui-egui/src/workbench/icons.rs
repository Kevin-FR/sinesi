use egui::{Atom, Color32, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, vec2};

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Network,
    Exchange,
    Table,
    Desktop,
    Terminal,
    Folder,
    Document,
    Image,
    Shield,
    Server,
    Globe,
    Browser,
    Mail,
    MailServer,
    Key,
    Play,
    Pause,
    Step,
    Stop,
}

impl Icon {
    pub(super) fn atom(self) -> Atom<'static> {
        Atom::paint(vec2(16., 16.), move |ui, args| {
            self.paint(ui, args.rect, args.fallback_text_color);
        })
    }

    pub(super) fn badge(self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(34., 34.), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 8., ui.visuals().selection.bg_fill);
        self.paint(ui, rect.shrink(7.), ui.visuals().selection.stroke.color);
    }

    fn paint(self, ui: &Ui, rect: Rect, color: Color32) {
        let painter = ui.painter();
        let pos = |x, y| rect.min + rect.size() * vec2(x, y) / 24.;
        let stroke = Stroke::new(rect.width() / 13., color);
        let path = |points: &[(f32, f32)]| {
            painter.add(Shape::line(
                points.iter().map(|&(x, y)| pos(x, y)).collect(),
                stroke,
            ));
        };
        let outline = |min: Pos2, max: Pos2| {
            painter.rect_stroke(Rect::from_min_max(min, max), 2., stroke, StrokeKind::Inside);
        };
        let dot = |x, y| painter.circle_filled(pos(x, y), rect.width() / 15., color);
        match self {
            Self::Network => {
                path(&[(5., 17.), (12., 6.), (19., 17.)]);
                for (x, y) in [(5., 17.), (12., 6.), (19., 17.)] {
                    painter.circle_filled(pos(x, y), rect.width() / 8., color);
                }
            }
            Self::Exchange => {
                path(&[(3., 7.), (21., 7.), (17., 3.)]);
                path(&[(21., 17.), (3., 17.), (7., 21.)]);
            }
            Self::Table => {
                outline(pos(2., 3.), pos(22., 21.));
                path(&[(2., 9.), (22., 9.)]);
                path(&[(2., 15.), (22., 15.)]);
                path(&[(10., 9.), (10., 21.)]);
            }
            Self::Desktop => {
                outline(pos(2., 3.), pos(22., 17.));
                path(&[(12., 17.), (12., 21.)]);
                path(&[(7., 21.), (17., 21.)]);
            }
            Self::Terminal => {
                outline(pos(2., 3.), pos(22., 21.));
                path(&[(6., 8.), (10., 12.), (6., 16.)]);
                path(&[(13., 16.), (18., 16.)]);
            }
            Self::Folder => path(&[
                (2., 20.),
                (2., 5.),
                (9., 5.),
                (12., 8.),
                (22., 8.),
                (22., 20.),
                (2., 20.),
            ]),
            Self::Document => {
                path(&[
                    (5., 22.),
                    (5., 2.),
                    (14., 2.),
                    (19., 7.),
                    (19., 22.),
                    (5., 22.),
                ]);
                path(&[(8., 12.), (16., 12.)]);
                path(&[(8., 17.), (16., 17.)]);
            }
            Self::Image => {
                outline(pos(2., 3.), pos(22., 21.));
                path(&[(3., 18.), (9., 12.), (13., 16.), (17., 12.), (21., 16.)]);
                dot(16., 8.);
            }
            Self::Shield => path(&[
                (12., 22.),
                (6., 18.),
                (3., 12.),
                (3., 5.),
                (12., 2.),
                (21., 5.),
                (21., 12.),
                (18., 18.),
                (12., 22.),
            ]),
            Self::Server => {
                outline(pos(3., 3.), pos(21., 10.));
                outline(pos(3., 14.), pos(21., 21.));
                dot(7., 6.5);
                dot(7., 17.5);
            }
            Self::Globe => {
                painter.circle_stroke(pos(12., 12.), rect.width() * 0.41, stroke);
                path(&[(2., 12.), (22., 12.)]);
                path(&[(12., 2.), (8., 8.), (8., 16.), (12., 22.)]);
                path(&[(12., 2.), (16., 8.), (16., 16.), (12., 22.)]);
            }
            Self::Browser => {
                outline(pos(2., 3.), pos(22., 21.));
                path(&[(2., 9.), (22., 9.)]);
                dot(6., 6.);
            }
            Self::Mail | Self::MailServer => {
                let top = if matches!(self, Self::MailServer) {
                    3.
                } else {
                    5.
                };
                outline(pos(2., top), pos(22., top + 14.));
                path(&[(3., top + 2.), (12., top + 8.), (21., top + 2.)]);
                if matches!(self, Self::MailServer) {
                    path(&[(5., 21.), (19., 21.)]);
                }
            }
            Self::Key => {
                painter.circle_stroke(pos(8., 8.), rect.width() / 5., stroke);
                path(&[(12., 12.), (21., 21.), (21., 17.), (18., 17.)]);
            }
            Self::Play => path(&[(6., 3.), (20., 12.), (6., 21.), (6., 3.)]),
            Self::Pause => {
                path(&[(8., 3.), (8., 21.)]);
                path(&[(16., 3.), (16., 21.)]);
            }
            Self::Step => {
                path(&[(4., 4.), (16., 12.), (4., 20.), (4., 4.)]);
                path(&[(20., 4.), (20., 20.)]);
            }
            Self::Stop => outline(pos(4., 4.), pos(20., 20.)),
        }
    }
}
