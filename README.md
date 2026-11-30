# virsh-rs

[![ci](https://github.com/ekhalanskiy/virsh-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/ekhalanskiy/virsh-rs/actions/workflows/ci.yml)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

TUI для управления виртуальными машинами libvirt с консоли: список доменов,
запуск и остановка, пауза, автозапуск, переключение языка RU/EN.

Работает с системным подключением `qemu:///system` — там же, где живут машины,
созданные virt-manager/Cockpit. Подключение `qemu:///session` намеренно не
используется: оно пустое и не имеет моста br0.

## Сборка и установка

```bash
cd /mnt/SSD/Programming/Rust/Virsh-rs
cargo build --release
install -Dm755 target/release/virsh-rs ~/.local/bin/virsh-rs   # если ~/.local/bin в PATH
```

Пользователь должен быть в группах `libvirt` и `kvm` (иначе virsh вернёт
отказ в доступе — перелогиньтесь после `usermod -aG libvirt,kvm $USER`).

## Запуск

```bash
virsh-rs                 # интерактивный интерфейс
virsh-rs --lang en       # стартовать на английском (выбор запоминается в ~/.config/virsh-rs/lang)
virsh-rs --snapshot      # список ВМ в stdout и выход (скрипты)
virsh-rs --preview       # отрисовать один кадр текстом (отладка без TTY)
virsh-rs --run start Work    # выполнить одно действие и выйти
```

Действия для `--run`: `start`, `shutdown`, `destroy`, `reboot`, `suspend`,
`resume`, `autostart-on`, `autostart-off`.

## Клавиши

| Клавиша | Действие |
|---|---|
| `↑`/`↓` или `k`/`j` | выбор машины |
| `Enter` | запустить (если выключена) / вежливо остановить (если работает) |
| `s` | запустить |
| `h` | вежливая остановка (ACPI shutdown) |
| `f` | жёсткое выключение (destroy) — с подтверждением `y` |
| `r` | перезагрузка (ACPI) |
| `p` | пауза / продолжить |
| `a` | включить/выключить автозапуск |
| `R` | обновить сейчас (иначе автообновление раз в 2 с) |
| `l` | язык RU ⇄ EN |
| `?` | справка |
| `q` / `Esc` / `Ctrl+C` | выход |

## Как это устроено

* `src/virsh.rs` — тонкий слой над `virsh -c qemu:///system`. Вывод читается
  с `LC_ALL=C`, поэтому парсинг не зависит от локали системы; состояние,
  vCPU, память, автозапуск берутся из `dominfo`, сеть — из `domiflist`.
* `src/app.rs` — состояние TUI, обработка клавиш, подтверждения, сообщения.
* `src/ui.rs` — отрисовка ratatui: список + панель подробностей, всплывающие
  подтверждение и справка.
* `src/i18n.rs` — все строки на двух языках; выбор языка сохраняется.
* Опрос libvirt идёт в отдельном потоке (раз в 2 с либо сразу после действия),
  поэтому интерфейс не замирает на время вызовов virsh.

## Нюансы

* `virsh` без `-c` смотрит в `qemu:///session` и показывает пустой список —
  это главная причина «пропавших» ВМ. Программа всегда использует
  `qemu:///system`.
* `h`/`r` — это ACPI-запрос: гость без работающего acpid (или без ОС вовсе)
  его игнорирует и остаётся в состоянии `running`. Тогда `f` (destroy).
* `f` — это не удаление: домен и диск остаются, снимается только питание.
* Консоль гостя (VNC) программа не показывает: `virsh vncdisplay <vm>` и
  SSH-туннель, либо Cockpit → Machines → Console.

## Тесты

```bash
cargo test                      # парсинг вывода virsh
python3 scripts/pty_shot.py     # кадр TUI из настоящего pty (нужен pyte)
```
