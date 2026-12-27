//! Shared visual vocabulary for the compact device panel.
use super::window::Message;
use iced::widget::{Space, button, column, container, row, text, toggler};
use iced::{Background, Border, Color, Element, Length, Theme};

pub fn muted<'a>(label: impl Into<String>) -> iced::widget::Text<'a> {
    text(label.into())
        .size(12)
        .style(|theme: &Theme| iced::widget::text::Style {
            color: Some(
                theme
                    .extended_palette()
                    .background
                    .base
                    .text
                    .scale_alpha(0.72),
            ),
        })
}
pub fn card<'a>(content: impl Into<Element<'a, Message>>) -> iced::widget::Container<'a, Message> {
    container(content)
        .padding(13)
        .width(Length::Fill)
        .style(|theme: &Theme| container::Style {
            background: Some(Background::Color(if theme.palette().background.r < 0.2 {
                Color::from_rgb8(41, 42, 46)
            } else {
                Color::WHITE
            })),
            border: Border {
                radius: 13.into(),
                width: 1.,
                color: theme.palette().text.scale_alpha(0.07),
                ..Default::default()
            },
            ..Default::default()
        })
}
pub fn action<'a>(
    label: impl Into<String>,
    message: Option<Message>,
    selected: bool,
) -> Element<'a, Message> {
    let content = button(text(label.into()).size(13).width(Length::Fill).center())
        .on_press_maybe(message.clone())
        .width(Length::Fill)
        .padding([11, 6])
        .style(move |theme: &Theme, status| {
            let palette = theme.palette();
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let disabled = matches!(status, button::Status::Disabled);
            button::Style {
                background: Some(Background::Color(if disabled {
                    if selected {
                        palette.primary.scale_alpha(0.12)
                    } else {
                        palette.text.scale_alpha(0.04)
                    }
                } else if selected {
                    palette.primary
                } else {
                    palette.text.scale_alpha(if hovered { 0.12 } else { 0.055 })
                })),
                text_color: if disabled {
                    palette.text.scale_alpha(0.45)
                } else if selected {
                    Color::WHITE
                } else {
                    palette.text
                },
                border: Border {
                    radius: 10.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        });
    super::focus::control(content, message)
}
pub fn setting<'a>(
    title: &'a str,
    description: &'a str,
    value: bool,
    enabled: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    let keyboard_action = enabled.then(|| on_toggle(!value));
    let toggle = toggler(value).size(22).style(|theme: &Theme, status| {
        let mut style = toggler::default(theme, status);
        let (on, disabled) = match status {
            toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
                (is_toggled, false)
            }
            toggler::Status::Disabled { is_toggled } => (is_toggled, true),
        };
        style.background = Background::Color(
            if on {
                theme.palette().primary
            } else {
                theme.palette().text.scale_alpha(0.22)
            }
            .scale_alpha(if disabled { 0.5 } else { 1.0 }),
        );
        style.foreground =
            Background::Color(Color::WHITE.scale_alpha(if disabled { 0.6 } else { 1.0 }));
        style
    });
    let toggle = if enabled {
        toggle.on_toggle(on_toggle)
    } else {
        toggle
    };
    super::focus::control(
        card(
            row![
                column![text(title).size(14), muted(description)]
                    .spacing(5)
                    .width(Length::Fill),
                Space::new().width(8),
                toggle
            ]
            .align_y(iced::Center),
        ),
        keyboard_action,
    )
}
pub fn headphones<'a>() -> iced::widget::Svg<'a> {
    iced::widget::svg(iced::widget::svg::Handle::from_memory(
        include_bytes!("../../assets/ui/headphones.svg").as_slice(),
    ))
    .width(144)
    .height(72)
}

pub fn link<'a>(label: impl Into<String>, message: Message) -> Element<'a, Message> {
    super::focus::control(
        button(text(label.into()).size(13))
            .padding(10)
            .style(button::text)
            .on_press(message.clone()),
        Some(message),
    )
}

