#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Display {
    pub(crate) name: String,
    pub(crate) origin: [i16; 2],
    pub(crate) size: [u16; 2],
}

impl Display {
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        (0..2).all(|axis| {
            let a = i32::from(self.origin[axis]);
            let b = i32::from(other.origin[axis]);
            a < b + i32::from(other.size[axis]) && b < a + i32::from(self.size[axis])
        })
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn is_x11(frame: &eframe::Frame) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    frame.window_handle().is_ok_and(|handle| {
        matches!(
            handle.as_raw(),
            RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_)
        )
    })
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn is_x11(_: &eframe::Frame) -> bool {
    false
}

#[cfg(target_os = "linux")]
pub(crate) fn query() -> Result<Vec<Display>, String> {
    use x11rb::{
        connection::Connection,
        protocol::{randr::ConnectionExt as _, xproto::ConnectionExt as _},
    };
    let (connection, screen) = x11rb::connect(None).map_err(|error| error.to_string())?;
    let root = connection.setup().roots[screen].root;
    let reply = connection
        .randr_get_monitors(root, true)
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?;
    reply
        .monitors
        .into_iter()
        .filter(|monitor| monitor.width > 0 && monitor.height > 0)
        .map(|monitor| {
            let name = connection
                .get_atom_name(monitor.name)
                .map_err(|error| error.to_string())?
                .reply()
                .map_err(|error| error.to_string())?
                .name;
            Ok(Display {
                name: String::from_utf8_lossy(&name).into_owned(),
                origin: [monitor.x, monitor.y],
                size: [monitor.width, monitor.height],
            })
        })
        .collect()
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn query() -> Result<Vec<Display>, String> {
    Ok(Vec::new())
}
