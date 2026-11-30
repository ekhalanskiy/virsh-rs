use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ru => "RU",
            Lang::En => "EN",
        }
    }

    pub fn next(self) -> Lang {
        match self {
            Lang::Ru => Lang::En,
            Lang::En => Lang::Ru,
        }
    }

    pub fn parse(s: &str) -> Option<Lang> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ru" | "rus" | "russian" | "рус" => Some(Lang::Ru),
            "en" | "eng" | "english" | "англ" => Some(Lang::En),
            _ => None,
        }
    }

    pub fn text(self) -> &'static Text {
        match self {
            Lang::Ru => &RU,
            Lang::En => &EN,
        }
    }
}

pub struct Text {
    pub title: &'static str,
    pub panel_vms: &'static str,
    pub panel_details: &'static str,
    pub col_id: &'static str,
    pub col_name: &'static str,
    pub col_state: &'static str,
    pub col_auto: &'static str,
    pub loading: &'static str,
    pub no_vms: &'static str,
    pub no_selection: &'static str,
    pub pick_hint: &'static str,
    pub lab_state: &'static str,
    pub lab_cpus: &'static str,
    pub lab_mem: &'static str,
    pub lab_auto: &'static str,
    pub lab_id: &'static str,
    pub lab_uuid: &'static str,
    pub lab_net: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    pub dash: &'static str,
    pub st_running: &'static str,
    pub st_blocked: &'static str,
    pub st_paused: &'static str,
    pub st_shutoff: &'static str,
    pub st_crashed: &'static str,
    pub st_pmsuspended: &'static str,
    pub st_other: &'static str,
    pub confirm_title: &'static str,
    pub confirm_body: &'static str,
    pub confirm_hint: &'static str,
    pub act_started: &'static str,
    pub act_shutdown: &'static str,
    pub act_destroyed: &'static str,
    pub act_reboot: &'static str,
    pub act_paused: &'static str,
    pub act_resumed: &'static str,
    pub act_auto_on: &'static str,
    pub act_auto_off: &'static str,
    pub act_failed: &'static str,
    pub act_noop: &'static str,
    pub conn_failed: &'static str,
    pub lang_switch: &'static str,
    pub help_title: &'static str,
    pub help_close: &'static str,
    pub help: &'static [(&'static str, &'static str)],
    pub footer: &'static [(&'static str, &'static str)],
}

pub static RU: Text = Text {
    title: "virsh-rs · управление виртуальными машинами",
    panel_vms: "Виртуальные машины",
    panel_details: "Подробности",
    col_id: "ID",
    col_name: "Имя",
    col_state: "Состояние",
    col_auto: "АВТО",
    loading: "читаю список ВМ…",
    no_vms: "домены не найдены",
    no_selection: "ничего не выбрано",
    pick_hint: "↑/↓ — выбрать машину",
    lab_state: "Состояние",
    lab_cpus: "vCPU",
    lab_mem: "Память",
    lab_auto: "Автозапуск",
    lab_id: "ID",
    lab_uuid: "UUID",
    lab_net: "Сеть",
    yes: "да",
    no: "нет",
    dash: "—",
    st_running: "работает",
    st_blocked: "заблокирована",
    st_paused: "пауза",
    st_shutoff: "выключена",
    st_crashed: "авария",
    st_pmsuspended: "сон",
    st_other: "прочее",
    confirm_title: "Подтверждение",
    confirm_body: "Жёстко выключить ВМ «{}»? Несохранённые данные будут потеряны.",
    confirm_hint: "y — да · n / Esc — отмена",
    act_started: "запускаю",
    act_shutdown: "отправлена команда завершения работы",
    act_destroyed: "питание отключено",
    act_reboot: "отправлена команда перезагрузки",
    act_paused: "приостановлена",
    act_resumed: "продолжена",
    act_auto_on: "автозапуск включён",
    act_auto_off: "автозапуск выключен",
    act_failed: "ошибка",
    act_noop: "действие не применимо в этом состоянии",
    conn_failed: "нет связи с libvirt",
    lang_switch: "язык RU ⇄ EN",
    help_title: "Горячие клавиши",
    help_close: "любая клавиша — закрыть",
    help: &[
        ("↑ ↓ / k j", "выбор машины"),
        ("Enter", "запустить / вежливо остановить"),
        ("s", "запустить"),
        ("h", "вежливо остановить (ACPI)"),
        ("f", "жёстко выключить (destroy)"),
        ("r", "перезагрузить"),
        ("p", "пауза / продолжить"),
        ("a", "вкл/выкл автозапуск"),
        ("g / Home / End", "в начало / в конец"),
        ("R", "обновить сейчас"),
        ("l", "язык RU ⇄ EN"),
        ("?", "эта справка"),
        ("q", "выход"),
    ],
    footer: &[
        ("↑↓", "выбор"),
        ("Enter", "старт/стоп"),
        ("s", "старт"),
        ("h", "стоп"),
        ("f", "жёстко"),
        ("p", "пауза"),
        ("a", "авто"),
        ("q", "выход"),
    ],
};

