use crate::bluetooth::aacp::{AACPEvent, ControlCommandIdentifiers};
use crate::bluetooth::managers::DeviceManagers;
use crate::bluetooth::proximity::NearbyAirPods;
use crate::devices::enums::*;
use crate::system::updates;
use crate::ui::design::*;
use crate::ui::messages::BluetoothUIMessage;
use crate::utils::{MyTheme, get_app_settings_path};
use iced::widget::{column, container, markdown, row, scrollable, text, text_input};
use iced::{
    Center, Element, Font, Length, Settings, Size, Subscription, Task, Theme, daemon, window,
};
use log::{debug, error};
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock, mpsc::UnboundedReceiver};

pub fn start_ui(
    ui_rx: UnboundedReceiver<BluetoothUIMessage>,
    start_minimized: bool,
    managers: Arc<RwLock<HashMap<String, DeviceManagers>>>,
) -> iced::Result {
    let rx = Arc::new(Mutex::new(ui_rx));
    daemon(
        move || App::new(rx.clone(), start_minimized, managers.clone()),
        App::update,
        App::view,
    )
    .subscription(App::subscription)
    .theme(App::theme)
    .title(App::title)
    .settings(Settings {
        id: Some("com.vitalyart.airpods-driver".into()),
        fonts: vec![
            include_bytes!("../../assets/font/DejaVuSans.ttf")
                .as_slice()
                .into(),
        ],
        default_font: Font::with_name("DejaVu Sans"),
        default_text_size: 15.into(),
        ..Settings::default()
    })
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Setup {
    Waiting,
    Idle,
    Prepare,
    Search,
    Pairing,
    Done,
    Failed,
}

pub struct App {
    panel: Option<window::Id>,
    panel_device: Option<String>,
    panel_focused: bool,
    setup: Setup,
    setup_target: Option<(String, String)>,
    search_start: std::time::Instant,
    phase: f32,
    window: Option<window::Id>,
    nearby: HashMap<String, NearbyAirPods>,
    connecting: HashSet<String>,
    discovery_error: Option<String>,
    pairing_error: Option<String>,
    forget_confirm: Option<String>,
    forgetting: HashSet<String>,
    selected_tab: Tab,
    selected_device: Option<String>,
    devices: HashMap<String, DeviceData>,
    selected_theme: MyTheme,
    ui_rx: Arc<Mutex<UnboundedReceiver<BluetoothUIMessage>>>,
    bluetooth_state: BluetoothState,
    device_states: HashMap<String, DeviceState>,
    device_managers: Arc<RwLock<HashMap<String, DeviceManagers>>>,
    tray_handle: Option<super::tray::TrayHandle>,
    autostart_enabled: bool,
    autostart_busy: bool,
    autostart_error: Option<String>,
    tray_text_mode: bool,
    stem_control: bool,
    rename: String,
    pending: HashMap<String, u64>,
    next_command: u64,
    event_versions: HashMap<(String, u8), u64>,
    errors: HashMap<String, String>,
    app_error: Option<String>,
    update_preferences: updates::Preferences,
    update_package: updates::Package,
    update_available: Option<updates::Available>,
    update_notes: Vec<markdown::Item>,
    update_prepared: Option<Arc<updates::Prepared>>,
    update_status: String,
    update_busy: bool,
    update_installed: bool,
    update_progress: updates::Progress,
    update_last_attempt: u64,
}
pub struct BluetoothState {
    connected_devices: Vec<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Tab {
    Devices,
    Device,
    Settings,
    DeviceSettings,
    Rename,
    About,
}
#[derive(Debug, Clone)]
pub enum Command {
    Mode(AirPodsNoiseControlMode),
    Conversation(bool),
    Volume(bool),
    AllowOff(bool),
    Rename(String),
}
#[derive(Debug, Clone)]
pub enum Message {
    StartSetup,
    Search,
    Frame,
    OpenMain,
    PanelFocus(window::Id, bool),
    AutostartChanged(bool),
    AutostartLoaded(Result<bool, String>),
    CheckUpdates,
    UpdateTick,
    AutomaticUpdates(bool),
    PreviewUpdates(bool),
    UpdatesChecked(Result<Option<updates::Available>, String>),
    OpenUpdates,
    OpenReleaseLink(String),
    DownloadUpdate,
    UpdateDownloaded(Result<Arc<updates::Prepared>, String>),
    InstallUpdate,
    UpdateInstalled(Result<(), String>),
    RestartAfterUpdate,
    RestartFinished(Result<(), String>),
    RequestForget(String),
    CancelForget,
    ConfirmForget(String),
    ForgetFinished(String, Result<(), String>),
    NavigateBack,
    ConnectNearby(String),
    ConnectFinished(String, Result<(), String>),
    FocusNext(bool),
    TrayUpdated,
    WindowOpened(window::Id),
    WindowClosed(window::Id),
    SelectTab(Tab),
    SelectDevice(String),
    ThemeSelected(MyTheme),
    CopyToClipboard(String),
    BluetoothMessage(BluetoothUIMessage),
    TrayTextModeChanged(bool),
    StemControlChanged(bool),
    RenameEdited(String),
    CancelRename,
    Run(String, Command),
    CommandFinished(String, u64, u64, Command, Result<(), String>),
}
impl App {
    fn new(
        rx: Arc<Mutex<UnboundedReceiver<BluetoothUIMessage>>>,
        minimized: bool,
        managers: Arc<RwLock<HashMap<String, DeviceManagers>>>,
    ) -> (Self, Task<Message>) {
        let settings = std::fs::read_to_string(get_app_settings_path())
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_default();
        let theme = settings
            .get("appearance")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or(MyTheme::Light);
        let (id, open) = if minimized {
            (None, Task::none())
        } else {
            let (id, task) = window::open(window_settings());
            (Some(id), task.map(Message::WindowOpened))
        };
        let devices = read_devices();
        let update_preferences = updates::Preferences::load();
        let check_updates = update_preferences.due();
        let selected_device = settings
            .get("selected_device")
            .and_then(|v| v.as_str())
            .filter(|id| devices.contains_key(*id))
            .map(str::to_owned)
            .or_else(|| devices.keys().min().cloned());
        (
            Self {
                panel: None,
                panel_device: None,
                panel_focused: false,
                setup: Setup::Waiting,
                setup_target: None,
                search_start: std::time::Instant::now(),
                phase: 0.,
                devices,
                window: id,
                nearby: HashMap::new(),
                connecting: HashSet::new(),
                discovery_error: None,
                pairing_error: None,
                forget_confirm: None,
                forgetting: HashSet::new(),
                selected_tab: Tab::Device,
                selected_device,
                selected_theme: theme,
                ui_rx: rx.clone(),
                bluetooth_state: BluetoothState {
                    connected_devices: vec![],
                },
                device_states: HashMap::new(),
                device_managers: managers,
                tray_handle: None,
                autostart_enabled: false,
                autostart_busy: true,
                autostart_error: None,
                tray_text_mode: settings
                    .get("tray_text_mode")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                stem_control: settings
                    .get("stem_control")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                rename: String::new(),
                pending: HashMap::new(),
                next_command: 0,
                event_versions: HashMap::new(),
                errors: HashMap::new(),
                app_error: None,
                update_preferences,
                update_package: updates::Package::detect(),
                update_available: None,
                update_notes: Vec::new(),
                update_prepared: None,
                update_status: String::new(),
                update_busy: false,
                update_installed: false,
                update_progress: Arc::new(std::sync::Mutex::new(String::new())),
                update_last_attempt: 0,
            },
            Task::batch([
                open,
                Task::perform(
                    async {
                        tokio::task::spawn_blocking(crate::system::autostart::initialize)
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|v| v)
                    },
                    Message::AutostartLoaded,
                ),
                Task::perform(wait_for_message(rx), |m| m),
                if check_updates {
                    Task::done(Message::CheckUpdates)
                } else {
                    Task::none()
                },
            ]),
        )
    }
    fn apply_devices(&mut self, devices: HashMap<String, DeviceData>) -> Task<Message> {
        let removed: Vec<_> = self
            .devices
            .keys()
            .filter(|mac| !devices.contains_key(*mac))
            .cloned()
            .collect();
        for mac in &removed {
            self.device_states.remove(mac);
            self.pending.remove(mac);
            self.errors.remove(mac);
            self.forgetting.remove(mac);
            self.connecting.remove(mac);
            self.event_versions.retain(|(id, _), _| id != mac);
            self.bluetooth_state
                .connected_devices
                .retain(|id| id != mac);
            self.nearby
                .retain(|id, d| id != mac && d.connect_address.as_deref() != Some(mac));
            if self.forget_confirm.as_ref() == Some(mac) {
                self.forget_confirm = None;
            }
        }
        self.devices = devices;
        if self.setup == Setup::Prepare
            && !self.devices.is_empty()
            && self.selected_device.is_none()
        {
            self.setup = Setup::Idle;
        }
        if self
            .selected_device
            .as_ref()
            .is_none_or(|id| !self.devices.contains_key(id))
        {
            self.selected_device = self
                .devices
                .iter()
                .min_by(|(a, x), (b, y)| {
                    x.name
                        .to_lowercase()
                        .cmp(&y.name.to_lowercase())
                        .then(a.cmp(b))
                })
                .map(|(id, _)| id.clone());
            if matches!(
                self.selected_tab,
                Tab::Device | Tab::DeviceSettings | Tab::Rename | Tab::About
            ) {
                self.selected_tab = self.landing_tab();
            }
            self.rename.clear();
        }
        self.pairing_error = None;
        self.refresh_tray()
    }
    fn landing_tab(&self) -> Tab {
        if self.devices.len() != 1 && self.bluetooth_state.connected_devices.is_empty() {
            Tab::Devices
        } else {
            Tab::Device
        }
    }
    fn finish_startup(&mut self) {
        if self.setup == Setup::Waiting {
            self.setup = if self.devices.is_empty() {
                Setup::Prepare
            } else {
                Setup::Idle
            };
            self.selected_tab = self.landing_tab();
        }
    }
    fn open_main(&mut self) -> Task<Message> {
        let close = self
            .panel
            .take()
            .map(window::close)
            .unwrap_or_else(Task::none);
        let open = if let Some(id) = self.window {
            window::gain_focus(id)
        } else {
            let (id, task) = window::open(window_settings());
            self.window = Some(id);
            task.map(Message::WindowOpened)
        };
        Task::batch([close, open])
    }
    fn toggle_panel(&mut self, x: i32, y: i32, device: Option<bluer::Address>) -> Task<Message> {
        if let Some(id) = self.panel.take() {
            return window::close(id);
        }
        self.open_panel(Some((x, y)), device)
    }
    fn open_panel(
        &mut self,
        anchor: Option<(i32, i32)>,
        device: Option<bluer::Address>,
    ) -> Task<Message> {
        self.panel_device = device.map(|address| address.to_string());
        if let Some(id) = self.panel {
            return window::gain_focus(id);
        }
        let settings = window::Settings {
            size: PANEL_SIZE,
            min_size: None,
            decorations: false,
            resizable: false,
            level: window::Level::AlwaysOnTop,
            position: window::Position::SpecificWith(|size, screen| {
                panel_position(size, screen, None)
            }),
            ..window_settings()
        };
        let (id, task) = window::open(settings);
        self.panel_focused = false;
        self.panel = Some(id);
        // iced only accepts a non-capturing function for the initial position.
        // Query the logical monitor size once the native window exists.
        task.then(move |id| match anchor {
            Some(point) if point != (0, 0) => {
                window::monitor_size(id).then(move |screen| match screen {
                    Some(screen) => {
                        window::scale_factor(id).then(move |scale| {
                            // X11 supplies root-window pixels, iced uses logical coordinates.
                            let anchor = if std::env::var_os("WAYLAND_DISPLAY").is_none() {
                                (
                                    (point.0 as f32 / scale).round() as i32,
                                    (point.1 as f32 / scale).round() as i32,
                                )
                            } else {
                                point
                            };
                            window::move_to(id, panel_position(PANEL_SIZE, screen, Some(anchor)))
                        })
                    }
                    None => Task::none(),
                })
            }
            _ => Task::none(),
        })
    }
    fn title(&self, _: window::Id) -> String {
        "Airpods Driver".into()
    }
    fn save_settings(&mut self) {
        let path = get_app_settings_path();
        let result = (|| -> Result<(), std::io::Error> {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, serde_json::json!({"appearance": self.selected_theme, "selected_device": self.selected_device, "tray_text_mode": self.tray_text_mode, "stem_control": self.stem_control}).to_string())
        })();
        self.app_error = result
            .err()
            .map(|e| format!("Could not save preferences: {e}"));
    }
    fn refresh_tray(&self) -> Task<Message> {
        let Some(handle) = self.tray_handle.clone() else {
            return Task::none();
        };
        let mode = self.tray_text_mode;
        let names = self
            .devices
            .iter()
            .map(|(id, d)| (id.clone(), d.name.clone()))
            .collect();
        Task::perform(
            async move {
                handle
                    .0
                    .update(move |tray| {
                        tray.text_mode = mode;
                        tray.device_names = names;
                    })
                    .await;
            },
            |_| Message::TrayUpdated,
        )
    }
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenMain => self.open_main(),
            Message::PanelFocus(id, focused) => {
                // X11 may report an initial Unfocused before the first focus event.
                if self.panel == Some(id) {
                    if self.panel_focused && !focused {
                        self.panel = None;
                        return window::close(id);
                    }
                    self.panel_focused = focused;
                }
                Task::none()
            }
            Message::Frame => {
                self.phase = (self.phase + 1.) % 40.;
                Task::none()
            }
            Message::StartSetup | Message::Search => {
                self.setup = if matches!(message, Message::StartSetup) {
                    Setup::Prepare
                } else {
                    Setup::Search
                };
                self.setup_target = None;
                self.selected_tab = Tab::Devices;
                self.search_start = std::time::Instant::now();
                iced::widget::operation::snap_to("main-scroll", scrollable::RelativeOffset::START)
            }
            Message::AutostartChanged(value) => {
                if self.autostart_busy {
                    return Task::none();
                }
                self.autostart_busy = true;
                self.autostart_error = None;
                Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            crate::system::autostart::set_enabled(value)
                        })
                        .await
                        .map_err(|e| e.to_string())
                        .and_then(|v| v)
                    },
                    Message::AutostartLoaded,
                )
            }
            Message::AutostartLoaded(result) => {
                self.autostart_busy = false;
                match result {
                    Ok(value) => {
                        self.autostart_enabled = value;
                        self.autostart_error = None;
                    }
                    Err(error) => {
                        self.autostart_error =
                            Some(format!("Could not configure autostart: {error}"))
                    }
                }
                Task::none()
            }

            Message::AutomaticUpdates(value) => {
                self.update_preferences.automatic = value;
                if let Err(e) = self.update_preferences.save() {
                    self.update_status = format!("Could not save update preferences: {e}");
                }
                Task::none()
            }
            Message::PreviewUpdates(value) => {
                if self.update_busy {
                    return Task::none();
                }
                self.update_preferences.preview = value;
                self.update_available = None;
                self.update_notes.clear();
                self.update_prepared = None;
                if let Err(e) = self.update_preferences.save() {
                    self.update_status = format!("Could not save update preferences: {e}");
                }
                Task::done(Message::CheckUpdates)
            }
            Message::UpdateTick => {
                if self.update_busy {
                    if let Ok(progress) = self.update_progress.lock() {
                        if !progress.is_empty() {
                            self.update_status = progress.clone();
                        }
                    }
                }
                if self.update_preferences.due()
                    && updates::now().saturating_sub(self.update_last_attempt) >= 3600
                {
                    return Task::done(Message::CheckUpdates);
                }
                Task::none()
            }
            Message::CheckUpdates => {
                if self.update_busy || self.update_installed || self.update_prepared.is_some() {
                    return Task::none();
                }
                self.update_busy = true;
                self.update_last_attempt = updates::now();
                self.update_status = "Checking for updates…".into();
                if let Ok(mut progress) = self.update_progress.lock() {
                    progress.clear();
                }
                Task::perform(
                    updates::check(self.update_package.clone(), self.update_preferences.preview),
                    Message::UpdatesChecked,
                )
            }
            Message::UpdatesChecked(result) => {
                self.update_busy = false;
                match result {
                    Ok(available) => {
                        self.update_notes = available
                            .as_ref()
                            .map(|update| super::release_notes::parse(&update.notes))
                            .unwrap_or_default();
                        self.update_preferences.last_check = updates::now();
                        self.update_status = available
                            .as_ref()
                            .map(|u| format!("Update available: {}", u.version))
                            .unwrap_or_else(|| "You’re up to date.".into());
                        self.update_available = available;
                        if let Err(e) = self.update_preferences.save() {
                            self.update_status
                                .push_str(&format!(" Could not save last check: {e}"));
                        }
                    }
                    Err(e) => self.update_status = format!("Could not check for updates: {e}"),
                }
                Task::none()
            }
            Message::OpenUpdates => {
                self.setup = Setup::Idle;
                self.selected_tab = Tab::Settings;
                iced::widget::operation::snap_to_end("main-scroll")
            }
            Message::OpenReleaseLink(url) => {
                if reqwest::Url::parse(&url)
                    .is_ok_and(|url| matches!(url.scheme(), "https" | "http"))
                {
                    return Task::perform(
                        async move {
                            let mut command = if std::path::Path::new("/.flatpak-info").exists() {
                                let mut command = tokio::process::Command::new("flatpak-spawn");
                                command.args(["--host", "xdg-open"]);
                                command
                            } else {
                                let mut command = tokio::process::Command::new("xdg-open");
                                // The desktop browser must use host libraries, not those
                                // bundled by the AppImage launcher.
                                if std::env::var_os("APPIMAGE").is_some()
                                    || std::env::var_os("APPDIR").is_some()
                                {
                                    command.env_remove("LD_LIBRARY_PATH");
                                    command.env_remove("LD_PRELOAD");
                                }
                                command
                            };
                            match command.arg(&url).status().await {
                                Ok(status) if status.success() => {}
                                Ok(status) => error!("Could not open release link {url}: {status}"),
                                Err(error) => error!("Could not open release link {url}: {error}"),
                            }
                        },
                        |_| Message::TrayUpdated,
                    );
                }
                Task::none()
            }
            Message::DownloadUpdate => {
                if self.update_busy || self.update_installed {
                    return Task::none();
                }
                if self.update_prepared.is_some() {
                    return Task::none();
                }
                let Some(available) = self.update_available.clone() else {
                    return Task::none();
                };
                self.update_busy = true;
                self.update_status = "Downloading update…".into();
                if let Ok(mut progress) = self.update_progress.lock() {
                    progress.clear();
                }
                Task::perform(
                    updates::prepare(
                        self.update_package.clone(),
                        available,
                        self.update_progress.clone(),
                    ),
                    Message::UpdateDownloaded,
                )
            }
            Message::UpdateDownloaded(result) => {
                self.update_busy = false;
                if let Ok(mut progress) = self.update_progress.lock() {
                    progress.clear();
                }
                match result {
                    Ok(prepared) => {
                        self.update_prepared = Some(prepared);
                        self.update_status = "Download complete. Click Install when you’re ready. The system may ask for your password.".into();
                    }
                    Err(e) => self.update_status = format!("Could not download update: {e}"),
                }
                Task::none()
            }
            Message::InstallUpdate => {
                if self.update_busy || self.update_installed {
                    return Task::none();
                }
                let Some(prepared) = self.update_prepared.clone() else {
                    return Task::none();
                };
                self.update_busy = true;
                self.update_status =
                    "Installing update… Confirm any system authorization prompt.".into();
                if let Ok(mut progress) = self.update_progress.lock() {
                    progress.clear();
                }
                Task::perform(
                    updates::install(prepared, self.update_progress.clone()),
                    Message::UpdateInstalled,
                )
            }
            Message::UpdateInstalled(result) => {
                self.update_busy = false;
                self.update_prepared = None;
                if let Ok(mut progress) = self.update_progress.lock() {
                    progress.clear();
                }
                match result {
                    Ok(()) => {
                        self.update_installed = true;
                        self.update_available = None;
                        return Task::done(Message::RestartAfterUpdate);
                    }
                    Err(e) => self.update_status = format!("Could not install update: {e}"),
                }
                Task::none()
            }
            Message::RestartAfterUpdate => {
                if !self.update_installed || self.update_busy {
                    return Task::none();
                }
                self.update_busy = true;
                self.update_status = "Update installed. Restarting…".into();
                Task::perform(
                    crate::system::restart::after_update(self.update_package.clone()),
                    Message::RestartFinished,
                )
            }
            Message::RestartFinished(result) => {
                self.update_busy = false;
                match result {
                    Ok(()) => iced::exit(),
                    Err(error) => {
                        self.update_status = format!(
                            "Update installed, but automatic restart failed: {error}. Try Restart or reopen the app."
                        );
                        Task::none()
                    }
                }
            }
            Message::RequestForget(mac) => {
                if self.devices.contains_key(&mac) && !self.forgetting.contains(&mac) {
                    self.forget_confirm = Some(mac);
                }
                Task::none()
            }
            Message::CancelForget => {
                self.forget_confirm = None;
                Task::none()
            }
            Message::ConfirmForget(mac) => {
                if self.forget_confirm.as_ref() != Some(&mac)
                    || !self.devices.contains_key(&mac)
                    || self.forgetting.contains(&mac)
                {
                    return Task::none();
                }
                self.forgetting.insert(mac.clone());
                self.errors.remove(&mac);
                let managers = self.device_managers.clone();
                let tray = self.tray_handle.as_ref().map(|h| h.0.clone());
                Task::perform(
                    async move {
                        let result =
                            crate::bluetooth::pairing::forget(&mac, &managers, &tray).await;
                        Message::ForgetFinished(mac, result)
                    },
                    |m| m,
                )
            }
            Message::ForgetFinished(mac, result) => {
                self.forgetting.remove(&mac);
                self.forget_confirm = None;
                match result {
                    Ok(()) => {
                        if let Ok(devices) = crate::utils::device_store::read() {
                            let task = self.apply_devices(devices);
                            self.save_settings();
                            return task;
                        }
                    }
                    Err(e) if self.devices.contains_key(&mac) => {
                        self.errors
                            .insert(mac, format!("Could not forget device: {e}"));
                    }
                    Err(_) => {}
                }
                Task::none()
            }
            Message::NavigateBack => {
                if let Some(id) = self.panel.take() {
                    return window::close(id);
                }
                if matches!(self.selected_tab, Tab::Rename | Tab::About) {
                    return self.update(Message::SelectTab(Tab::DeviceSettings));
                }
                if self.selected_tab == Tab::Devices && self.setup != Setup::Idle {
                    self.setup = Setup::Idle;
                    return Task::none();
                }
                if self
                    .forget_confirm
                    .as_ref()
                    .is_some_and(|mac| !self.forgetting.contains(mac))
                {
                    self.forget_confirm = None;
                    Task::none()
                } else {
                    self.selected_tab = Tab::Device;
                    Task::none()
                }
            }
            Message::ConnectNearby(id) => {
                if self.connecting.contains(&id) {
                    return Task::none();
                }
                let saved = self.devices.contains_key(&id);
                let address = if saved {
                    id.clone()
                } else if let Some(address) =
                    self.nearby.get(&id).and_then(|d| d.connect_address.clone())
                {
                    address
                } else {
                    return Task::none();
                };
                if !saved {
                    self.setup = Setup::Pairing;
                    self.setup_target = Some((id.clone(), address.clone()));
                }
                if saved {
                    self.selected_device = Some(id.clone());
                    self.save_settings();
                }
                self.connecting.insert(id.clone());
                self.errors.remove(&id);
                Task::perform(
                    async move {
                        let target = address.clone();
                        let result = crate::utils::device_store::run(address, async move {
                            crate::bluetooth::le::connect_airpods(&target, !saved).await
                        })
                        .await
                        .unwrap_or_else(|| {
                            Err("Connection cancelled because pairing was removed.".into())
                        });
                        Message::ConnectFinished(id, result)
                    },
                    |m| m,
                )
            }
            Message::ConnectFinished(id, result) => {
                if !self.connecting.remove(&id) {
                    return Task::none();
                }
                if self.setup == Setup::Pairing
                    && let Some((target, address)) = &self.setup_target
                    && target == &id
                {
                    self.setup = if result.is_ok() {
                        Setup::Done
                    } else {
                        Setup::Failed
                    };
                    if result.is_ok() && self.devices.contains_key(address) {
                        self.selected_device = Some(address.clone());
                        self.save_settings();
                    }
                }
                match result {
                    Ok(()) => {
                        if let Some(device) = self.nearby.get_mut(&id) {
                            device.connected = true;
                            device.paired = true;
                        }
                    }
                    Err(error) => {
                        self.errors.insert(id, error);
                    }
                }
                Task::none()
            }
            Message::TrayUpdated => Task::none(),
            Message::FocusNext(reverse) => {
                if reverse {
                    iced::widget::operation::focus_previous()
                } else {
                    iced::widget::operation::focus_next()
                }
            }
            Message::WindowOpened(id) => {
                self.window = Some(id);
                Task::none()
            }
            Message::WindowClosed(id) => {
                if self.panel == Some(id) {
                    self.panel = None;
                }
                if self.window == Some(id) {
                    self.window = None;
                }
                Task::none()
            }
            Message::SelectDevice(device) => {
                self.setup = Setup::Idle;
                if !self.devices.contains_key(&device) {
                    return Task::none();
                }
                self.selected_device = Some(device);
                self.selected_tab = Tab::Device;
                self.save_settings();
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.setup = Setup::Idle;
                if tab == Tab::Rename {
                    self.rename = self
                        .selected_device
                        .as_ref()
                        .and_then(|id| self.device_states.get(id))
                        .map(|DeviceState::AirPods(s)| s.device_name.clone())
                        .unwrap_or_default();
                }
                self.selected_tab = tab;
                iced::widget::operation::snap_to("main-scroll", scrollable::RelativeOffset::START)
            }
            Message::ThemeSelected(theme) => {
                self.selected_theme = theme;
                self.save_settings();
                Task::none()
            }
            Message::TrayTextModeChanged(value) => {
                self.tray_text_mode = value;
                self.save_settings();
                self.refresh_tray()
            }
            Message::StemControlChanged(value) => {
                self.stem_control = value;
                self.save_settings();
                Task::none()
            }
            Message::CopyToClipboard(value) => iced::clipboard::write(value),
            Message::RenameEdited(value) => {
                self.rename = value;
                Task::none()
            }
            Message::CancelRename => self.update(Message::SelectTab(Tab::DeviceSettings)),
            Message::Run(mac, command) => {
                if self.pending.contains_key(&mac)
                    || !self.bluetooth_state.connected_devices.contains(&mac)
                {
                    return Task::none();
                }
                if matches!(&command, Command::Rename(name) if name.trim().is_empty()) {
                    return Task::none();
                }
                self.next_command += 1;
                let token = self.next_command;
                self.pending.insert(mac.clone(), token);
                self.errors.remove(&mac);
                let revision = *self
                    .event_versions
                    .get(&(mac.clone(), command_key(&command)))
                    .unwrap_or(&0);
                let managers = self.device_managers.clone();
                Task::perform(
                    async move {
                        let result = tokio::time::timeout(
                            std::time::Duration::from_secs(8),
                            send_command(managers, &mac, &command),
                        )
                        .await
                        .unwrap_or_else(|_| Err("The device did not respond. Try again.".into()));
                        Message::CommandFinished(mac, token, revision, command, result)
                    },
                    |m| m,
                )
            }
            Message::CommandFinished(mac, token, revision, command, result) => {
                if !finish_pending(&mut self.pending, &mac, token) {
                    return Task::none();
                }
                match result {
                    Err(e) => {
                        self.errors
                            .insert(mac, format!("Could not apply change. {e}"));
                    }
                    Ok(()) => {
                        if self
                            .event_versions
                            .get(&(mac.clone(), command_key(&command)))
                            .copied()
                            .unwrap_or(0)
                            == revision
                        {
                            if let Some(state) = self.device_states.get_mut(&mac) {
                                apply_command(state, &command);
                            }
                        }
                        if let Command::Rename(name) = command {
                            match crate::utils::device_store::update(|devices| {
                                if let Some(device) = devices.get_mut(&mac) {
                                    device.name = name.clone();
                                }
                            }) {
                                Ok(devices) => self.devices = devices,
                                Err(e) => {
                                    self.app_error =
                                        Some(format!("Name changed, but could not save it: {e}"))
                                }
                            }
                            self.rename = name;
                            if self.selected_tab == Tab::Rename
                                && self.selected_device.as_ref() == Some(&mac)
                            {
                                self.selected_tab = Tab::DeviceSettings;
                            }
                        }
                    }
                }
                Task::none()
            }
            Message::BluetoothMessage(ui_message) => match ui_message {
                BluetoothUIMessage::DevicesChanged(devices) => {
                    let previous = self.selected_device.clone();
                    let close = self.apply_devices(devices);
                    if self.selected_device != previous {
                        self.save_settings();
                    }
                    Task::batch([
                        close,
                        Task::perform(wait_for_message(self.ui_rx.clone()), |m| m),
                    ])
                }
                BluetoothUIMessage::PairingError(error) => {
                    self.pairing_error = Some(error);
                    self.finish_startup();
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m)
                }
                BluetoothUIMessage::PairingReady => {
                    self.finish_startup();
                    self.pairing_error = None;
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m)
                }

                BluetoothUIMessage::DiscoveryReady => {
                    if self.discovery_error.take().is_some() {
                        self.search_start = std::time::Instant::now();
                    }
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m)
                }
                BluetoothUIMessage::NearbyAirPods(device) => {
                    self.discovery_error = None;
                    let wait = Task::perform(wait_for_message(self.ui_rx.clone()), |m| m);
                    self.receive_nearby(device);
                    wait
                }
                BluetoothUIMessage::NearbyLost(id) => {
                    self.nearby.remove(&id);
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m)
                }
                BluetoothUIMessage::DiscoveryError(error) => {
                    self.discovery_error = Some(error);
                    self.finish_startup();
                    self.nearby.clear();
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m)
                }

                BluetoothUIMessage::TrayReady(handle) => {
                    self.tray_handle = Some(handle);
                    Task::batch([
                        self.refresh_tray(),
                        Task::perform(wait_for_message(self.ui_rx.clone()), |m| m),
                    ])
                }
                BluetoothUIMessage::OpenPanel(device) => Task::batch([
                    self.open_panel(None, device),
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m),
                ]),
                BluetoothUIMessage::TogglePanel(x, y, device) => Task::batch([
                    self.toggle_panel(x, y, device),
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m),
                ]),
                BluetoothUIMessage::OpenWindow => Task::batch([
                    self.open_main(),
                    Task::perform(wait_for_message(self.ui_rx.clone()), |m| m),
                ]),
                BluetoothUIMessage::DeviceConnected(mac) => {
                    if !crate::utils::device_store::read().is_ok_and(|d| d.contains_key(&mac)) {
                        return Task::perform(wait_for_message(self.ui_rx.clone()), |m| m);
                    }

                    let ui_rx = Arc::clone(&self.ui_rx);
                    let wait_task = Task::perform(wait_for_message(ui_rx), |msg| msg);
                    debug!(
                        "Device connected: {}. Adding to connected devices list",
                        mac
                    );
                    let mut already_connected = false;
                    for device in &self.bluetooth_state.connected_devices {
                        if device == &mac {
                            already_connected = true;
                            break;
                        }
                    }
                    if !already_connected {
                        self.bluetooth_state.connected_devices.push(mac.clone());
                    }

                    self.devices = read_devices();
                    self.errors.remove(&mac);
                    let requested = self
                        .setup_target
                        .as_ref()
                        .is_some_and(|(_, addr)| addr == &mac)
                        && matches!(self.setup, Setup::Pairing | Setup::Done);
                    if requested
                        || self
                            .selected_device
                            .as_ref()
                            .is_none_or(|id| !self.bluetooth_state.connected_devices.contains(id))
                    {
                        self.selected_device = Some(mac.clone());
                        self.save_settings();
                    }

                    if self.setup == Setup::Prepare && self.devices.len() == 1 {
                        self.setup = Setup::Idle;
                        self.selected_tab = Tab::Device;
                    }
                    let type_ = self.devices.get(&mac).map(|d| d.type_.clone());
                    match type_ {
                        Some(DeviceType::AirPods) => {
                            let device_managers = self.device_managers.blocking_read();
                            let Some(device_manager) = device_managers.get(&mac) else {
                                return wait_task;
                            };
                            let Some(aacp_manager) = device_manager.get_aacp() else {
                                return wait_task;
                            };
                            let aacp_manager_state = aacp_manager.state.clone();
                            let state = aacp_manager_state.blocking_lock();
                            debug!("AACP manager found for AirPods device {}", mac);
                            let device_name = self
                                .devices
                                .get(&mac)
                                .map(|device| device.name.clone())
                                .unwrap_or_else(|| "Your headphones".into());
                            self.device_states.insert(mac.clone(), DeviceState::AirPods(AirPodsState {
                                    device_name,
                                    battery: state.battery_info.clone(),
                                    noise_control_mode: state.control_command_status_list.iter().find_map(|status| {
                                        if status.identifier == ControlCommandIdentifiers::ListeningMode {
                                            status.value.first().map(AirPodsNoiseControlMode::from_byte)
                                        } else {
                                            None
                                        }
                                    }).unwrap_or(AirPodsNoiseControlMode::Transparency),
                                    conversation_awareness_enabled: state.control_command_status_list.iter().any(|status| {
                                        status.identifier == ControlCommandIdentifiers::ConversationDetectConfig &&
                                        matches!(status.value.as_slice(), [0x01])
                                    }),
                                    personalized_volume_enabled: state.control_command_status_list.iter().any(|status| {
                                        status.identifier == ControlCommandIdentifiers::AdaptiveVolumeConfig &&
                                        matches!(status.value.as_slice(), [0x01])
                                    }),
                                    allow_off_mode: state.control_command_status_list.iter().any(|status| {
                                        status.identifier == ControlCommandIdentifiers::AllowOffOption &&
                                        matches!(status.value.as_slice(), [0x01])
                                    }),
                                }));
                        }
                        _ => {}
                    }

                    Task::batch([wait_task, self.refresh_tray()])
                }
                BluetoothUIMessage::DeviceDisconnected(mac) => {
                    let ui_rx = Arc::clone(&self.ui_rx);
                    let wait_task = Task::perform(wait_for_message(ui_rx), |msg| msg);
                    debug!("Device disconnected: {}", mac);

                    self.bluetooth_state
                        .connected_devices
                        .retain(|device| device != &mac);

                    self.device_states.remove(&mac);
                    if self.setup == Setup::Done
                        && self
                            .setup_target
                            .as_ref()
                            .is_some_and(|(_, addr)| addr == &mac)
                    {
                        self.setup = Setup::Idle;
                        self.selected_tab = self.landing_tab();
                    }
                    self.pending.remove(&mac);
                    self.errors.remove(&mac);
                    if self.selected_device.as_ref() == Some(&mac) {
                        if let Some(other) = self.bluetooth_state.connected_devices.first() {
                            self.selected_device = Some(other.clone());
                        }
                        if matches!(
                            self.selected_tab,
                            Tab::Device | Tab::DeviceSettings | Tab::Rename | Tab::About
                        ) {
                            self.selected_tab = self.landing_tab();
                        }
                    }

                    Task::batch(vec![wait_task])
                }
                BluetoothUIMessage::AACPUIEvent(mac, event) => {
                    let ui_rx = Arc::clone(&self.ui_rx);
                    let wait_task = Task::perform(wait_for_message(ui_rx), |msg| msg);
                    debug!("AACP UI Event for {}: {:?}", mac, event);
                    if !self.bluetooth_state.connected_devices.contains(&mac) {
                        return wait_task;
                    }
                    if let AACPEvent::ControlCommand(status) = &event {
                        *self
                            .event_versions
                            .entry((mac.clone(), status.identifier as u8))
                            .or_default() += 1;
                    }
                    match event {
                        AACPEvent::ControlCommand(status) => match status.identifier {
                            ControlCommandIdentifiers::ListeningMode => {
                                let mode = status
                                    .value
                                    .first()
                                    .map(AirPodsNoiseControlMode::from_byte)
                                    .unwrap_or(AirPodsNoiseControlMode::Transparency);
                                if let Some(DeviceState::AirPods(state)) =
                                    self.device_states.get_mut(&mac)
                                {
                                    state.noise_control_mode = mode;
                                }
                            }
                            ControlCommandIdentifiers::ConversationDetectConfig => {
                                let is_enabled = match status.value.as_slice() {
                                    [0x01] => true,
                                    [0x02] => false,
                                    _ => {
                                        error!(
                                            "Unknown Conversation Detect Config value: {:?}",
                                            status.value
                                        );
                                        false
                                    }
                                };
                                if let Some(DeviceState::AirPods(state)) =
                                    self.device_states.get_mut(&mac)
                                {
                                    state.conversation_awareness_enabled = is_enabled;
                                }
                            }
                            ControlCommandIdentifiers::AdaptiveVolumeConfig => {
                                let is_enabled = match status.value.as_slice() {
                                    [0x01] => true,
                                    [0x02] => false,
                                    _ => {
                                        error!(
                                            "Unknown Adaptive Volume Config value: {:?}",
                                            status.value
                                        );
                                        false
                                    }
                                };
                                if let Some(DeviceState::AirPods(state)) =
                                    self.device_states.get_mut(&mac)
                                {
                                    state.personalized_volume_enabled = is_enabled;
                                }
                            }
                            ControlCommandIdentifiers::AllowOffOption => {
                                let is_enabled = match status.value.as_slice() {
                                    [0x01] => true,
                                    [0x02] => false,
                                    _ => {
                                        error!(
                                            "Unknown Allow Off Option value: {:?}",
                                            status.value
                                        );
                                        false
                                    }
                                };
                                if let Some(DeviceState::AirPods(state)) =
                                    self.device_states.get_mut(&mac)
                                {
                                    state.allow_off_mode = is_enabled;
                                }
                            }
                            _ => {
                                debug!("Unhandled Control Command Status: {:?}", status);
                            }
                        },
                        AACPEvent::BatteryInfo(battery_info) => {
                            if let Some(DeviceState::AirPods(state)) =
                                self.device_states.get_mut(&mac)
                            {
                                state.battery = battery_info;
                                debug!("Updated battery info for {}: {:?}", mac, state.battery);
                            }
                        }
                        _ => {}
                    }
                    Task::batch(vec![wait_task])
                }
            },
        }
    }
    fn receive_nearby(&mut self, mut device: NearbyAirPods) {
        let id = device.id.clone();
        // Classic inquiry and LE advertisements can describe the same target.
        // A Classic update carries no battery/lid data; preserve the LE snapshot.
        if device.lid_counter.is_none()
            && !device.pairing
            && let Some(previous) = self.nearby.get(&id)
        {
            device.battery = previous.battery.clone();
            device.lid_open = previous.lid_open;
            device.lid_counter = previous.lid_counter;
            device.pairing = previous.pairing;
        }
        self.nearby.insert(id, device);
    }
    fn visible_nearby(&self) -> Vec<&NearbyAirPods> {
        let mut nearby: Vec<_> = self
            .nearby
            .values()
            .filter(|d| {
                d.connect_address.is_some()
                    && !self.devices.contains_key(&d.id)
                    && !self
                        .devices
                        .contains_key(d.connect_address.as_ref().unwrap_or(&d.id))
                    && !d.connected
                    && !self
                        .bluetooth_state
                        .connected_devices
                        .contains(d.connect_address.as_ref().unwrap_or(&d.id))
            })
            .collect();
        nearby.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        nearby
    }
    fn setup_view(&self) -> Element<'_, Message> {
        let mut body = column![].spacing(14);
        let cancel = link("Cancel", Message::SelectTab(Tab::Devices));
        let (title, status) = match self.setup {
            Setup::Prepare => ("Prepare your AirPods", "Step 1 of 3  ·  Pairing mode"),
            Setup::Search => ("Nearby headphones", "Step 2 of 3  ·  Choose your AirPods"),
            Setup::Pairing => ("Connecting…", "Confirm the Bluetooth request if prompted."),
            Setup::Done => ("Connected", "Step 3 of 3  ·  Ready to listen"),
            Setup::Failed => ("Connection failed", "Check your headphones and try again."),
            _ => return muted("Checking saved headphones…").into(),
        };
        if matches!(self.setup, Setup::Prepare | Setup::Search)
            && let Some(error) = &self.discovery_error
        {
            return body
                .push(showcase(
                    "Bluetooth unavailable".into(),
                    "Waiting for Bluetooth",
                    false,
                    None,
                ))
                .push(card(muted(error)))
                .push(cancel)
                .into();
        }
        let nearby = self.visible_nearby();
        let timed_out = self.search_start.elapsed().as_secs() >= 20;
        let pulse = self.setup == Setup::Pairing
            || (self.setup == Setup::Search
                && nearby.is_empty()
                && !timed_out
                && self.discovery_error.is_none());
        body = body.push(showcase(
            title.into(),
            status,
            false,
            match self.setup {
                Setup::Prepare => Some(Illustration::Case(self.phase / 40.)),
                Setup::Done => Some(Illustration::Success),
                _ if pulse => Some(Illustration::Search(self.phase / 40.)),
                _ => None,
            },
        ));
        match self.setup {
            Setup::Prepare => {
                let steps = column![
                    text("Turn on Bluetooth").size(17),
                    muted("Keep your headphones close to this computer."),
                    text("Enable pairing mode").size(17),
                    muted("Open the case and use the pairing control for your model until the light flashes white."),
                    muted("For AirPods Max, hold the noise control button.")
                ].spacing(9);
                return body
                    .push(card(steps))
                    .push(action("Start search", Some(Message::Search), true))
                    .push(cancel)
                    .into();
            }
            Setup::Pairing => {
                return body
                    .push(muted("You can leave this screen while Bluetooth connects."))
                    .into();
            }
            Setup::Done => {
                if let Some((_, address)) = &self.setup_target
                    && let Some(device) = self.devices.get(address)
                {
                    let open = Message::SelectDevice(address.clone());
                    return body
                        .push(text(&device.name).size(20))
                        .push(action("Open overview", Some(open), true))
                        .into();
                }
                return body
                    .push(muted("Waiting for the system to refresh saved headphones…"))
                    .push(link("See devices", Message::SelectTab(Tab::Devices)))
                    .into();
            }
            Setup::Failed => {
                if let Some((id, _)) = &self.setup_target
                    && let Some(error) = self.errors.get(id)
                {
                    body = body.push(card(muted(error)));
                }
                return body
                    .push(action("Try again", Some(Message::StartSetup), true))
                    .push(cancel)
                    .into();
            }
            _ => {}
        }
        if nearby.is_empty() {
            if timed_out {
                body = body
                    .push(text("No headphones found"))
                    .push(muted(
                        "Check that the indicator flashes white and move the headphones closer.",
                    ))
                    .push(action("Search again", Some(Message::Search), true));
            } else {
                body = body.push(muted("Searching for nearby AirPods…"));
            }
        }
        for device in nearby {
            let busy = self.connecting.contains(&device.id);
            let label = match (busy, device.paired) {
                (true, false) => "Pairing…",
                (true, true) => "Connecting…",
                (false, false) => "Pair",
                (false, true) => "Connect",
            };
            let mut entry = column![
                text(&device.name).size(18),
                muted(&device.id),
                action(
                    label,
                    (!busy && device.connect_address.is_some())
                        .then(|| Message::ConnectNearby(device.id.clone())),
                    true
                )
            ]
            .spacing(8);
            if let Some(error) = self.errors.get(&device.id) {
                entry = entry.push(muted(error));
            }
            if !device.paired {
                entry = entry.push(muted(
                    "Put your AirPods in pairing mode until the indicator flashes white.",
                ));
            }
            if device.connect_address.is_none() {
                entry = entry.push(muted("Waiting for a Bluetooth pairing address…"));
            }
            body = body.push(card(entry));
        }
        body.push(cancel).into()
    }

    fn panel_view(&self) -> Element<'_, Message> {
        let mut body = column![].spacing(10);
        let connected = &self.bluetooth_state.connected_devices;
        let current = self
            .panel_device
            .as_ref()
            .or(self.selected_device.as_ref())
            .filter(|id| connected.contains(id))
            .or_else(|| connected.first());
        if let Some(id) = current {
            let state = match self.device_states.get(id) {
                Some(DeviceState::AirPods(state)) => Some(state),
                _ => None,
            };
            let name = self
                .devices
                .get(id)
                .map(|d| d.name.as_str())
                .or_else(|| state.map(|s| s.device_name.as_str()))
                .unwrap_or("AirPods");
            let over_ear = state.is_some_and(|s| {
                s.battery
                    .iter()
                    .any(|b| b.component == crate::bluetooth::aacp::BatteryComponent::Headphone)
            });
            let busy = self.pending.contains_key(id);
            let title = text(panel_title(name))
                .size(15)
                .wrapping(iced::widget::text::Wrapping::None)
                .width(Length::Fill);
            body = body.push(
                container(
                    row![
                        device_picture(over_ear)
                            .width(if over_ear { 90 } else { 68 })
                            .height(if over_ear { 92 } else { 42 }),
                        column![title, muted(if busy { "Updating…" } else { "Connected" })]
                            .spacing(3)
                            .width(Length::Fill),
                        link("Open  ›", Message::OpenMain),
                        link("×", Message::NavigateBack)
                    ]
                    .spacing(4)
                    .align_y(Center),
                )
                .padding([10, 8])
                .style(showcase_style),
            );
            if let Some(state) = state {
                body = body
                    .push(super::airpods::battery_cards(&state.battery, true))
                    .push(super::airpods::listening_controls(id, state, busy, true));
            } else {
                body = body.push(muted("Reading device information…"));
            }
            if let Some(error) = self.errors.get(id) {
                body = body.push(muted(error));
            }
        } else {
            body = body
                .push(showcase("AirPods".into(), "Not connected", false, None))
                .push(
                    container(muted("Connect your AirPods in Bluetooth settings."))
                        .center_x(Length::Fill),
                )
                .push(action("Open AirPods Driver", Some(Message::OpenMain), true))
                .push(container(link("Close", Message::NavigateBack)).center_x(Length::Fill));
        }
        scrollable(body.padding(14).width(Length::Fill))
            .height(Length::Fill)
            .into()
    }

    fn view(&self, id: window::Id) -> Element<'_, Message> {
        if self.panel == Some(id) {
            return self.panel_view();
        }
        if let Some(mac) = self
            .forget_confirm
            .as_ref()
            .filter(|mac| self.devices.contains_key(*mac))
        {
            let name = &self.devices[mac].name;
            let busy = self.forgetting.contains(mac);
            return container(scrollable(column![
                showcase(name.clone(),"Remove Bluetooth pairing",name.to_lowercase().contains("airpods max"),None),
                text("Forget this device?").size(24),
                muted("Bluetooth pairing with this computer will be removed. Pair the headphones again to reconnect."),
                row![action("Cancel", (!busy).then_some(Message::CancelForget), false),
                    action(if busy { "Forgetting…" } else { "Forget device" }, (!busy).then(|| Message::ConfirmForget(mac.clone())), false)].spacing(8)
            ].spacing(20).padding(24)))
                .width(Length::Fill).height(Length::Fill).into();
        }
        let devices = &self.devices;
        let header = card(
            row![
                action(
                    "Overview",
                    Some(Message::SelectTab(Tab::Device)),
                    matches!(
                        self.selected_tab,
                        Tab::Device | Tab::DeviceSettings | Tab::Rename | Tab::About
                    )
                ),
                action(
                    "Devices",
                    Some(Message::SelectTab(Tab::Devices)),
                    self.selected_tab == Tab::Devices
                ),
                action(
                    "Settings",
                    Some(Message::SelectTab(Tab::Settings)),
                    self.selected_tab == Tab::Settings
                )
            ]
            .spacing(3),
        )
        .padding(4);
        let mut body = column![].spacing(12);
        if self.selected_tab != Tab::Settings
            && (self.update_available.is_some() || self.update_installed)
        {
            body = body.push(self.update_card());
        }
        if let Some(error) = &self.pairing_error {
            body = body.push(card(text(error).size(13)));
        }
        if let Some(error) = &self.app_error {
            body = body.push(card(
                text(error)
                    .size(13)
                    .color(iced::Color::from_rgb8(195, 65, 55)),
            ));
        }
        match self.selected_tab {
            Tab::Device if self.setup == Setup::Waiting && self.devices.is_empty() => {
                body = body.push(showcase(
                    "AirPods".into(),
                    "Checking saved headphones…",
                    false,
                    None,
                ))
            }
            Tab::Devices if self.setup != Setup::Idle => body = body.push(self.setup_view()),
            Tab::Devices => {
                body = body.push(text("My devices").size(24));
                let mut choices: Vec<_> = devices.keys().collect();
                choices.sort_by_key(|id| (devices[*id].name.to_lowercase(), *id));
                if let Some(device) = self
                    .selected_device
                    .as_ref()
                    .filter(|id| self.bluetooth_state.connected_devices.contains(id))
                    .and_then(|id| devices.get(id))
                {
                    let name = &device.name;
                    body = body.push(showcase(
                        name.clone(),
                        "Connected",
                        name.to_lowercase().contains("airpods max"),
                        None,
                    ));
                }
                if choices.is_empty() {
                    body = body.push(showcase(
                        "No saved headphones".into(),
                        "Add AirPods to get started",
                        false,
                        None,
                    ));
                }
                for id in choices {
                    let connected = self.bluetooth_state.connected_devices.contains(id);
                    let busy = self.connecting.contains(id);
                    let mut entry = column![
                        text(&devices[id].name).size(17),
                        muted(if connected {
                            "Connected"
                        } else {
                            "Not connected"
                        })
                    ]
                    .spacing(5);
                    if let Some(error) = self.errors.get(id) {
                        entry = entry.push(muted(error));
                    }
                    let open = Message::SelectDevice(id.clone());
                    if connected {
                        entry = entry.push(action("Open overview", Some(open), true));
                    } else {
                        entry = entry.push(
                            row![
                                action("Details", Some(open), false),
                                action(
                                    if busy { "Connecting…" } else { "Connect" },
                                    (!busy).then(|| Message::ConnectNearby(id.clone())),
                                    true
                                )
                            ]
                            .spacing(8),
                        );
                    }
                    body = body.push(card(entry));
                }
                body = body.push(action("+  Add device", Some(Message::StartSetup), true));
            }
            Tab::Settings => {
                body = body.push(text("App settings").size(24))
                    .push(text("Appearance").size(15))
                    .push(row![action("Light", Some(Message::ThemeSelected(MyTheme::Light)), self.selected_theme == MyTheme::Light), action("Dark", Some(Message::ThemeSelected(MyTheme::Dark)), self.selected_theme == MyTheme::Dark)].spacing(8))
                    .push(setting("Start at login", "Launch minimized to the system tray when you sign in.", self.autostart_enabled, !self.autostart_busy, Message::AutostartChanged))
                    .push(setting("Battery text in tray", "Show a percentage instead of the AirPods icon.", self.tray_text_mode, true, Message::TrayTextModeChanged))
                    .push(setting("Stem track controls", "Double press to skip; triple press to go back. Turn off if your desktop already handles these gestures.", self.stem_control, true, Message::StemControlChanged));
                if let Some(error) = &self.autostart_error {
                    body = body.push(muted(error));
                }
                body = body
                    .push(text("Updates").size(20))
                    .push(muted(format!(
                        "Installed version: {}",
                        env!("CARGO_PKG_VERSION")
                    )))
                    .push(setting(
                        "Check automatically",
                        "Check for new releases once a day.",
                        self.update_preferences.automatic,
                        true,
                        Message::AutomaticUpdates,
                    ))
                    .push(setting(
                        "Preview releases",
                        "Include alpha, beta and release candidate versions.",
                        self.update_preferences.preview,
                        !self.update_busy,
                        Message::PreviewUpdates,
                    ))
                    .push(text(&self.update_status).size(13))
                    .push(
                        row![
                            action(
                                "Check for updates",
                                (!self.update_busy
                                    && !self.update_installed
                                    && self.update_prepared.is_none())
                                .then_some(Message::CheckUpdates),
                                false
                            ),
                            action(
                                if self.update_prepared.is_some() {
                                    "Install"
                                } else {
                                    "Update"
                                },
                                (!self.update_busy
                                    && self.update_available.is_some()
                                    && !self.update_installed)
                                    .then(|| if self.update_prepared.is_some() {
                                        Message::InstallUpdate
                                    } else {
                                        Message::DownloadUpdate
                                    }),
                                true
                            )
                        ]
                        .spacing(8),
                    );
                if self.update_installed {
                    body = body.push(action(
                        "Restart",
                        (!self.update_busy).then_some(Message::RestartAfterUpdate),
                        true,
                    ));
                }
            }
            _ => {
                if let Some(id) = &self.selected_device {
                    let connected = self.bluetooth_state.connected_devices.contains(id);
                    let name = self
                        .device_states
                        .get(id)
                        .map(|DeviceState::AirPods(s)| s.device_name.as_str())
                        .or_else(|| devices.get(id).map(|d| d.name.as_str()))
                        .unwrap_or("Your headphones")
                        .to_owned();
                    let busy = self.pending.contains_key(id);
                    if let Some(error) = self.errors.get(id) {
                        body = body.push(card(
                            text(error)
                                .size(13)
                                .color(iced::Color::from_rgb8(195, 65, 55)),
                        ));
                    }
                    if self.selected_tab == Tab::About {
                        body = body
                            .push(link(
                                "‹ Device settings",
                                Message::SelectTab(Tab::DeviceSettings),
                            ))
                            .push(text("About this device").size(23))
                            .push(device_information(devices.get(id), id));
                    } else if self.selected_tab == Tab::Rename {
                        body = body
                            .push(link("‹ Device settings", Message::CancelRename))
                            .push(text("Rename headphones").size(23));
                        if let Some(DeviceState::AirPods(state)) =
                            self.device_states.get(id).filter(|_| connected)
                        {
                            let valid = !busy
                                && !self.rename.trim().is_empty()
                                && self.rename.trim() != state.device_name;
                            let save = valid.then(|| {
                                Message::Run(id.clone(), Command::Rename(self.rename.trim().into()))
                            });
                            let mut input = text_input("Device name", &self.rename)
                                .padding(12)
                                .style(input_style);
                            if !busy {
                                input = input.on_input(Message::RenameEdited);
                            }
                            if let Some(message) = save.clone() {
                                input = input.on_submit(message);
                            }
                            body = body.push(card(
                                column![
                                    input,
                                    row![
                                        action(
                                            "Cancel",
                                            (!busy).then_some(Message::CancelRename),
                                            false
                                        ),
                                        action("Save", save, true)
                                    ]
                                    .spacing(8)
                                ]
                                .spacing(12),
                            ));
                        } else {
                            body = body.push(muted("Connect your headphones to rename them."));
                        }
                    } else if self.selected_tab == Tab::DeviceSettings {
                        body = body
                            .push(link("‹ Overview", Message::SelectTab(Tab::Device)))
                            .push(text(name).size(23));
                        if let Some(state) = self.device_states.get(id).filter(|_| connected) {
                            let DeviceState::AirPods(state) = state;
                            body=body.push(action("Rename headphones  ›",Some(Message::SelectTab(Tab::Rename)),false))
                                .push(setting("Personalized Volume", "Adjust volume to your surroundings.", state.personalized_volume_enabled, !busy, |v| Message::Run(id.clone(), Command::Volume(v))))
                                .push(setting("Off listening mode", "Allow turning noise control off. Loud sounds are not reduced in this mode.", state.allow_off_mode, !busy, |v| Message::Run(id.clone(), Command::AllowOff(v))));
                        } else {
                            body = body
                                .push(card(muted("Connect this device to change its settings.")));
                        }
                        body=body.push(action("About this device  ›",Some(Message::SelectTab(Tab::About)),false))
                            .push(card(column![
                                text("Forget this device").size(17),
                                muted("Remove the Bluetooth pairing from this computer. Pair again to reconnect."),
                                link("Forget device…",Message::RequestForget(id.clone()))
                            ].spacing(8)));
                    } else {
                        let max = name.to_lowercase().contains("airpods max")
                            || self.device_states.get(id).is_some_and(|DeviceState::AirPods(s)| {
                                s.battery.iter().any(|b| b.component == crate::bluetooth::aacp::BatteryComponent::Headphone)
                            });
                        body = body.push(showcase(
                            name,
                            if connected {
                                "Connected"
                            } else {
                                "Not connected"
                            },
                            max,
                            None,
                        ));
                        if !connected {
                            let connecting = self.connecting.contains(id);
                            body = body
                                .push(muted(
                                    "Keep your headphones nearby and make sure Bluetooth is on.",
                                ))
                                .push(action(
                                    if connecting {
                                        "Connecting…"
                                    } else {
                                        "Connect"
                                    },
                                    (!connecting).then(|| Message::ConnectNearby(id.clone())),
                                    true,
                                ))
                                .push(link(
                                    "Choose other headphones",
                                    Message::SelectTab(Tab::Devices),
                                ));
                        } else if let Some(state) = self.device_states.get(id) {
                            match state {
                                DeviceState::AirPods(state) => {
                                    body = body
                                        .push(super::airpods::battery_view(&state.battery))
                                        .push(super::airpods::controls(id, state, busy));
                                }
                            }
                        } else {
                            body = body.push(card(muted("Reading device information…")));
                        }
                        body = body.push(link(
                            "Device Settings  ›",
                            Message::SelectTab(Tab::DeviceSettings),
                        ));
                    }
                    if busy {
                        body = body.push(muted("Applying change…"));
                    }
                } else {
                    body = body.push(card(
                        column![
                            text("Add your headphones").size(24),
                            muted("Pair AirPods to see their battery and listening controls."),
                            action("Add headphones", Some(Message::StartSetup), true)
                        ]
                        .spacing(12),
                    ));
                }
            }
        }
        container(
            column![
                header,
                scrollable(
                    body.padding(iced::Padding::default().right(10).left(3))
                        .width(Length::Fill)
                )
                .id("main-scroll")
                .height(Length::Fill)
            ]
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
    fn theme(&self, _: window::Id) -> Theme {
        self.selected_theme.into()
    }
    fn update_card(&self) -> Element<'_, Message> {
        let Some(update) = &self.update_available else {
            return card(
                column![
                    text("Update installed").size(18),
                    muted(&self.update_status),
                    action(
                        "Restart",
                        (!self.update_busy).then_some(Message::RestartAfterUpdate),
                        true
                    )
                ]
                .spacing(10),
            )
            .into();
        };
        let mut content =
            column![text(format!("Update available · {}", update.version)).size(18)].spacing(14);
        if self.update_status != format!("Update available: {}", update.version) {
            content = content.push(muted(&self.update_status));
        }
        if self.update_notes.is_empty() {
            content = content.push(muted("No release notes provided."));
        } else {
            let theme: Theme = self.selected_theme.into();
            let settings = markdown::Settings {
                h1_size: 20.into(),
                h2_size: 17.into(),
                h3_size: 15.into(),
                h4_size: 14.into(),
                spacing: 8.into(),
                ..markdown::Settings::with_text_size(13, &theme)
            };
            let notes = markdown::view(&self.update_notes, settings).map(Message::OpenReleaseLink);
            content = content.push(
                container(
                    scrollable(container(notes).padding([0, 6])).direction(
                        scrollable::Direction::Vertical(
                            scrollable::Scrollbar::new()
                                .width(4)
                                .scroller_width(4)
                                .margin(2),
                        ),
                    ),
                )
                .max_height(220),
            );
        }
        let update_button =
            iced::widget::button(text("Update").size(13).width(Length::Fill).center())
                .width(Length::Fill)
                .padding([14, 8])
                .on_press(Message::OpenUpdates)
                .style(|theme, status| iced::widget::button::Style {
                    border: iced::Border {
                        radius: 12.into(),
                        ..Default::default()
                    },
                    ..iced::widget::button::primary(theme, status)
                });
        content = content.push(super::focus::control(
            update_button,
            Some(Message::OpenUpdates),
        ));
        card(content).into()
    }
    fn subscription(&self) -> Subscription<Message> {
        let animate = if self.window.is_some()
            && self.selected_tab == Tab::Devices
            && (self.setup == Setup::Pairing
                || (self.setup == Setup::Prepare && self.discovery_error.is_none())
                || (self.setup == Setup::Search
                    && self.visible_nearby().is_empty()
                    && self.discovery_error.is_none()
                    && self.search_start.elapsed().as_secs() < 20))
        {
            iced::time::every(std::time::Duration::from_millis(40)).map(|_| Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            animate,
            window::events().filter_map(|(id, event)| match event {
                window::Event::Focused => Some(Message::PanelFocus(id, true)),
                window::Event::Unfocused => Some(Message::PanelFocus(id, false)),
                _ => None,
            }),
            iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::UpdateTick),
            window::close_events().map(Message::WindowClosed),
            iced::keyboard::listen().filter_map(|event| match event {
                iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
                    modifiers,
                    ..
                } => Some(Message::FocusNext(modifiers.shift())),
                iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                } => Some(Message::NavigateBack),
                _ => None,
            }),
        ])
    }
}

