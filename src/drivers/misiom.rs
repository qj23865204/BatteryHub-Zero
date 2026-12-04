//! Misiom (觅声) USB audio receivers, e.g. the Aries Pro (白羊座 Pro) four-mode headset's 2.4 GHz
//! dongle `39A5:3D21`. Not read over HID - the vendor's O HUB client (as of 1.1.1) asks the battery
//! through the USB audio interface of its own kernel driver (`shengmang-misiom.sys`, bound to
//! MI_01), with a class-style control transfer carried over one DeviceIoControl:
//!
//!   interface: GUID {6994AD04-93EF-11D0-A3CC-00A0C9223196} (USB audio); the driver registers the
//!              symbolic links `\xmosctl` and `\hp audio48n` on it, either accepts the read
//!   request    128 bytes: u32 23, u32 67, u32 23, u32 bRequest = 0x87 at [12], u32 1 = IN at [24]
//!   ioctl      2233555 (CTL_CODE(0x22, 0x534, METHOD_NEITHER))
//!   reply      [0] = 0x87, [1] = level 1..100; [16] = 4 with [1] = 0 means the headset is off
//!
//! Facts from O HUB-win-1.1.1 (its `usbDevice.js` `getBattery` / `parseBattery` and
//! `windowsUsbControl.js`; the constants recovered by evaluating the obfuscated expressions) and
//! checked against a live dongle: the read agrees with the level the vendor client shows.
//! Only this read is sent. A dongle is listed only once it answers. Requires the vendor driver;
//! without it the interface does not answer.
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::{PCWSTR, HSTRING};

use crate::device::{DeviceKind, DeviceStatus, PollContext};

const VID: u16 = 0x39A5;
const NAME: &str = "Misiom Aries Pro";
/// The USB audio device interface class; the vendor driver registers its control symlinks on it.
const AUDIO_INTERFACE: windows::core::GUID = windows::core::GUID::from_u128(0x6994AD04_93EF_11D0_A3CC_00A0C9223196);
const CONTROL_IOCTL: u32 = 2_233_555;
const FRAME: usize = 128;
const BATTERY_REQUEST: u32 = 0x87;

/// One battery reading: (percent, headset connected). None = no answer.
///
/// With the headset powered down the dongle does not keep answering with the off pattern
/// alone: right after the power-off it sends all-zero replies or a `88 01` link frame, and
/// after a while it settles on the **cached** level (`87 80 ...` for 80 %) — which cannot be
/// told apart from a real reading. So the disconnection signals below are what the poll
/// acts on: they are reported as connected: false, and the app removes the entry at once
/// (the user's setting keeps it if they chose to pin it).
pub fn parse(r: &[u8]) -> Option<(i32, bool)> {
    if r.len() < FRAME {
        return None;
    }
    // All-zero and `88 xx` replies: the link is gone (seen on a live dongle right after the
    // headset was powered down). The vendor client treats `[16] == 4` with `[1] == 0` the
    // same way.
    if r.iter().take(16).all(|&b| b == 0) || r[0] == 0x88 || (r[16] == 4 && r[1] == 0) {
        return Some((-1, false));
    }
    (r[0] == BATTERY_REQUEST as u8 && (1..=100).contains(&r[1])).then(|| (i32::from(r[1]), true))
}

fn request() -> [u8; FRAME] {
    let mut r = [0u8; FRAME];
    r[0..4].copy_from_slice(&23u32.to_le_bytes());
    r[4..8].copy_from_slice(&67u32.to_le_bytes());
    r[8..12].copy_from_slice(&23u32.to_le_bytes());
    r[12..16].copy_from_slice(&BATTERY_REQUEST.to_le_bytes());
    r[24..28].copy_from_slice(&1u32.to_le_bytes());
    r
}

/// (percent, headset connected) through one interface path. The driver does not update
/// BytesReturned, so the reply buffer is parsed regardless of it.
fn read(path: &str) -> Option<(i32, bool)> {
    let h = unsafe {
        CreateFileW(&HSTRING::from(path), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)
            .ok()
            .filter(|h| !h.is_invalid())
    }?;
    let mut out = [0u8; FRAME];
    let mut n = 0u32;
    let ok = unsafe { DeviceIoControl(h, CONTROL_IOCTL, Some(request().as_ptr().cast()), FRAME as u32, Some(out.as_mut_ptr().cast()), FRAME as u32, Some(&mut n), None) };
    let _ = unsafe { CloseHandle(h) };
    ok.ok().and_then(|_| parse(&out))
}

/// The interface path of one enumerated audio interface.
fn detail_path(di: HDEVINFO, ifd: &SP_DEVICE_INTERFACE_DATA) -> Option<String> {
    unsafe {
        let mut need = 0u32;
        let _ = SetupDiGetDeviceInterfaceDetailW(di, ifd, None, 0, Some(&mut need), None);
        if need == 0 {
            return None;
        }
        // u32-aligned buffer for the variable-length detail struct, as hid.rs does.
        let mut buf = vec![0u32; (need as usize).div_ceil(4)];
        let det = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        (*det).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        SetupDiGetDeviceInterfaceDetailW(di, ifd, Some(det), need, None, None).ok()?;
        PCWSTR((*det).DevicePath.as_ptr()).to_string().ok()
    }
}