pub static EN: Text = Text {
    title: "virsh-rs · virtual machine manager",
    panel_vms: "Virtual machines",
    panel_details: "Details",
    col_id: "ID",
    col_name: "Name",
    col_state: "State",
    col_auto: "AUTO",
    loading: "reading domain list…",
    no_vms: "no domains found",
    no_selection: "nothing selected",
    pick_hint: "↑/↓ — pick a machine",
    lab_state: "State",
    lab_cpus: "vCPU",
    lab_mem: "Memory",
    lab_auto: "Autostart",
    lab_id: "ID",
    lab_uuid: "UUID",
    lab_net: "Network",
    yes: "yes",
    no: "no",
    dash: "-",
    st_running: "running",
    st_blocked: "blocked",
    st_paused: "paused",
    st_shutoff: "shut off",
    st_crashed: "crashed",
    st_pmsuspended: "suspended",
    st_other: "other",
    confirm_title: "Confirm",
    confirm_body: "Force power off VM \"{}\"? Unsaved data will be lost.",
    confirm_hint: "y — yes · n / Esc — cancel",
    act_started: "starting",
    act_shutdown: "shutdown request sent",
    act_destroyed: "power cut",
    act_reboot: "reboot request sent",
    act_paused: "paused",
    act_resumed: "resumed",
    act_auto_on: "autostart enabled",
    act_auto_off: "autostart disabled",
    act_failed: "error",
    act_noop: "not applicable in current state",
    conn_failed: "no connection to libvirt",
    lang_switch: "language RU ⇄ EN",
    help_title: "Key bindings",
    help_close: "any key to close",
    help: &[
        ("↑ ↓ / k j", "select machine"),
        ("Enter", "start / graceful shutdown"),
        ("s", "start"),
        ("h", "graceful shutdown (ACPI)"),
        ("f", "force power off (destroy)"),
        ("r", "reboot"),
        ("p", "pause / resume"),
        ("a", "toggle autostart"),
        ("g / Home / End", "go to first / last"),
        ("R", "refresh now"),
        ("l", "language RU ⇄ EN"),
        ("?", "this help"),
        ("q", "quit"),
    ],
    footer: &[
        ("↑↓", "select"),
        ("Enter", "start/stop"),
        ("s", "start"),
        ("h", "stop"),
        ("f", "force"),
        ("p", "pause"),
        ("a", "autostart"),
        ("q", "quit"),
    ],
};

fn config_file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let mut p = PathBuf::from(home);
    p.push(".config");
    p.push("virsh-rs");
    Some(p.join("lang"))
}

pub fn load_lang() -> Lang {
    config_file()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| Lang::parse(&s))
        .unwrap_or(Lang::Ru)
}

pub fn save_lang(lang: Lang) {
    if let Some(path) = config_file() {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(path, lang.code().to_ascii_lowercase());
    }
}
