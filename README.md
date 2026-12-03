# BatteryHub-Zero

Personal fork of [ferloom/Wireless-Device-Battery-Monitor](https://github.com/ferloom/Wireless-Device-Battery-Monitor)
(BatteryHub for Windows — wireless device battery levels on the taskbar, in Rust),
based on upstream `main` at commit `f1aa1d2`.

个人 fork:在上游 BatteryHub 的基础上,只为自己的设备补充电量支持。上游的完整文档
(200+ 支持设备列表、设置说明等)在 [docs/UPSTREAM_README.md](docs/UPSTREAM_README.md)。

## What this fork changes / 本 fork 的改动

### Added: Misiom (觅声) USB audio dongle battery driver

- `src/drivers/misiom.rs` — battery support for Misiom USB audio receivers, e.g. the
  **Aries Pro (白羊座 Pro) four-mode headset's 2.4 GHz dongle `39A5:3D21`** and other
  Misiom receivers on VID `39A5`.
- Registered in the poll chains (`src/device.rs`, `src/drivers/mod.rs`).
- README rows: supported / unsupported devices.

**Protocol** (recovered from the vendor's O HUB client 1.1.1 — `usbDevice.js`
`getBattery`/`parseBattery` and `windowsUsbControl.js`, constants evaluated from the
obfuscated expressions; no vendor code copied):

- The vendor kernel driver `shengmang-misiom.sys` (installed by the O HUB client, bound to
  the dongle's USB audio interface MI_01) accepts one DeviceIoControl —
  `CTL_CODE(0x22, 0x534)` (2233555), METHOD_NEITHER — carrying a class-style control
  transfer: 128-byte request `23, 67, 23, bRequest = 0x87 @ [12], IN = 1 @ [24]`.
- Reply: `[0] = 0x87`, `[1] = level %`; `[16] = 4` with `[1] = 0` means the headset is off.
- The dongle is listed only once it answers, so nothing is guessed.
- **Checked on hardware**: the level agrees with what the vendor client shows.

Requires the vendor driver (i.e. the O HUB client or its driver package) to be installed;
without it the interface does not answer. See also the unsupported row for the
YUKUI W80 RX wireless microphone receiver (`1537:0801`), which exposes no battery channel.

### Everything else

Untouched upstream code. Full device support list and documentation:
[docs/UPSTREAM_README.md](docs/UPSTREAM_README.md).

## Build / 构建

GitHub Actions builds the setup installer on every push (artifact `BatteryHub-Taskbar-Setup`).
To build locally you need Rust (stable, MSVC) and Visual Studio Build Tools with the Windows SDK:

```powershell
.\build-release.ps1
```

## License

GPL-3.0-or-later, same as upstream. All credit for the original idea, look and device
protocols goes to the original [BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor)
project and its contributors.