/// (vid, pid) out of a lowercase interface path.
fn vid_pid(lower: &str) -> Option<(u16, u16)> {
    let vid = lower.split("vid_").nth(1)?;
    let pid = vid.split("pid_").nth(1)?;
    Some((u16::from_str_radix(vid.get(..4)?, 16).ok()?, u16::from_str_radix(pid.get(..4)?, 16).ok()?))
}

/// Paths of the present Misiom audio interfaces, one per USB interface, preferring the `\xmosctl`
/// symlink of a dongle over its siblings that answer the same.
fn interfaces() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    unsafe {
        let Ok(di) = SetupDiGetClassDevsW(Some(&AUDIO_INTERFACE), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else {
            return out;
        };
        let mut ifd = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        let mut i = 0;
        while SetupDiEnumDeviceInterfaces(di, None, &AUDIO_INTERFACE, i, &mut ifd).is_ok() {
            i += 1;
            let Some(path) = detail_path(di, &ifd) else { continue };
            let lower = path.to_lowercase();
            if lower.contains("&mi_00") {
                continue; // the HID interface of the same dongle: not the audio one
            }
            let Some((vid, _)) = vid_pid(&lower) else { continue };
            if vid != VID {
                continue;
            }
            // Both symlinks of one interface answer; keep one entry per interface, the
            // control symlink preferred so two drivers reading the same dongle agree.
            let device = path.split("#{").next().unwrap_or(&path).to_string();
            match out.iter_mut().find(|e| e.split("#{").next().is_some_and(|d| d == device)) {
                Some(e) => {
                    if lower.ends_with("\\xmosctl") {
                        *e = path;
                    }
                }
                None => out.push(path),
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(di);
    }
    out.sort();
    out
}

/// Stable key of one dongle, from its interface path (the instance id before the class GUID).
fn key(path: &str) -> String {
    let instance = path.split("#{").next().unwrap_or(path).trim_start_matches(r"\\?\");
    format!("misiom:{}", instance.to_ascii_lowercase())
}

pub fn poll(ctx: &mut PollContext) {
    for path in interfaces() {
        let Some((vid, pid)) = vid_pid(&path.to_lowercase()) else { continue };
        if ctx.is_claimed(vid, pid) {
            continue;
        }
        let Some((percent, connected)) = read(&path) else { continue };
        let s = DeviceStatus {
            key: key(&path),
            name: NAME.into(),
            kind: DeviceKind::Headset,
            via: "2.4 GHz dongle".into(),
            hw: Some((vid, pid)),
            // While on, the dongle answers every poll; 120 s without one means it went dark.
            grace_sec: 120,
            percent,
            // A powered-off headset is reported as connected: false, which the app removes
            // from the strip at once unless the user pinned it ("Keep on the taskbar...").
            connected,
            ..Default::default()
        };
        ctx.add(s, vid, pid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies() {
        let mut r = [0u8; FRAME];
        r[0] = 0x87;
        r[1] = 50;
        assert_eq!(parse(&r), Some((50, true)));
        r[1] = 100;
        assert_eq!(parse(&r), Some((100, true)));
        // Powered-off signals: all zeros, the 88 link frame, the vendor's own off pattern.
        r[0] = 0x00;
        r[1] = 0;
        r[16] = 0;
        assert_eq!(parse(&r), Some((-1, false)));
        r[0] = 0x88;
        r[1] = 1;
        assert_eq!(parse(&r), Some((-1, false)));
        r[0] = 0x87;
        r[1] = 0;
        r[16] = 4;
        assert_eq!(parse(&r), Some((-1, false)));
        // A bare 0 without the off flag is "not ready yet": no reading.
        r[16] = 0;
        assert_eq!(parse(&r), None);
        r[1] = 101;
        assert_eq!(parse(&r), None);
        // A stray level without the 0x87 prefix is not a reading either.
        r[0] = 0x00;
        r[1] = 50;
        assert_eq!(parse(&r), None);
        assert_eq!(parse(&r[..64]), None);
    }

    #[test]
    fn request_layout() {
        let r = request();
        assert_eq!(&r[0..4], &23u32.to_le_bytes());
        assert_eq!(&r[4..8], &67u32.to_le_bytes());
        assert_eq!(&r[8..12], &23u32.to_le_bytes());
        assert_eq!(&r[12..16], &0x87u32.to_le_bytes());
        assert_eq!(&r[24..28], &1u32.to_le_bytes());
        assert!(r[16..24].iter().all(|&b| b == 0));
    }

    #[test]
    fn keys_distinguish_dongles() {
        let a = key(r"\\?\usb#vid_39a5&pid_3d21&mi_01#7&1056b123&0&0001#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\xmosctl");
        let b = key(r"\\?\usb#vid_39a5&pid_3d21&mi_01#8&2222&0&0001#{6994ad04-93ef-11d0-a3cc-00a0c9223196}\xmosctl");
        assert_ne!(a, b);
        assert!(a.starts_with("misiom:usb#"));
    }

    #[test]
    fn vid_pid_from_paths() {
        assert_eq!(vid_pid(r"\\?\usb#vid_39a5&pid_3d21&mi_01#7&1056#{}"), Some((0x39A5, 0x3D21)));
        assert_eq!(vid_pid(r"\\?\usb#vid_046d&pid_c54f"), Some((0x046D, 0xC54F)));
        assert_eq!(vid_pid(r"\\?\usb#pid_3d21"), None);
    }
}