pub fn input_style(
    theme: &Theme,
    status: iced::widget::text_input::Status,
) -> iced::widget::text_input::Style {
    use iced::widget::text_input;
    let mut style = text_input::default(theme, status);
    let focused = matches!(status, text_input::Status::Focused { .. });
    style.background = Background::Color(theme.palette().background);
    style.border = Border {
        color: if focused {
            theme.palette().primary
        } else {
            theme.palette().text.scale_alpha(0.15)
        },
        width: if focused { 2.0 } else { 1.0 },
        radius: 10.into(),
    };
    style
}

pub enum Illustration {
    Search(f32),
    Case(f32),
    Success,
}

pub fn showcase<'a>(
    title: String,
    subtitle: &str,
    over_ear: bool,
    animation: Option<Illustration>,
) -> Element<'a, Message> {
    let picture = if over_ear {
        iced::widget::svg(iced::widget::svg::Handle::from_memory(
            include_bytes!("../../assets/ui/max.svg").as_slice(),
        ))
    } else {
        headphones()
    };
    let mut layers = iced::widget::stack![picture.width(208).height(106)];
    if let Some(Illustration::Search(phase)) = animation {
        let mut rings = String::from(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="208" height="106" viewBox="0 0 208 106" fill="none" stroke="#739fff" stroke-width="2">"##,
        );
        for offset in [0., 0.5] {
            let t = (phase + offset) % 1.;
            for x in [36, 172] {
                rings.push_str(&format!(
                    r#"<circle cx="{x}" cy="52" r="{}" opacity="{}"/>"#,
                    16. + t * 34.,
                    1. - t
                ));
            }
        }
        rings.push_str("</svg>");
        layers = iced::widget::stack![
            iced::widget::svg(iced::widget::svg::Handle::from_memory(rings.into_bytes()))
                .width(208)
                .height(106),
            layers
        ];
    }
    let badge=match animation{
        Some(Illustration::Case(phase))=>{
            let brightness=0.5+0.5*(phase*std::f32::consts::TAU).sin();
            Some(format!(r##"<defs><linearGradient id="lid"><stop stop-color="#bbc2d0"/><stop offset=".28" stop-color="#fff"/><stop offset=".9" stop-color="#e2e5ed"/><stop offset="1" stop-color="#b3baca"/></linearGradient></defs><path d="M34 48 H174 V66 Q174 104 138 104 H70 Q34 104 34 66Z" fill="url(#lid)"/><circle cx="104" cy="64" r="3" fill="#858999"/><circle cx="104" cy="64" r="3" fill="white" opacity="{brightness}"/>"##))
        }
        Some(Illustration::Success)=>Some(r##"<circle cx="104" cy="84" r="18" fill="#148764"/><path d="M95 84l6 6 12-13" fill="none" stroke="white" stroke-linecap="round" stroke-width="3"/>"##.to_string()),
        _=>None
    };
    if let Some(shape) = badge {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="208" height="106">{shape}</svg>"#
        );
        layers = layers.push(
            iced::widget::svg(iced::widget::svg::Handle::from_memory(svg.into_bytes()))
                .width(208)
                .height(106),
        );
    }
    let mut content = column![layers].align_x(iced::Center).spacing(5);
    content = content
        .push(text(title).size(21).center())
        .push(muted(subtitle).center());
    container(content)
        .padding(16)
        .center_x(Length::Fill)
        .style(|theme: &Theme| {
            let colors = if theme.palette().background.r < 0.2 {
                [0x313860, 0x523449, 0x372820]
            } else {
                [0xbfcefc, 0xf2e4fc, 0xffdbc0]
            };
            let mut gradient = iced::gradient::Linear::new(iced::Radians(2.15));
            for (index, c) in colors.into_iter().enumerate() {
                gradient = gradient.add_stop(
                    index as f32 / 2.,
                    Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, c as u8),
                );
            }
            container::Style {
                background: Some(Background::Gradient(gradient.into())),
                border: Border {
                    radius: 17.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into()
}
