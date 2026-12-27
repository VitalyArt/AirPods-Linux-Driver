use super::{
    design::*,
    window::{Command, Message},
};
use crate::bluetooth::aacp::{BatteryComponent, BatteryInfo, BatteryStatus};
use crate::devices::enums::{AirPodsNoiseControlMode as Mode, AirPodsState};
use iced::widget::{column, progress_bar, row, text};
use iced::{Center, Element, Length};

pub fn battery_label(battery: Option<&BatteryInfo>) -> String {
    battery
        .filter(|b| b.status != BatteryStatus::Disconnected && b.level <= 100)
        .map(|b| format!("{}%", b.level))
        .unwrap_or_else(|| "—".into())
}
pub fn battery_view(batteries: &[BatteryInfo]) -> Element<'_, Message> {
    battery_cards(batteries, false)
}

pub fn battery_cards(batteries: &[BatteryInfo], compact: bool) -> Element<'_, Message> {
    let components = if batteries
        .iter()
        .any(|b| b.component == BatteryComponent::Headphone)
    {
        vec![(BatteryComponent::Headphone, "Headphones")]
    } else {
        vec![
            (BatteryComponent::Left, "Left"),
            (BatteryComponent::Right, "Right"),
            (BatteryComponent::Case, "Case"),
        ]
    };
    let has_status = components.iter().any(|(component, _)| {
        !batteries.iter().any(|b| {
            b.component == *component && b.status == BatteryStatus::NotCharging && b.level <= 100
        })
    });
    let mut cards = row![].spacing(8);
    for (component, label) in components {
        let battery = batteries.iter().find(|b| b.component == component);
        let known = battery.filter(|b| b.status != BatteryStatus::Disconnected && b.level <= 100);
        let mut content = column![muted(label), text(battery_label(battery)).size(19)]
            .spacing(5)
            .align_x(Center);
        if let Some(b) = known {
            content = content.push(progress_bar(0.0..=100.0, b.level as f32).girth(5).style(
                move |theme: &iced::Theme| {
                    let palette = theme.palette();
                    progress_bar::Style {
                        background: palette.text.scale_alpha(0.1).into(),
                        bar: if b.level <= 20 {
                            palette.danger
                        } else {
                            palette.primary
                        }
                        .into(),
                        border: iced::Border {
                            radius: 4.into(),
                            ..Default::default()
                        },
                    }
                },
            ));
        }
        if compact && known.is_none() {
            content = content.push(iced::widget::Space::new().height(5));
        }
        match known {
            Some(b) if b.status == BatteryStatus::Charging => {
                content = content.push(muted("Charging"))
            }
            None => content = content.push(muted("Unavailable")),
            _ => {}
        }
        let battery_card = card(content).padding(10).width(Length::Fill);
        // Reserve the status line for every card so charging never shifts the controls.
        cards = cards.push(if compact && has_status {
            battery_card.height(96)
        } else if compact {
            battery_card.center_y(96)
        } else {
            battery_card
        });
    }
    cards.into()
}
pub fn controls<'a>(id: &'a str, state: &AirPodsState, busy: bool) -> Element<'a, Message> {
    listening_controls(id, state, busy, false)
}

pub fn listening_controls<'a>(
    id: &'a str,
    state: &AirPodsState,
    busy: bool,
    compact: bool,
) -> Element<'a, Message> {
    let mode = |value: Mode| {
        let selected = state.noise_control_mode.to_byte() == value.to_byte();
        action(
            value.to_string(),
            (!busy).then(|| Message::Run(id.into(), Command::Mode(value))),
            selected,
        )
    };
    let over_ear = state
        .battery
        .iter()
        .any(|b| b.component == BatteryComponent::Headphone);
    let mut second = row![].spacing(8);
    if !over_ear {
        second = second.push(mode(Mode::Adaptive));
    }
    if state.allow_off_mode {
        second = second.push(mode(Mode::Off));
    }
    let mut panel = column![
        text("Listening Mode").size(15),
        row![mode(Mode::NoiseCancellation), mode(Mode::Transparency)].spacing(8),
    ]
    .spacing(8);
    if !over_ear || state.allow_off_mode {
        panel = panel.push(second);
    }
    if !over_ear {
        panel = panel.push(setting(
            "Conversation Awareness",
            if compact {
                ""
            } else {
                "Lower audio volume when you speak."
            },
            state.conversation_awareness_enabled,
            !busy,
            move |v| Message::Run(id.into(), Command::Conversation(v)),
        ));
    }
    panel.into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_battery_is_not_zero() {
        assert_eq!(battery_label(None), "—");
    }
    #[test]
    fn disconnected_and_invalid_battery_are_unknown() {
        for (status, level) in [
            (BatteryStatus::Disconnected, 50),
            (BatteryStatus::NotCharging, 255),
        ] {
            assert_eq!(
                battery_label(Some(&BatteryInfo {
                    component: BatteryComponent::Left,
                    level,
                    status
                })),
                "—"
            );
        }
    }
    #[test]
    fn real_zero_is_visible() {
        assert_eq!(
            battery_label(Some(&BatteryInfo {
                component: BatteryComponent::Case,
                level: 0,
                status: BatteryStatus::NotCharging
            })),
            "0%"
        );
    }
}
