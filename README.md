# BatteryHub-Zero

[ferloom/Wireless-Device-Battery-Monitor](https://github.com/ferloom/Wireless-Device-Battery-Monitor)
(BatteryHub for Windows —— 在任务栏显示无线设备电量的 Rust 重写版)的个人 fork,
基于上游 `main` 分支的提交 `f1aa1d2`。

个人 fork:在上游 BatteryHub 的基础上,只为自己的设备补充电量支持。上游的完整文档
(200+ 支持设备列表、设置说明等)在 [docs/UPSTREAM_README.md](docs/UPSTREAM_README.md)。

## 本 fork 的改动

### 新增:觅声(Misiom)USB 音频接收器电量驱动

- `src/drivers/misiom.rs` —— 支持觅声 USB 音频接收器的电量读取,例如
  **白羊座 Pro 四模耳机的 2.4 GHz 接收器 `39A5:3D21`**,以及 VID `39A5` 下的其他觅声接收器。
- 已注册进轮询链(`src/device.rs`、`src/drivers/mod.rs`)。
- README 补充了支持/不支持设备表行。

**协议来源**(从厂商 O HUB 客户端 1.1.1 逆向得到 —— `usbDevice.js` 的
`getBattery`/`parseBattery` 与 `windowsUsbControl.js`,混淆常量经精确求值还原;
未复制任何厂商代码):

- 厂商内核驱动 `shengmang-misiom.sys`(由 O HUB 客户端安装,绑定 dongle 的 USB 音频接口
  MI_01)接受一个 DeviceIoControl —— `CTL_CODE(0x22, 0x534)`(2233555),METHOD_NEITHER ——
  承载一次类控制传输:128 字节请求 `23, 67, 23, bRequest = 0x87 @ [12], 方向 IN = 1 @ [24]`。
- 回包:`[0] = 0x87`,`[1] = 电量百分比`;`[16] = 4` 且 `[1] = 0` 表示耳机关机。
- 接收器只在真正应答时才会显示,不做任何猜测。
- **已实机验证**:读数与厂商客户端显示一致。

使用前提:已安装厂商驱动(O HUB 客户端或其驱动包);没有它接口不会应答。
另见不支持设备表中的 YUKUI W80 RX 无线麦克风接收器(`1537:0801`),它没有任何电量通道。

### 其余部分

全部为未改动的上游代码。完整设备支持列表与文档见
[docs/UPSTREAM_README.md](docs/UPSTREAM_README.md)。

## 构建

每次 push 后由 GitHub Actions 自动编译安装包(产物名 `BatteryHub-Taskbar-Setup`)。
本地构建需要 Rust(stable,MSVC 工具链)和带 Windows SDK 的 Visual Studio Build Tools:

```powershell
.\build-release.ps1
```

## 许可

GPL-3.0-or-later,与上游一致。原始创意、界面与设备协议的功劳属于
[BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor) 原项目及其贡献者。
