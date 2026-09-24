use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
};

use crate::auth_services::{AuthService, CoreCapability};
use crate::games::bladeball::auto_parry::{
    InputDispatchReceipt, InputMode, InputPress, InputRequest, InputSink, WindowsInput,
};
use crate::settings::ParryType;

pub(crate) struct ViolenceDistrictInput {
    auth: AuthService,
    standard: WindowsInput,
}

impl ViolenceDistrictInput {
    pub(crate) fn new(auth: AuthService) -> Self {
        Self {
            standard: WindowsInput::with_auth(auth.clone()),
            auth,
        }
    }

    pub(crate) fn send_key(&mut self, key: u16) -> Result<String, String> {
        match self.standard.send_input(InputRequest::Parry {
            press: InputPress::Hold(std::time::Duration::from_millis(16)),
            mode: InputMode::External2,
            parry_type: ParryType::Keyboard,
            key,
        })? {
            InputDispatchReceipt::Parry(receipt) => Ok(format!(
                "sent {}/{} keyboard events in {:.2} ms",
                receipt.sent, receipt.requested, receipt.dispatch_ms
            )),
            _ => Err("input dispatcher returned the wrong receipt".to_string()),
        }
    }

    pub(crate) fn send_left_mouse(&mut self) -> Result<String, String> {
        match self.standard.send_input(InputRequest::Parry {
            press: InputPress::Hold(std::time::Duration::from_millis(16)),
            mode: InputMode::External2,
            parry_type: ParryType::Mouse,
            key: 0,
        })? {
            InputDispatchReceipt::Parry(receipt) => Ok(format!(
                "sent {}/{} left mouse events in {:.2} ms",
                receipt.sent, receipt.requested, receipt.dispatch_ms
            )),
            _ => Err("input dispatcher returned the wrong receipt".to_string()),
        }
    }

    pub(crate) fn send_right_mouse(&self) -> Result<String, String> {
        let permit = self.auth.authorize(CoreCapability::Input)?;
        let inputs = [mouse_input(false), mouse_input(true)];
        let sent = permit
            .run_if_valid(CoreCapability::Input, || unsafe {
                SendInput(&inputs, std::mem::size_of::<INPUT>() as i32)
            })
            .ok_or_else(|| "authentication expired before input dispatch".to_string())?;
        if sent != inputs.len() as u32 {
            return Err(format!(
                "SendInput transferred {sent}/{} right mouse events",
                inputs.len()
            ));
        }
        Ok(format!("sent {sent}/{} right mouse events", inputs.len()))
    }
}

fn mouse_input(released: bool) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: if released {
                    MOUSEEVENTF_RIGHTUP
                } else {
                    MOUSEEVENTF_RIGHTDOWN
                },
                ..Default::default()
            },
        },
    }
}