const PANEL_SIZE: Size = Size::new(364., 376.);
fn panel_title(name: &str) -> String {
    use ab_glyph::{Font, FontRef, ScaleFont};
    let font = FontRef::try_from_slice(include_bytes!("../../assets/font/DejaVuSans.ttf"))
        .expect("bundled font");
    let scaled = font.as_scaled(15.);
    let mut width = 0.;
    let mut title = String::new();
    for c in name.chars().filter(|c| !c.is_control()) {
        width += scaled.h_advance(scaled.glyph_id(c)).max(4.);
        if width > 115. {
            title.push('…');
            break;
        }
        title.push(c);
    }
    title
}
fn panel_position(size: Size, screen: Size, anchor: Option<(i32, i32)>) -> iced::Point {
    let right = (screen.width - size.width).max(0.);
    let bottom = (screen.height - size.height).max(0.);
    let Some((x, y)) = anchor.filter(|&(x, y)| {
        (x, y) != (0, 0)
            && x >= 0
            && y >= 0
            && (x as f32) < screen.width
            && (y as f32) < screen.height
    }) else {
        return iced::Point::new((right - 16.).max(0.), 48_f32.min(bottom));
    };
    let (x, y) = (x as f32, y as f32);
    let top = if y + 28. + size.height <= screen.height {
        y + 28.
    } else {
        y - size.height - 28.
    };
    iced::Point::new(
        (x - size.width / 2.).clamp(0., right),
        top.clamp(0., bottom),
    )
}
fn window_settings() -> window::Settings {
    let mut settings = window::Settings {
        size: Size::new(460., 640.),
        min_size: Some(Size::new(380., 520.)),
        decorations: true,
        icon: app_icon(),
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    {
        settings.platform_specific.application_id = "com.vitalyart.airpods-driver".into();
    }
    settings
}
fn read_devices() -> HashMap<String, DeviceData> {
    crate::utils::device_store::read().unwrap_or_default()
}
async fn wait_for_message(rx: Arc<Mutex<UnboundedReceiver<BluetoothUIMessage>>>) -> Message {
    match rx.lock().await.recv().await {
        Some(m) => Message::BluetoothMessage(m),
        None => std::future::pending().await,
    }
}
async fn send_command(
    managers: Arc<RwLock<HashMap<String, DeviceManagers>>>,
    mac: &str,
    command: &Command,
) -> Result<(), String> {
    let aacp = {
        let managers = managers.read().await;
        let manager = managers.get(mac).ok_or("Device is no longer connected.")?;
        manager.get_aacp()
    };
    let aacp = aacp.ok_or("Device controls are not ready.")?;
    let (identifier, value) = match command {
        Command::Rename(name) => {
            return aacp
                .send_rename_packet(name)
                .await
                .map_err(|e| e.to_string());
        }
        Command::Mode(mode) => (ControlCommandIdentifiers::ListeningMode, mode.to_byte()),
        Command::Conversation(v) => (
            ControlCommandIdentifiers::ConversationDetectConfig,
            if *v { 1 } else { 2 },
        ),
        Command::Volume(v) => (
            ControlCommandIdentifiers::AdaptiveVolumeConfig,
            if *v { 1 } else { 2 },
        ),
        Command::AllowOff(v) => (
            ControlCommandIdentifiers::AllowOffOption,
            if *v { 1 } else { 2 },
        ),
    };
    aacp.send_control_command(identifier, &[value])
        .await
        .map_err(|e| e.to_string())
}
fn finish_pending(pending: &mut HashMap<String, u64>, mac: &str, token: u64) -> bool {
    if pending.get(mac) != Some(&token) {
        return false;
    }
    pending.remove(mac);
    true
}
fn apply_command(state: &mut DeviceState, command: &Command) {
    match (state, command) {
        (DeviceState::AirPods(s), Command::Mode(v)) => s.noise_control_mode = v.clone(),
        (DeviceState::AirPods(s), Command::Conversation(v)) => {
            s.conversation_awareness_enabled = *v
        }
        (DeviceState::AirPods(s), Command::Volume(v)) => s.personalized_volume_enabled = *v,
        (DeviceState::AirPods(s), Command::AllowOff(v)) => s.allow_off_mode = *v,
        (DeviceState::AirPods(s), Command::Rename(v)) => s.device_name = v.clone(),
    }
}
fn device_information<'a>(device: Option<&DeviceData>, mac: &str) -> Element<'a, Message> {
    let mut fields = vec![("Bluetooth address", mac.to_string())];
    match device.and_then(|d| d.information.as_ref()) {
        Some(DeviceInformation::AirPods(info)) => fields.extend([
            ("Model", info.model_number.clone()),
            ("Manufacturer", info.manufacturer.clone()),
            ("Serial number", info.serial_number.clone()),
            ("Left serial", info.left_serial_number.clone()),
            ("Right serial", info.right_serial_number.clone()),
            ("Version 1", info.version1.clone()),
            ("Version 2", info.version2.clone()),
            ("Version 3", info.version3.clone()),
        ]),
        None => {}
    }
    let mut content = column![].spacing(12);
    for (label, value) in fields {
        content = content.push(
            column![
                muted(label),
                link(
                    if value.is_empty() {
                        "Unavailable".into()
                    } else {
                        value.clone()
                    },
                    Message::CopyToClipboard(value)
                )
            ]
            .spacing(4),
        );
    }
    card(content).into()
}
fn app_icon() -> Option<window::Icon> {
    let image = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .ok()?
        .into_rgba8();
    let (w, h) = image.dimensions();
    window::icon::from_rgba(image.into_raw(), w, h).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn successful_update_requests_restart_and_failure_does_not() {
        let mut failed = app();
        let mut app = app();
        app.update_busy = true;
        assert!(app.update(Message::UpdateInstalled(Ok(()))).units() > 0);
        assert!(app.update_installed);
        assert!(!app.update_busy);
        assert!(app.update(Message::RestartAfterUpdate).units() > 0);
        assert!(app.update_busy);
        assert_eq!(app.update(Message::RestartAfterUpdate).units(), 0);
        let task = app.update(Message::RestartFinished(Err("test failure".into())));
        assert_eq!(task.units(), 0);
        assert!(app.update_installed);
        assert!(!app.update_busy);
        assert!(app.update_status.contains("test failure"));
        assert!(app.update(Message::RestartAfterUpdate).units() > 0);

        assert_eq!(
            failed
                .update(Message::UpdateInstalled(Err("cancelled".into())))
                .units(),
            0
        );
        assert!(!failed.update_installed);
        assert_eq!(failed.update(Message::RestartAfterUpdate).units(), 0);
    }
    #[test]
    fn downloaded_update_waits_for_explicit_install_action() {
        let mut app = app();
        app.update_busy = true;
        *app.update_progress.lock().unwrap() = "Downloading: 100%".into();
        let prepared = updates::Prepared::fixture(updates::Package::Unsupported, b"download");
        let task = app.update(Message::UpdateDownloaded(Ok(prepared)));
        assert_eq!(
            task.units(),
            0,
            "Download completion must not start an installer"
        );
        assert!(!app.update_busy);
        assert!(!app.update_installed);
        assert!(app.update_prepared.is_some());
        assert!(app.update_status.contains("Click Install"));
        assert!(app.update_progress.lock().unwrap().is_empty());
        assert_eq!(app.update(Message::CheckUpdates).units(), 0);
        assert!(app.update_prepared.is_some());
        assert!(app.update(Message::InstallUpdate).units() > 0);
        assert!(app.update_busy);
    }

    #[test]
    fn update_navigation_opens_settings_and_requests_scroll() {
        let mut app = app();
        let task = app.update(Message::OpenUpdates);
        assert_eq!(app.selected_tab, Tab::Settings);
        assert!(task.units() > 0);
    }

    #[test]
    fn install_without_a_download_does_nothing() {
        let mut app = app();
        assert_eq!(app.update(Message::InstallUpdate).units(), 0);
        assert!(!app.update_busy);
    }
    fn app() -> App {
        let (_, rx) = tokio::sync::mpsc::unbounded_channel();
        let (mut app, _) = App::new(
            Arc::new(Mutex::new(rx)),
            true,
            Arc::new(RwLock::new(HashMap::new())),
        );
        app.devices.clear();
        app.selected_device = Some("pods".into());
        app.selected_tab = Tab::Device;
        app.bluetooth_state.connected_devices = vec!["pods".into()];
        app.device_states.insert("pods".into(), state());
        app
    }
    fn saved(name: &str) -> DeviceData {
        DeviceData {
            name: name.into(),
            type_: DeviceType::AirPods,
            information: None,
        }
    }
    #[test]
    fn first_snapshot_decides_landing_screen_only_once() {
        for count in 0..=2 {
            let mut app = app();
            app.bluetooth_state.connected_devices.clear();
            let devices = (0..count)
                .map(|i| (i.to_string(), saved("AirPods")))
                .collect();
            let _ = app.apply_devices(devices);
            app.finish_startup();
            assert_eq!(
                app.selected_tab,
                if count == 1 {
                    Tab::Device
                } else {
                    Tab::Devices
                }
            );
            assert_eq!(
                app.setup,
                if count == 0 {
                    Setup::Prepare
                } else {
                    Setup::Idle
                }
            );
            let _ = app.update(Message::SelectTab(Tab::Settings));
            app.finish_startup();
            assert_eq!(app.selected_tab, Tab::Settings);
        }
    }
    #[test]
    fn cancelled_setup_stays_on_devices_after_refresh() {
        let mut app = app();
        let _ = app.update(Message::StartSetup);
        let _ = app.update(Message::Search);
        assert_eq!(app.setup, Setup::Search);
        let _ = app.update(Message::NavigateBack);
        let _ = app.apply_devices(HashMap::new());
        app.finish_startup();
        assert_eq!(app.setup, Setup::Idle);
        assert_eq!(app.selected_tab, Tab::Devices);
    }
    #[test]
    fn wizard_waits_for_its_own_connection_result() {
        let mut app = app();
        app.setup = Setup::Pairing;
        app.setup_target = Some(("nearby".into(), "address".into()));
        app.connecting.extend(["nearby".into(), "other".into()]);
        let _ = app.update(Message::ConnectFinished("other".into(), Ok(())));
        assert_eq!(app.setup, Setup::Pairing);
        let _ = app.update(Message::ConnectFinished(
            "nearby".into(),
            Err("Timeout".into()),
        ));
        assert_eq!(app.setup, Setup::Failed);
        let _ = app.update(Message::Search);
        assert!(app.setup_target.is_none());
    }
    #[test]
    fn disconnect_with_multiple_pairs_opens_device_list() {
        let mut app = app();
        app.devices = HashMap::from([
            ("pods".into(), saved("Pro")),
            ("other".into(), saved("Max")),
        ]);
        let _ = app.update(Message::BluetoothMessage(
            BluetoothUIMessage::DeviceDisconnected("pods".into()),
        ));
        assert_eq!(app.selected_tab, Tab::Devices);
    }
    #[test]
    fn opening_panel_twice_preserves_window_and_target() {
        let mut app = app();
        let target = "11:22:33:44:55:66".parse().unwrap();
        let _ = app.open_panel(None, Some(target));
        let id = app.panel.unwrap();
        let _ = app.open_panel(None, Some(target));
        assert_eq!(app.panel, Some(id));
        assert_eq!(app.panel_device, Some(target.to_string()));
        let _ = app.toggle_panel(10, 10, None);
        assert!(app.panel.is_none());
    }
    #[test]
    fn panel_fits_screen_and_handles_missing_coordinates() {
        let position = |p| panel_position(PANEL_SIZE, Size::new(1280., 800.), p);
        assert_eq!(position(Some((0, 0))), position(None));
        assert_eq!(position(Some((-1, 20))), position(None));
        assert_eq!(position(Some((1270, 790))), iced::Point::new(916., 386.));
        assert_eq!(position(Some((10, 15))), iced::Point::new(0., 43.));
        assert_eq!(panel_title("AirPods Pro"), "AirPods Pro");
        assert!(panel_title(&"Я".repeat(100)).ends_with('…'));
    }
    #[test]
    fn panel_close_does_not_hide_main_window() {
        let mut app = app();
        let main = window::Id::unique();
        app.window = Some(main);
        let _ = app.toggle_panel(0, 0, None);
        let panel = app.panel.unwrap();
        let _ = app.update(Message::PanelFocus(panel, false));
        assert_eq!(app.panel, Some(panel));
        let _ = app.update(Message::PanelFocus(panel, true));
        let _ = app.update(Message::PanelFocus(main, false));
        assert_eq!(app.panel, Some(panel));
        let _ = app.update(Message::PanelFocus(panel, false));
        assert!(app.panel.is_none());
        let _ = app.update(Message::WindowClosed(panel));
        assert!(app.panel.is_none());
        assert_eq!(app.window, Some(main));
    }
    #[test]
    fn removed_device_clears_ui_state_and_selects_remaining_device() {
        let mut app = app();
        app.devices = HashMap::from([
            ("pods".into(), saved("Old")),
            ("other".into(), saved("Other")),
        ]);
        app.pending.insert("pods".into(), 2);
        app.connecting.insert("pods".into());
        app.forgetting.insert("pods".into());
        app.forget_confirm = Some("pods".into());
        app.nearby.insert("pods".into(), nearby("pods"));
        app.event_versions.insert(("pods".into(), 1), 3);
        app.receive_nearby(nearby("pods"));
        let _ = app.apply_devices(HashMap::from([("other".into(), saved("Other"))]));
        assert_eq!(app.selected_device.as_deref(), Some("other"));
        assert!(app.device_states.is_empty());
        assert!(app.pending.is_empty());
        assert!(app.event_versions.is_empty());
        assert!(app.connecting.is_empty());
        assert!(app.forgetting.is_empty());
        assert!(app.forget_confirm.is_none());
        assert!(app.bluetooth_state.connected_devices.is_empty());
        let _ = app.update(Message::ConnectFinished("pods".into(), Ok(())));
        assert!(!app.devices.contains_key("pods"));
        let _ = app.apply_devices(HashMap::new());
        assert!(app.selected_device.is_none());
    }
    #[test]
    fn forgetting_requires_confirmation_and_failure_keeps_device() {
        let mut app = app();
        app.devices.insert("pods".into(), saved("AirPods"));
        let _ = app.update(Message::ConfirmForget("pods".into()));
        assert!(app.forgetting.is_empty());
        let _ = app.update(Message::RequestForget("pods".into()));
        assert_eq!(app.forget_confirm.as_deref(), Some("pods"));
        let _ = app.update(Message::CancelForget);
        assert!(app.forget_confirm.is_none());
        let _ = app.update(Message::RequestForget("pods".into()));
        let _ = app.update(Message::ConfirmForget("pods".into()));
        assert!(app.forgetting.contains("pods"));
        let _ = app.update(Message::ForgetFinished(
            "pods".into(),
            Err("Permission denied".into()),
        ));
        assert!(app.devices.contains_key("pods"));
        assert!(app.errors["pods"].contains("Permission denied"));
        assert!(app.forgetting.is_empty());
    }
    fn nearby_app() -> App {
        let mut app = app();
        app.bluetooth_state.connected_devices.clear();
        app
    }
    fn nearby(id: &str) -> NearbyAirPods {
        NearbyAirPods {
            id: id.into(),
            name: "AirPods Pro".into(),
            connect_address: Some(id.into()),
            paired: true,
            connected: false,
            battery: vec![],
            lid_open: Some(true),
            lid_counter: Some(1),
            pairing: false,
        }
    }
    #[test]
    fn classic_inquiry_keeps_the_advertised_lid_and_battery_snapshot() {
        let mut app = nearby_app();
        let mut advertised = nearby("pods");
        advertised
            .battery
            .push(crate::bluetooth::aacp::BatteryInfo {
                component: crate::bluetooth::aacp::BatteryComponent::Case,
                level: 60,
                status: crate::bluetooth::aacp::BatteryStatus::NotCharging,
            });
        app.receive_nearby(advertised);
        let mut classic = nearby("pods");
        classic.lid_counter = None;
        classic.lid_open = None;
        app.receive_nearby(classic);
        assert_eq!(app.nearby["pods"].battery[0].level, 60);
        assert_eq!(app.nearby["pods"].lid_open, Some(true));
    }
    #[test]
    fn saved_headphones_stay_out_of_add_list_after_disconnecting() {
        let mut app = nearby_app();
        app.devices.insert("pods".into(), saved("AirPods Pro"));
        for connected in [true, false] {
            for lid_open in [Some(true), Some(false), None] {
                // Discovery can use either the saved MAC or a resolved LE identity.
                for id in ["pods", "private"] {
                    let mut device = nearby(id);
                    device.connect_address = Some("pods".into());
                    device.connected = connected;
                    device.lid_open = lid_open;
                    app.receive_nearby(device);
                    assert!(app.visible_nearby().is_empty());
                }
            }
        }
        let mut new_device = nearby("new");
        new_device.paired = false;
        app.receive_nearby(new_device);
        assert_eq!(app.visible_nearby().len(), 1);
        assert_eq!(app.visible_nearby()[0].id, "new");

        // Saving a discovered device immediately removes it from the add list.
        app.devices.insert("new".into(), saved("New AirPods"));
        assert!(app.visible_nearby().is_empty());
    }
    #[test]
    fn pairing_list_shows_audio_target_without_private_address_duplicates() {
        let mut app = nearby_app();
        for id in ["private-1", "private-2"] {
            let mut device = nearby(id);
            device.connect_address = None;
            device.paired = false;
            app.receive_nearby(device);
        }
        assert!(app.visible_nearby().is_empty());

        let mut device = nearby("classic");
        device.paired = false;
        device.pairing = true;
        device.lid_open = None;
        app.receive_nearby(device);
        let visible = app.visible_nearby();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "classic");

        // Two real audio targets with the same name remain separate devices.
        app.receive_nearby(nearby("second-classic"));
        assert_eq!(app.visible_nearby().len(), 2);
    }
    #[test]
    fn unresolved_private_address_never_starts_connection() {
        let mut app = nearby_app();
        let mut device = nearby("private");
        device.connect_address = None;
        app.receive_nearby(device);
        let _ = app.update(Message::ConnectNearby("private".into()));
        assert!(app.connecting.is_empty());
    }
    #[test]
    fn lost_device_keeps_an_active_connection_attempt() {
        let mut app = nearby_app();
        app.receive_nearby(nearby("pods"));
        app.connecting.insert("pods".into());
        let _ = app.update(Message::BluetoothMessage(BluetoothUIMessage::NearbyLost(
            "pods".into(),
        )));
        assert!(app.connecting.contains("pods"));
        let _ = app.update(Message::ConnectFinished("pods".into(), Ok(())));
        assert!(!app.connecting.contains("pods"));
    }
    #[test]
    fn failed_command_keeps_last_known_state() {
        let mut app = app();
        app.pending.insert("pods".into(), 1);
        let _ = app.update(Message::CommandFinished(
            "pods".into(),
            1,
            0,
            Command::Conversation(true),
            Err("Transport failed".into()),
        ));
        let DeviceState::AirPods(s) = &app.device_states["pods"];
        assert!(!s.conversation_awareness_enabled);
        assert!(app.errors["pods"].contains("Transport failed"));
        assert!(!app.pending.contains_key("pods"));
    }
    #[test]
    fn device_notification_wins_over_older_command_completion() {
        let mut app = app();
        app.pending.insert("pods".into(), 1);
        let _ = app.update(Message::BluetoothMessage(BluetoothUIMessage::AACPUIEvent(
            "pods".into(),
            AACPEvent::ControlCommand(crate::bluetooth::aacp::ControlCommandStatus {
                identifier: ControlCommandIdentifiers::ListeningMode,
                value: vec![4],
            }),
        )));
        let _ = app.update(Message::CommandFinished(
            "pods".into(),
            1,
            0,
            Command::Mode(AirPodsNoiseControlMode::NoiseCancellation),
            Ok(()),
        ));
        let DeviceState::AirPods(s) = &app.device_states["pods"];
        assert_eq!(s.noise_control_mode.to_byte(), 4);
    }
    #[test]
    fn disconnect_keeps_selection_and_ignores_late_completion() {
        let mut app = app();
        app.pending.insert("pods".into(), 1);
        let _ = app.update(Message::BluetoothMessage(
            BluetoothUIMessage::DeviceDisconnected("pods".into()),
        ));
        let _ = app.update(Message::CommandFinished(
            "pods".into(),
            1,
            0,
            Command::Conversation(true),
            Ok(()),
        ));
        assert_eq!(app.selected_device.as_deref(), Some("pods"));
        assert!(!app.device_states.contains_key("pods"));
        assert!(app.bluetooth_state.connected_devices.is_empty());
    }
    #[test]
    fn empty_rename_does_not_start_command() {
        let mut app = app();
        let _ = app.update(Message::Run("pods".into(), Command::Rename("  ".into())));
        assert!(app.pending.is_empty());
    }
    fn state() -> DeviceState {
        DeviceState::AirPods(AirPodsState {
            device_name: "AirPods Pro".into(),
            noise_control_mode: AirPodsNoiseControlMode::Transparency,
            conversation_awareness_enabled: false,
            personalized_volume_enabled: false,
            allow_off_mode: false,
            battery: vec![],
        })
    }
    #[test]
    fn stale_completion_cannot_finish_a_new_command() {
        let mut pending = HashMap::from([("pods".into(), 2)]);
        assert!(!finish_pending(&mut pending, "pods", 1));
        assert_eq!(pending.get("pods"), Some(&2));
        assert!(finish_pending(&mut pending, "pods", 2));
        assert!(!finish_pending(&mut pending, "pods", 2));
    }
    #[test]
    fn renaming_preserves_battery_and_listening_settings() {
        let mut device = state();
        apply_command(&mut device, &Command::Conversation(true));
        apply_command(&mut device, &Command::Rename("Work AirPods".into()));
        let DeviceState::AirPods(s) = device;
        assert_eq!(s.device_name, "Work AirPods");
        assert!(s.conversation_awareness_enabled);
        assert_eq!(
            s.noise_control_mode.to_byte(),
            AirPodsNoiseControlMode::Transparency.to_byte()
        );
    }
}

fn command_key(command: &Command) -> u8 {
    match command {
        Command::Mode(_) => ControlCommandIdentifiers::ListeningMode as u8,
        Command::Conversation(_) => ControlCommandIdentifiers::ConversationDetectConfig as u8,
        Command::Volume(_) => ControlCommandIdentifiers::AdaptiveVolumeConfig as u8,
        Command::AllowOff(_) => ControlCommandIdentifiers::AllowOffOption as u8,
        Command::Rename(_) => 255,
    }
}
